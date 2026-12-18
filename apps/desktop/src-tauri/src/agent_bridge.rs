// Warm local transports, one bounded conversation per task and selected window. No token files are read.
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{env, path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};

const AGENTS: [(&str, &str); 6] = [
    ("custom", "openskydive-acp"),
    ("codex", "codex"),
    ("cursor", "cursor-agent"),
    ("antigravity", "agy"),
    ("devin", "devin"),
    ("opencode", "opencode"),
];
fn executable(id: &str) -> Option<PathBuf> {
    let name = AGENTS.iter().find(|a| a.0 == id)?.1;
    if id == "custom" {
        // No user-supplied process names, shell scripts or arguments from the webview.
        let path = PathBuf::from(env::var_os("OPENSKYDIVE_ACP_EXE")?);
        return (path.is_absolute()
            && path.is_file()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .then_some(path);
    }
    env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(format!("{name}{}", env::consts::EXE_SUFFIX)))
        .find(|p| p.is_file())
}
#[tauri::command]
pub fn installed_agents() -> Vec<String> {
    AGENTS
        .iter()
        .filter(|a| executable(a.0).is_some())
        .map(|a| a.0.to_owned())
        .collect()
}

#[derive(Default)]
struct Conversation {
    scope: String,
    id: String,
    turns: usize,
}
impl Conversation {
    fn reusable(&self, scope: &str) -> bool {
        !scope.is_empty() && self.scope == scope && !self.id.is_empty() && self.turns < 8
    }
}

struct Server {
    conversation: Conversation,
    id: String,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    workspace: tempfile::TempDir,
    sequence: u64,
}
static WARM: Mutex<Option<Server>> = Mutex::const_new(None);

impl Server {
    async fn start(id: &str) -> Result<Self> {
        let path = executable(id)
            .context("Install the native agent executable on PATH and restart OpenSkydive.")?;
        let workspace = tempfile::tempdir()?;
        let mut cmd = Command::new(path);
        cmd.current_dir(workspace.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        for name in [
            "OPENAI_API_KEY",
            "CODEX_API_KEY",
            "ANTHROPIC_API_KEY",
            "GEMINI_API_KEY",
            "OPENROUTER_API_KEY",
        ] {
            cmd.env_remove(name);
        }
        if id == "codex" {
            cmd.arg("app-server");
            for setting in [
                "mcp_servers={}",
                "plugins={}",
                "web_search=disabled",
                "features.shell_tool=false",
                "features.unified_exec=false",
                "features.apps=false",
                "features.multi_agent=false",
                "features.computer_use=false",
                "features.browser_use=false",
                "features.hooks=false",
                "project_doc_max_bytes=0",
            ] {
                cmd.args(["-c", setting]);
            }
        } else {
            cmd.arg("acp");
        }
        #[cfg(windows)]
        cmd.creation_flags(0x08000000);
        let mut child = cmd.spawn()?;
        let input = child.stdin.take().context("No agent input")?;
        let output = BufReader::new(child.stdout.take().context("No agent output")?);
        let mut s = Self {
            id: id.into(),
            child,
            input,
            output,
            workspace,
            sequence: 0,
            conversation: Conversation::default(),
        };
        let info = json!({"name":"openskydive","version":env!("CARGO_PKG_VERSION")});
        if id == "codex" {
            s.rpc(
                "initialize",
                json!({"clientInfo":info,"capabilities":{"experimentalApi":false}}),
            )
            .await?;
            s.write(json!({"method":"initialized"})).await?;
        } else {
            let res = s
                .rpc(
                    "initialize",
                    json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":info}),
                )
                .await?;
            ensure!(res["protocolVersion"] == 1, "Unsupported ACP version");
            if id == "cursor"
                && res["authMethods"].as_array().is_some_and(|methods| {
                    methods.iter().any(|method| method["id"] == "cursor_login")
                })
            {
                s.rpc("authenticate", json!({"methodId":"cursor_login"}))
                    .await?;
            }
        }
        Ok(s)
    }
    async fn write(&mut self, mut v: Value) -> Result<()> {
        if self.id != "codex" {
            v["jsonrpc"] = json!("2.0");
        }
        let mut bytes = serde_json::to_vec(&v)?;
        bytes.push(b'\n');
        self.input.write_all(&bytes).await?;
        self.input.flush().await?;
        Ok(())
    }
    async fn read(&mut self) -> Result<Value> {
        loop {
            let mut line = Vec::new();
            (&mut self.output)
                .take(4_194_304)
                .read_until(b'\n', &mut line)
                .await?;
            ensure!(
                line.last() == Some(&b'\n'),
                "Agent closed or sent an oversized message"
            );
            let msg: Value = serde_json::from_slice(&line).context("Invalid agent response")?;
            if msg.get("id").is_some() && msg.get("method").is_some() {
                self.write(json!({"id":msg["id"],"error":{"code":-32601,"message":"Tools and permissions unavailable"}})).await?;
                bail!("Agent requested a tool or permission. Nothing approved.");
            }
            return Ok(msg);
        }
    }
    async fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        self.sequence += 1;
        let id = self.sequence;
        self.write(json!({"id":id,"method":method,"params":params}))
            .await?;
        let mut text = String::new();
        loop {
            let m = self.read().await?;
            if m["id"] == id {
                ensure!(
                    m.get("error").is_none(),
                    "Agent rejected {method}. Check its sign-in and installed version."
                );
                if method == "session/prompt" {
                    ensure!(
                        m["result"]["stopReason"] == "end_turn" && !text.trim().is_empty(),
                        "Agent returned no complete plan"
                    );
                    return Ok(json!(text));
                }
                return Ok(m["result"].clone());
            }
            if method == "session/prompt"
                && m["method"] == "session/update"
                && m["params"]["sessionId"] == params["sessionId"]
            {
                let u = &m["params"]["update"];
                if matches!(
                    u["sessionUpdate"].as_str(),
                    Some("tool_call" | "tool_call_update")
                ) {
                    bail!("Tool calls are unsupported in ACP planning.")
                }
                if u["sessionUpdate"] == "agent_message_chunk" && u["content"]["type"] == "text" {
                    text.push_str(u["content"]["text"].as_str().unwrap_or_default());
                    ensure!(text.len() < 65536, "Plan too large");
                }
            }
        }
    }
    async fn request(
        &mut self,
        prompt: Option<&str>,
        jpeg: Option<&str>,
        scope: &str,
        selection: Option<&str>,
    ) -> Result<String> {
        if self.id != "codex" {
            if !self.conversation.reusable(scope) {
                let s = self
                    .rpc(
                        "session/new",
                        json!({"cwd":self.workspace.path(),"mcpServers":[]}),
                    )
                    .await?;
                let sid = s["sessionId"]
                    .as_str()
                    .context("Sign into the agent and enable ACP")?;
                ensure!(!sid.is_empty(), "Empty ACP session");
                if let Some(model) = selection {
                    let (config, models) = model_options(&s);
                    ensure!(models.iter().any(|m|m.id==model), "This model is unavailable. Refresh Antigravity models.");
                    if let Some(config_id) = config {
                        self.rpc("session/set_config_option",json!({"sessionId":sid,"configId":config_id,"value":model})).await?;
                    } else {
                        self.rpc("session/set_model",json!({"sessionId":sid,"modelId":model})).await?;
                    }
                }
                self.conversation = Conversation {
                    scope: scope.into(),
                    id: sid.into(),
                    turns: 0,
                };
            }
            let sid = self.conversation.id.clone();
            self.conversation.turns += 1;
            let Some(text) = prompt else {
                if let Some(model)=selection {return Ok(format!("Agent accepted {model}."));}
                return Ok("ACP session opened. Uses the agent’s default model and billing.".into());
            };
            let response = self
                .rpc(
                    "session/prompt",
                    json!({"sessionId":sid,"prompt":[{"type":"text","text":text}]}),
                )
                .await?;
            return Ok(response.as_str().context("Missing plan")?.to_owned());
        }
        let account = self
            .rpc("account/read", json!({"refreshToken":false}))
            .await?;
        ensure!(account["account"]["type"]=="chatgpt","Sign in with ChatGPT using codex login, then test again. API key sessions are excluded.");
        let Some(text) = prompt else {
            return Ok("ChatGPT sign-in confirmed by Codex. Uses your Codex allowance.".into());
        };
        if !self.conversation.reusable(scope) {
            let t=self.rpc("thread/start",json!({"ephemeral":true,"sandbox":"read-only","approvalPolicy":"never","cwd":self.workspace.path(),"baseInstructions":"Return desktop planner text only. Never use tools, files or shell commands."})).await?;
            let thread = t["thread"]["id"].as_str().context("No Codex thread")?;
            self.conversation = Conversation {
                scope: scope.into(),
                id: thread.into(),
                turns: 0,
            };
        }
        let thread = self.conversation.id.clone();
        self.conversation.turns += 1;
        let mut input = vec![json!({"type":"text","text":text,"text_elements":[]})];
        if let Some(img) = jpeg {
            input.push(json!({"type":"image","url":format!("data:image/jpeg;base64,{img}")}));
        }
        let r = self
            .rpc("turn/start", json!({"threadId":thread,"input":input}))
            .await?;
        let turn = r["turn"]["id"].as_str().context("No Codex turn")?;
        let mut answer = String::new();
        loop {
            let m = self.read().await?;
            let p = &m["params"];
            if p["threadId"] != thread {
                continue;
            }
            if m["method"] == "item/completed"
                && p["turnId"] == turn
                && p["item"]["type"] == "agentMessage"
            {
                answer = p["item"]["text"].as_str().unwrap_or_default().to_owned();
            }
            if m["method"] == "turn/completed" && p["turn"]["id"] == turn {
                ensure!(
                    p["turn"]["status"] == "completed"
                        && !answer.trim().is_empty()
                        && answer.len() < 65536,
                    "Codex did not complete a plan"
                );
                return Ok(answer);
            }
        }
    }
}

// Startup only. No transcript, screenshot, account query or inference.
pub async fn prepare(id: &str) {
    if !AGENTS.iter().any(|a| a.0 == id) {
        return;
    }
    let Ok(mut slot) = WARM.try_lock() else {
        return;
    };
    if slot.as_ref().is_some_and(|s| s.id == id) {
        return;
    }
    if let Ok(Ok(server)) = timeout(Duration::from_secs(3), Server::start(id)).await {
        *slot = Some(server);
    }
}

/// Drops any warm Codex/ACP child process immediately (with `kill_on_drop(true)`)
/// so application exit never leaves zombie background agents running.
pub fn shutdown_sync() {
    if let Ok(mut slot) = WARM.try_lock() {
        *slot = None;
    }
}

pub async fn ask(
    id: &str,
    prompt: Option<&str>,
    jpeg: Option<&str>,
    scope: &str,
) -> Result<String> {
    let (id, selection) = match id.split_once('/') {
        Some(("antigravity", model)) if !model.is_empty() => ("antigravity",Some(model)),
        _ => (id,None),
    };
    let scope=if scope.is_empty(){String::new()}else{format!("{scope}:{selection:?}")};
    ensure!(AGENTS.iter().any(|a| a.0 == id), "Unknown agent");
    let mut slot = timeout(Duration::from_secs(4), WARM.lock())
        .await
        .map_err(|_| anyhow!("Agent busy. Try again shortly."))?;
    // Cancellation drops the uncommitted child. Never replay an interrupted request.
    timeout(
        Duration::from_secs(if prompt.is_some() {
            60
        } else if id == "cursor" {
            90
        } else {
            15
        }),
        async {
            let mut server = match slot.take() {
                Some(mut s) if s.id == id && prompt.is_some() => {
                    if s.child.try_wait()?.is_some() {
                        Server::start(id).await?
                    } else {
                        s
                    }
                }
                _ => Server::start(id).await?,
            };
            let response = server.request(prompt, jpeg, &scope, selection).await?;
            if server.sequence < 60 {
                *slot = Some(server);
            }
            Ok(response)
        },
    )
    .await
    .map_err(|_| anyhow!("Local agent timed out. No fallback was run."))?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_is_scoped_and_bounded() {
        let mut c = Conversation {
            scope: "run:42".into(),
            id: "thread".into(),
            turns: 1,
        };
        assert!(c.reusable("run:42"));
        for other in ["", "run:43", "next:42"] {
            assert!(!c.reusable(other));
        }
        c.turns = 8;
        assert!(!c.reusable("run:42"));
    }
    #[test]
    fn fixed_commands_only() {
        for bad in [
            "",
            "cmd",
            "..",
            "powershell",
            "C:\\unknown.exe",
            "codex --help",
        ] {
            assert!(executable(bad).is_none());
        }
    }
}

#[tauri::command]
pub fn antigravity_login(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Open Providers first.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = executable("antigravity").ok_or("Install the Antigravity CLI first.")?;
        std::process::Command::new(exe)
            .args(["acp", "--login"])
            .env_remove("GEMINI_API_KEY")
            .env_remove("GOOGLE_API_KEY")
            .creation_flags(0x00000010)
            .spawn()
            .map_err(|_| "Run agy acp --login in a terminal.")?;
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Run agy acp --login in a terminal.".into())
}

#[tauri::command]
pub fn codex_login(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Open Providers first.".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = executable("codex").ok_or("Install codex.exe on PATH first.")?;
        std::process::Command::new(exe)
            .arg("login")
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .creation_flags(0x00000010)
            .spawn()
            .map_err(|_| "Run codex login in a terminal.")?;
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Run codex login in a terminal.".into())
}

// A background plan has no reference to the active desktop or its conversation.
pub async fn independent_plan(id:&str, prompt:&str)->Result<String> {
    let (id,selection)=match id.split_once('/'){Some(("antigravity",m))=>("antigravity",Some(m)),_=>(id,None)};
    ensure!(AGENTS.iter().any(|a|a.0==id),"Unknown local agent");
    timeout(Duration::from_secs(90), async {
        let mut server=Server::start(id).await?;
        server.request(Some(prompt),None,&uuid::Uuid::new_v4().to_string(),selection).await
    }).await.context("Background agent timed out")?
}

fn model_options(s:&Value)->(Option<&str>,Vec<crate::connections::Model>){
    let config=s["configOptions"].as_array().into_iter().flatten()
        .find(|v|(v["category"]=="model" || v["id"]=="model") && v["type"]=="select" && v["id"].is_string());
    let (id,items,key)=match config {
        Some(c)=>(c["id"].as_str(),&c["options"],"value"),
        None=>(None,&s["models"]["availableModels"],"modelId"),
    };
    let mut out=Vec::new();
    for group in items.as_array().into_iter().flatten(){
        let entries=group["options"].as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(group));
        for v in entries {
            if let Some(value)=v[key].as_str().filter(|x|!x.is_empty() && x.len()<=160 && x.bytes().all(|b|b.is_ascii_alphanumeric()||b"._:/-".contains(&b))){
                out.push(crate::connections::Model{id:value.into(),label:v["name"].as_str().unwrap_or(value).into()});
            }
        }
    }
    (id,out)
}

pub async fn antigravity_models()->Result<Vec<crate::connections::Model>>{
    timeout(Duration::from_secs(20),async{
        let mut server=Server::start("antigravity").await?;
        let session=server.rpc("session/new",json!({"cwd":server.workspace.path(),"mcpServers":[]})).await?;
        Ok(model_options(&session).1)
    }).await.map_err(|_|anyhow!("Antigravity timed out. Check agy sign-in."))?
}

#[test]
fn agent_model_formats(){
    let modern=json!({"configOptions":[{"type":"select","category":"model","id":"engine","options":[{"group":"Google","options":[{"value":"gemini-3","name":"Gemini"}]}]}]});
    let (id,items)=model_options(&modern);
    assert_eq!(id,Some("engine"));
    assert_eq!(items[0].id,"gemini-3");
    assert_eq!(model_options(&json!({"models":{"availableModels":[{"modelId":"gemini/pro"}]}})).1[0].id,"gemini/pro");
}
