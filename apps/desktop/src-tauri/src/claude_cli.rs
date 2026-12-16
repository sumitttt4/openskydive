// Interactive Claude Code owns its entire login session. Automated requests
// use a separate configuration directory and an explicit user API key.
use anyhow::{bail, Context, Result};
use std::{env, path::PathBuf, process::Stdio, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command};

fn executable() -> Result<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
        .context("Install the native Claude Code executable on PATH, then restart OpenSkydive.")
}

#[tauri::command]
pub fn open_claude_terminal() -> Result<(), String> {
    #[cfg(not(windows))]
    { Err("Open Claude Code from your terminal.".into()) }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = executable().map_err(|e| e.to_string())?;
        let home = env::var_os("USERPROFILE").ok_or("Windows home directory unavailable")?;
        // No forwarded task, credentials or arguments. Avoid inheriting the
        // planner's billing key for this interactive terminal.
        std::process::Command::new(exe).current_dir(home)
            .env_remove("ANTHROPIC_API_KEY").creation_flags(0x00000010)
            .spawn().map_err(|_|"Could not open Claude Code. Run claude in a terminal.")?;
        Ok(())
    }
}

fn valid_model(model: &str) -> bool {
    matches!(model,"sonnet"|"haiku"|"opus")
}

fn parse_reply(raw: &[u8]) -> Result<String> {
    let value: serde_json::Value = serde_json::from_slice(raw)
        .context("Unexpected Claude Code response. Update your CLI.")?;
    if value["type"] != "result" || value["subtype"] != "success" || value["is_error"] != false {
        bail!("Claude Code did not finish successfully. Check API access and usage limits.");
    }
    let text = value["result"].as_str().unwrap_or_default().trim();
    if text.is_empty() || text.len()>16000 { bail!("No usable Claude Code response."); }
    Ok(text.into())
}

pub async fn ask(model:&str, prompt:&str) -> Result<String> {
    if !valid_model(model) { bail!("Choose Sonnet, Haiku or Opus."); }
    let exe = executable()?;
    let key = env::var("ANTHROPIC_API_KEY").ok().filter(|s| !s.trim().is_empty())
        .context("Set ANTHROPIC_API_KEY in your Windows user environment and restart the app. CLI sign-in alone does not enable automated tasks.")?;
    let dir = tempfile::tempdir()?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir.path()).env_clear().kill_on_drop(true)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for k in ["PATH","SystemRoot","WINDIR","COMSPEC","PATHEXT","TEMP","TMP","LANG"] {
        if let Some(v) = env::var_os(k) {cmd.env(k,v);}
    }
    for k in ["HOME","USERPROFILE","APPDATA","LOCALAPPDATA","CLAUDE_CONFIG_DIR"] {
        cmd.env(k,dir.path());
    }
    cmd.env("ANTHROPIC_API_KEY",key)
        .args(["-p","--bare","--model",model,"--tools","","--strict-mcp-config",
               "--disallowedTools","mcp__*","--no-session-persistence","--max-turns","1",
               "--output-format","json"]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let operation = async {
        let mut child = cmd.spawn().context("Could not launch Claude Code")?;
        let mut pipe = child.stdin.take().context("Claude Code input unavailable")?;
        pipe.write_all(prompt.as_bytes()).await?;
        drop(pipe);
        child.wait_with_output().await.context("Could not read Claude Code output")
    };
    let out = tokio::time::timeout(Duration::from_secs(90),operation).await
        .context("Claude Code timed out. Check your network.")??;
    if !out.status.success() {bail!("Claude Code failed. Check your CLI version, API key, model access and credits.");}
    parse_reply(&out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_models_and_rejects_partial_output(){
        assert!(valid_model("sonnet"));
        assert!(!valid_model("--help"));
        assert!(!valid_model("sonnet --tools Bash"));
        assert_eq!(parse_reply(br#"{"type":"result","subtype":"success","is_error":false,"result":"READY"}"#).unwrap(),"READY");
        assert!(parse_reply(br#"{"type":"result","subtype":"success","is_error":true,"result":"READY"}"#).is_err());
        assert!(parse_reply(br#"{"result":"click 20 20"}"#).is_err());
    }
    #[tokio::test]
    #[ignore = "Requires Claude Code and makes a billable Anthropic API call"]
    async fn claude_cli_probe() -> Result<()> {
        let text=ask("haiku","Reply only with READY").await?;
        assert!(text.eq_ignore_ascii_case("ready"));
        Ok(())
    }
}
