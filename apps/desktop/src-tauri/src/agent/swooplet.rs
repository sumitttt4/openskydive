// Swooplet's list format. Never pass raw model output to the desktop parser.
use super::{safety::is_risky_control_label, uia::WindowInspection};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::time::Duration;
const SERVER: &str = "http://127.0.0.1:8091";

async fn connect() -> Result<reqwest::Client> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()?;
    let models: Value = client
        .get(format!("{SERVER}/v1/models"))
        .send()
        .await
        .context("Start Swooplet in llama-server on port 8091.")?
        .error_for_status()?
        .json()
        .await?;
    ensure!(
        models["data"].as_array().is_some_and(|a| a.len() == 1
            && a[0]["id"]
                .as_str()
                .is_some_and(|id| id.to_ascii_lowercase().contains("swooplet"))),
        "Load only Swooplet with the alias swooplet on port 8091."
    );
    Ok(client)
}
pub async fn test() -> Result<String> {
    // Probe a synthetic screen. Never capture a frame or dispatch input during setup.
    let result = infer(
        "click Open",
        "001 button New\n002 button Open\n003 field Search\n",
        &[(0, 0), (1, 1), (2, 2)],
    )
    .await?;
    ensure!(
        result == "click 1 1",
        "Swooplet could not identify a sample button. Check the loaded model."
    );
    Ok("Swooplet is loaded locally. Try Preview only first.".into())
}
fn clean(s: &str) -> String {
    s.replace(['<', '>', '|'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub async fn plan(task: &str, inspection: &WindowInspection) -> Result<String> {
    ensure!(
        task.len() <= 400,
        "Use a short single command with Swooplet."
    );
    let mut points = Vec::new();
    let mut list = String::new();
    for e in &inspection.elements {
        let (x, y) = e.center_norm1000;
        let name = clean(&e.name);
        if !e.enabled
            || e.is_password
            || name.is_empty()
            || name.len() > 100
            || is_risky_control_label(&name)
            || !(0..=999).contains(&x)
            || !(0..=999).contains(&y)
        {
            continue;
        }
        let role = match e.control_type.to_ascii_lowercase().as_str() {
            "edit" | "textbox" => "field",
            "hyperlink" | "link" => "link",
            "checkbox" => "checkbox",
            _ => "button",
        };
        points.push((x, y));
        list.push_str(&format!("{:03} {role} {name}\n", points.len()));
        if points.len() == 50 {
            break;
        }
    }
    ensure!(
        !points.is_empty(),
        "No accessible controls here. Choose another window or a vision model."
    );
    infer(task, &list, &points).await
}

async fn infer(task: &str, list: &str, points: &[(i32, i32)]) -> Result<String> {
    let prompt=format!("<|im_start|>system\nYou control the computer. Answer only with actions.<|im_end|>\n<|im_start|>user\nOn screen:\n{list}\nThe person said: {}<|im_end|>\n<|im_start|>assistant\n<think></think>",clean(task));
    let reply:Value=connect().await?.post(format!("{SERVER}/completion")).json(&json!({"prompt":prompt,"cache_prompt":true,"temperature":0,"n_predict":48,"stop":["<|im_end|>"]})).send().await?.error_for_status()?.json().await?;
    ensure!(
        reply["truncated"] != true && reply["stopped_limit"] != true,
        "Incomplete local response."
    );
    translate(
        reply["content"].as_str().context("No local action")?,
        points,
    )
}
fn translate(raw: &str, points: &[(i32, i32)]) -> Result<String> {
    let line = raw.trim();
    ensure!(line.lines().count() == 1, "Try one action at a time.");
    let words: Vec<_> = line.split_whitespace().collect();
    Ok(match words.as_slice() {
        ["click", id] if id.len() == 3 && id.bytes().all(|b| b.is_ascii_digit()) => {
            let index = id
                .parse::<usize>()?
                .checked_sub(1)
                .context("Unknown control")?;
            let (x, y) = points.get(index).context("Unknown control")?;
            format!("click {x} {y}")
        }
        ["key", "copy"] => "press ctrl+c".into(),
        ["key", "find"] => "press ctrl+f".into(),
        ["key", k]
            if matches!(
                *k,
                "left" | "right" | "up" | "down" | "tab" | "home" | "end" | "ctrl+f" | "ctrl+l"
            ) =>
        {
            format!("press {k}")
        }
        ["scroll", "top"] => "press ctrl+home".into(),
        ["scroll", "bottom"] => "press ctrl+end".into(),
        ["scroll", d, n] if matches!(*d, "up" | "down") => {
            let count = n.parse::<i32>()?;
            ensure!((1..=8).contains(&count), "Use a smaller scroll.");
            let (x, y) = points.first().context("Missing scroll target")?;
            format!(
                "scroll {x} {y} 0 {}",
                count * if *d == "up" { -120 } else { 120 }
            )
        }
        _ => bail!(
            "Try clicking a named control or scrolling. Use another provider for complex tasks."
        ),
    })
}
#[test]
fn bounds_and_single_action() {
    let p = &[(42, 87)];
    assert_eq!(translate("click 001", p).unwrap(), "click 42 87");
    assert_eq!(translate("scroll up 2", p).unwrap(), "scroll 42 87 0 -240");
    for s in [
        "click 000",
        "click 002",
        "click 001\nkey enter",
        "key win+r",
        "click 123 456",
        "scroll up 99",
        "type password",
    ] {
        assert!(translate(s, p).is_err());
    }
}
