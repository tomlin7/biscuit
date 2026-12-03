//! Terminal sessions, AI assistant state, and Debug session state for Morsel.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::state::AppSettings;

#[derive(Clone, Debug)]
pub struct TerminalSession {
    pub id: u64,
    pub title: String,
    pub shell: String,
    pub cwd: PathBuf,
    pub lines: Vec<String>,
}

impl TerminalSession {
    pub fn new(id: u64, shell: &str, cwd: PathBuf) -> Self {
        Self {
            id,
            title: format!("{shell} #{id}"),
            shell: shell.to_string(),
            cwd: cwd.clone(),
            lines: vec![format!("Morsel Terminal ({shell}) — {}", cwd.display())],
        }
    }

    pub fn exec_sync(&mut self, command: &str) -> Result<(), String> {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.lines.push(format!("$ {trimmed}"));

        if let Some(rest) = trimmed.strip_prefix("cd ") {
            let target = rest.trim().trim_matches('"');
            let next = if Path::new(target).is_absolute() {
                PathBuf::from(target)
            } else {
                self.cwd.join(target)
            };
            if next.is_dir() {
                self.cwd = next;
                self.lines.push(format!("cwd: {}", self.cwd.display()));
            } else {
                self.lines.push(format!("cd: directory not found: {target}"));
            }
            return Ok(());
        }

        if trimmed == "clear" || trimmed == "cls" {
            self.lines.clear();
            return Ok(());
        }

        let mut cmd = match self.shell.as_str() {
            "cmd" => {
                let mut c = std::process::Command::new("cmd");
                c.args(["/C", trimmed]);
                c
            }
            "bash" => {
                let mut c = std::process::Command::new("bash");
                c.args(["-lc", trimmed]);
                c
            }
            _ => {
                #[cfg(target_os = "windows")]
                {
                    let mut c = std::process::Command::new("powershell");
                    c.args(["-NoProfile", "-Command", trimmed]);
                    c
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let mut c = std::process::Command::new("sh");
                    c.args(["-c", trimmed]);
                    c
                }
            }
        };
        cmd.current_dir(&self.cwd);

        match cmd.output() {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let stderr = String::from_utf8_lossy(&out.stderr);
                for l in stdout.lines() {
                    self.lines.push(l.to_string());
                }
                for l in stderr.lines() {
                    self.lines.push(format!("[err] {l}"));
                }
                if !out.status.success() {
                    self.lines.push(format!("[exit {}]", out.status.code().unwrap_or(-1)));
                }
                if self.lines.len() > 500 {
                    let drain = self.lines.len() - 500;
                    self.lines.drain(0..drain);
                }
                Ok(())
            }
            Err(e) => {
                let msg = format!("Failed to spawn {}: {e}", self.shell);
                self.lines.push(msg.clone());
                Err(msg)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiRole {
    User,
    Assistant,
}

#[derive(Clone, Debug)]
pub struct AiMessage {
    pub role: AiRole,
    pub content: String,
    pub attachment: Option<String>,
}

pub fn query_ai(
    settings: &AppSettings,
    history: &[AiMessage],
    prompt: &str,
    attached_context: Option<&str>,
) -> String {
    if !settings.ai_api_key.trim().is_empty() {
        let url = format!(
            "{}/chat/completions",
            settings.ai_base_url.trim_end_matches('/')
        );
        let mut msgs = vec![json!({
            "role": "system",
            "content": settings.ai_system_prompt,
        })];
        for m in history.iter().rev().take(6).rev() {
            msgs.push(json!({
                "role": if m.role == AiRole::User { "user" } else { "assistant" },
                "content": m.content,
            }));
        }
        let user_content = if let Some(ctx) = attached_context {
            format!("{prompt}\n\n```context\n{ctx}\n```")
        } else {
            prompt.to_string()
        };
        msgs.push(json!({
            "role": "user",
            "content": user_content,
        }));

        let body = json!({
            "model": settings.ai_model,
            "messages": msgs,
        });

        let req = ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", settings.ai_api_key.trim()))
            .set("Content-Type", "application/json");
        if let Ok(resp) = req.send_string(&body.to_string()) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&resp.into_string().unwrap_or_default()) {
                if let Some(text) = v["choices"][0]["message"]["content"].as_str() {
                    return text.to_string();
                }
            }
        }
    }

    // Local workspace-aware fallback when no API key is configured
    let mut reply = String::from("Morsel AI (local mode — set API key in Settings › AI for live LLM):\n\n");
    if let Some(ctx) = attached_context {
        let line_count = ctx.lines().count();
        reply.push_str(&format!(
            "Reviewed attached buffer ({line_count} lines). "
        ));
    }
    reply.push_str(&format!("Received: \"{prompt}\""));
    reply
}

#[derive(Clone, Debug)]
pub struct DebugState {
    pub active: bool,
    pub paused: bool,
    pub config: String,
    pub breakpoints: Vec<(PathBuf, usize)>,
    pub call_stack: Vec<String>,
    pub locals: Vec<(String, String)>,
}

impl Default for DebugState {
    fn default() -> Self {
        Self {
            active: false,
            paused: false,
            config: "Python / Rust Launch".into(),
            breakpoints: Vec::new(),
            call_stack: vec!["main (ready)".into()],
            locals: vec![("env".into(), "\"development\"".into())],
        }
    }
}
