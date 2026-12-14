//! SMBCraft assistant: which AI provider to use, and how to ask it a
//! question grounded in the business data.
//!
//! Transport is `craft_ai::OpenAiCompat` from storytold/craft-libs, which
//! speaks the OpenAI-compatible chat API that Ollama, LM Studio, DeepSeek,
//! OpenAI, OpenRouter and Anthropic all offer. API keys are never stored:
//! settings name an environment variable and the key is read at call time.
//! The provider takes one message, so the instructions, the business context
//! and the recent conversation are folded into a single prompt.

#![forbid(unsafe_code)]

use craft_ai::{GenOpts, OpenAiCompat, Provider};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Preset {
    #[default]
    Ollama,
    LmStudio,
    DeepSeek,
    OpenAi,
    OpenRouter,
    Anthropic,
    Custom,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Preset::Ollama,
        Preset::LmStudio,
        Preset::DeepSeek,
        Preset::OpenAi,
        Preset::OpenRouter,
        Preset::Anthropic,
        Preset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Ollama => "Ollama (local)",
            Preset::LmStudio => "LM Studio (local)",
            Preset::DeepSeek => "DeepSeek",
            Preset::OpenAi => "OpenAI",
            Preset::OpenRouter => "OpenRouter",
            Preset::Anthropic => "Anthropic",
            Preset::Custom => "Custom (OpenAI-compatible)",
        }
    }

    /// API root, ending before `/chat/completions`.
    pub fn endpoint(self) -> &'static str {
        match self {
            Preset::Ollama => "http://localhost:11434/v1",
            Preset::LmStudio => "http://localhost:1234/v1",
            Preset::DeepSeek => "https://api.deepseek.com/v1",
            Preset::OpenAi => "https://api.openai.com/v1",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Anthropic => "https://api.anthropic.com/v1",
            Preset::Custom => "",
        }
    }

    /// Environment variable that holds the key; empty when none is needed.
    pub fn key_env(self) -> &'static str {
        match self {
            Preset::Ollama | Preset::LmStudio | Preset::Custom => "",
            Preset::DeepSeek => "DEEPSEEK_API_KEY",
            Preset::OpenAi => "OPENAI_API_KEY",
            Preset::OpenRouter => "OPENROUTER_API_KEY",
            Preset::Anthropic => "ANTHROPIC_API_KEY",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub preset: Preset,
    pub endpoint: String,
    pub model: String,
    /// Name of the environment variable holding the API key (not the key).
    pub key_env: String,
    pub temperature: f32,
    pub max_tokens: u32,
    /// Send the role-filtered business context with each question.
    pub ground: bool,
    /// Earlier turns sent along with a question.
    pub history_turns: usize,
}

impl Default for AiSettings {
    fn default() -> Self {
        let p = Preset::default();
        Self {
            preset: p,
            endpoint: p.endpoint().into(),
            model: String::new(),
            key_env: p.key_env().into(),
            temperature: 0.3,
            max_tokens: 2048,
            ground: true,
            history_turns: 8,
        }
    }
}

/// Whether the configured key is available, without revealing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStatus {
    NotNeeded,
    Present(String),
    Missing(String),
}

impl AiSettings {
    pub fn apply_preset(&mut self, p: Preset) {
        self.preset = p;
        self.endpoint = p.endpoint().into();
        self.key_env = p.key_env().into();
        self.model.clear();
    }

    pub fn key_status(&self, lookup: &dyn Fn(&str) -> Option<String>) -> KeyStatus {
        let var = self.key_env.trim();
        if var.is_empty() {
            KeyStatus::NotNeeded
        } else if lookup(var).is_some_and(|v| !v.trim().is_empty()) {
            KeyStatus::Present(var.into())
        } else {
            KeyStatus::Missing(var.into())
        }
    }

    fn key(&self, lookup: &dyn Fn(&str) -> Option<String>) -> Result<Option<String>, String> {
        match self.key_status(lookup) {
            KeyStatus::NotNeeded => Ok(None),
            KeyStatus::Present(var) => Ok(lookup(&var).map(|k| k.trim().to_string())),
            KeyStatus::Missing(var) => Err(format!(
                "The API key is not available: set the environment variable {var} and restart, or pick a local provider."
            )),
        }
    }

    /// True when nothing leaves this PC: a loopback endpoint and not an
    /// Ollama cloud model (`name:cloud`), which Ollama forwards to its servers.
    pub fn is_local(&self) -> bool {
        let model = self.model.trim();
        let cloud_model = model.ends_with(":cloud") || model.ends_with("-cloud");
        !cloud_model && OpenAiCompat::new(self.endpoint.trim(), None, model).is_local()
    }

    fn provider(&self, lookup: &dyn Fn(&str) -> Option<String>) -> Result<OpenAiCompat, String> {
        if self.endpoint.trim().is_empty() {
            return Err("No endpoint set. Choose a provider in AI settings.".into());
        }
        Ok(OpenAiCompat::new(
            self.endpoint.trim(),
            self.key(lookup)?,
            self.model.trim(),
        ))
    }
}

pub fn settings_path(db: &Path) -> PathBuf {
    db.with_extension("ai.json")
}

/// Missing or unreadable settings fall back to defaults.
pub fn load(path: &Path) -> AiSettings {
    let mut s: AiSettings = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if !s.temperature.is_finite() {
        s.temperature = 0.3;
    }
    s.temperature = s.temperature.clamp(0.0, 2.0);
    s.max_tokens = s.max_tokens.clamp(64, 32_768);
    s.history_turns = s.history_turns.min(50);
    s
}

pub fn save(path: &Path, s: &AiSettings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub speaker: Speaker,
    pub text: String,
}

impl Turn {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            speaker: Speaker::User,
            text: text.into(),
        }
    }
    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            speaker: Speaker::Assistant,
            text: text.into(),
        }
    }
}

pub const INSTRUCTIONS: &str = "You are the SMBCraft assistant for a small business. \
Answer from the business data below when it is relevant. If the data does not contain the answer, say so; \
never invent figures, names or dates. Amounts are in EUR. Be concise and practical; use short lists for steps.";

/// One prompt: instructions, optional business data, the last
/// `history_turns` turns, then the question.
pub fn build_prompt(
    context: Option<&str>,
    history: &[Turn],
    question: &str,
    history_turns: usize,
) -> String {
    let mut p = String::from(INSTRUCTIONS);
    if let Some(c) = context.filter(|c| !c.trim().is_empty()) {
        p.push_str("\n\n=== Business data (current, read-only) ===\n");
        p.push_str(c.trim_end());
        p.push_str("\n=== End of business data ===");
    }
    let start = history.len().saturating_sub(history_turns);
    let recent = &history[start..];
    if !recent.is_empty() {
        p.push_str("\n\n=== Conversation so far ===");
        for t in recent {
            let who = match t.speaker {
                Speaker::User => "User",
                Speaker::Assistant => "Assistant",
            };
            p.push_str(&format!("\n{who}: {}", t.text.trim()));
        }
    }
    p.push_str("\n\n=== Question ===\n");
    p.push_str(question.trim());
    p
}

/// Reach the endpoint and list the models it offers (no business data sent).
pub fn list_models(
    s: &AiSettings,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<String>, String> {
    let mut provider = s.provider(lookup)?;
    let info = provider.test().map_err(|e| e.to_string())?;
    let mut models = info.models;
    models.sort();
    models.dedup();
    Ok(models)
}

/// Ask one question. Blocking; use [`spawn_ask`] from a UI thread.
pub fn ask(
    s: &AiSettings,
    context: Option<&str>,
    history: &[Turn],
    question: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    if question.trim().is_empty() {
        return Err("Type a question first.".into());
    }
    if s.model.trim().is_empty() {
        return Err("No model selected. Choose one in AI settings (Load models lists what the provider offers).".into());
    }
    let mut provider = s.provider(lookup)?;
    let prompt = build_prompt(
        context.filter(|_| s.ground),
        history,
        question,
        s.history_turns,
    );
    let opts = GenOpts {
        max_tokens: s.max_tokens,
        temperature: s.temperature,
    };
    provider
        .complete(&prompt, &opts)
        .map(|a| a.trim().to_string())
        .map_err(|e| e.to_string())
}

/// Send one prompt exactly as given (workflow AI steps write their own
/// prompts, grounding included). Blocking.
pub fn complete(
    s: &AiSettings,
    prompt: &str,
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<String, String> {
    if s.model.trim().is_empty() {
        return Err("No model selected. Choose one in AI settings (Load models lists what the provider offers).".into());
    }
    let mut provider = s.provider(lookup)?;
    let opts = GenOpts {
        max_tokens: s.max_tokens,
        temperature: s.temperature,
    };
    provider
        .complete(prompt, &opts)
        .map(|a| a.trim().to_string())
        .map_err(|e| e.to_string())
}

/// Answer every prompt in order; the first failure stops the batch.
pub fn complete_all(
    s: &AiSettings,
    prompts: &[String],
    lookup: &dyn Fn(&str) -> Option<String>,
) -> Result<Vec<String>, String> {
    prompts.iter().map(|p| complete(s, p, lookup)).collect()
}

fn env_lookup(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// [`list_models`] on a worker thread, reading the key from the environment.
pub fn spawn_models(s: AiSettings) -> mpsc::Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(list_models(&s, &env_lookup));
    });
    rx
}

/// [`complete_all`] on a worker thread, reading the key from the environment.
pub fn spawn_complete_all(
    s: AiSettings,
    prompts: Vec<String>,
) -> mpsc::Receiver<Result<Vec<String>, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(complete_all(&s, &prompts, &env_lookup));
    });
    rx
}

/// Answers from the configured provider, reading the key from the environment.
pub fn complete_all_env(s: &AiSettings, prompts: &[String]) -> Result<Vec<String>, String> {
    complete_all(s, prompts, &env_lookup)
}

/// [`ask`] on a worker thread, reading the key from the environment.
pub fn spawn_ask(
    s: AiSettings,
    context: Option<String>,
    history: Vec<Turn>,
    question: String,
) -> mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(ask(
            &s,
            context.as_deref(),
            &history,
            &question,
            &env_lookup,
        ));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    fn no_env(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn prompt_keeps_recent_turns_in_order_and_ends_with_the_question() {
        let history: Vec<Turn> = (0..10)
            .map(|i| {
                if i % 2 == 0 {
                    Turn::user(format!("q{i}"))
                } else {
                    Turn::assistant(format!("a{i}"))
                }
            })
            .collect();
        let p = build_prompt(Some("CTX-ROWS"), &history, "final?", 4);
        assert!(p.contains("CTX-ROWS"));
        assert!(!p.contains("q0") && !p.contains("a5"), "old turns dropped");
        let (i6, i9) = (p.find("q6"), p.find("a9"));
        assert!(i6.is_some() && i9.is_some() && i6 < i9, "order kept");
        assert!(p.trim_end().ends_with("final?"));
        let bare = build_prompt(None, &[], "x", 4);
        assert!(!bare.contains("Business data") && !bare.contains("Conversation"));
    }

    #[test]
    fn missing_key_names_the_variable_and_present_key_is_not_echoed() {
        let mut s = AiSettings::default();
        s.apply_preset(Preset::DeepSeek);
        s.model = "deepseek-flash".into();
        let err = ask(&s, None, &[], "hi", &no_env).err().unwrap_or_default();
        assert!(err.contains("DEEPSEEK_API_KEY"));
        let with_key = |n: &str| (n == "DEEPSEEK_API_KEY").then(|| "sk-very-secret".to_string());
        assert_eq!(
            s.key_status(&with_key),
            KeyStatus::Present("DEEPSEEK_API_KEY".into())
        );
        assert!(!format!("{:?}", s.key_status(&with_key)).contains("sk-very-secret"));
    }

    #[test]
    fn presets_switch_endpoint_and_key_and_clear_the_model() {
        let mut s = AiSettings {
            model: "old".into(),
            ..AiSettings::default()
        };
        s.apply_preset(Preset::Anthropic);
        assert!(s.endpoint.starts_with("https://") && s.model.is_empty());
        assert_eq!(s.key_env, "ANTHROPIC_API_KEY");
        assert!(!s.is_local());
        s.apply_preset(Preset::LmStudio);
        assert!(s.is_local() && s.key_env.is_empty());
        s.apply_preset(Preset::Ollama);
        s.model = "deepseek-v4-flash:cloud".into();
        assert!(!s.is_local(), "Ollama cloud models leave the machine");
    }

    #[test]
    fn settings_round_trip_and_survive_corrupt_files() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("smbcraft-ai-{}.ai.json", std::process::id()));
        let mut s = AiSettings::default();
        s.apply_preset(Preset::OpenRouter);
        s.model = "some/model".into();
        s.ground = false;
        assert!(save(&path, &s).is_ok());
        assert_eq!(load(&path), s);
        let _ = std::fs::write(&path, "{ nope");
        assert_eq!(load(&path), AiSettings::default());
        let _ = std::fs::write(&path, r#"{"temperature": 99.0, "max_tokens": 1}"#);
        let clamped = load(&path);
        assert!(clamped.temperature <= 2.0 && clamped.max_tokens >= 64);
        let _ = std::fs::remove_file(&path);
    }

    /// A one-shot local HTTP server that answers like an OpenAI-compatible
    /// endpoint and reports the request bodies it saw.
    fn mock_server(replies: usize) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0");
        let Ok(listener) = listener else {
            return (String::new(), mpsc::channel().1);
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for _ in 0..replies {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let Ok(read_half) = stream.try_clone() else {
                    return;
                };
                let mut reader = BufReader::new(read_half);
                let mut request_line = String::new();
                let _ = reader.read_line(&mut request_line);
                let mut len = 0usize;
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; len];
                let _ = reader.read_exact(&mut body);
                let _ = tx.send(format!(
                    "{} {}",
                    request_line.trim(),
                    String::from_utf8_lossy(&body)
                ));
                let reply = if request_line.starts_with("GET") {
                    r#"{"data":[{"id":"zeta"},{"id":"alpha"},{"id":"alpha"}]}"#.to_string()
                } else {
                    r#"{"choices":[{"message":{"content":"  Two invoices are open.  "},"finish_reason":"stop"}]}"#.to_string()
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                    reply.len()
                );
            }
        });
        (format!("http://127.0.0.1:{port}/v1"), rx)
    }

    #[test]
    fn models_and_answers_round_trip_through_an_openai_compatible_endpoint() {
        let (endpoint, seen) = mock_server(2);
        assert!(!endpoint.is_empty(), "could not bind a local port");
        let s = AiSettings {
            preset: Preset::Custom,
            endpoint,
            model: "alpha".into(),
            key_env: String::new(),
            ..AiSettings::default()
        };
        assert_eq!(
            list_models(&s, &no_env),
            Ok(vec!["alpha".to_string(), "zeta".to_string()])
        );
        let history = [
            Turn::user("earlier question"),
            Turn::assistant("earlier answer"),
        ];
        let answer = ask(&s, Some("INV-ROW-42"), &history, "What is open?", &no_env);
        assert_eq!(answer, Ok("Two invoices are open.".to_string()));
        let requests: Vec<String> = seen.try_iter().collect();
        let chat = requests.iter().find(|r| r.starts_with("POST"));
        let chat = chat.map(String::as_str).unwrap_or_default();
        assert!(chat.contains("\"alpha\"") && chat.contains("INV-ROW-42"));
        assert!(chat.contains("earlier answer") && chat.contains("What is open?"));
    }

    #[test]
    fn grounding_off_keeps_business_data_out_of_the_request() {
        let (endpoint, seen) = mock_server(1);
        let s = AiSettings {
            preset: Preset::Custom,
            endpoint,
            model: "alpha".into(),
            key_env: String::new(),
            ground: false,
            ..AiSettings::default()
        };
        let _ = ask(&s, Some("SECRET-LEDGER"), &[], "hello", &no_env);
        let body: String = seen.try_iter().collect();
        assert!(!body.is_empty() && !body.contains("SECRET-LEDGER"));
    }

    #[test]
    fn complete_sends_the_prompt_as_given_and_needs_a_model() {
        let (endpoint, seen) = mock_server(1);
        let mut s = AiSettings {
            preset: Preset::Custom,
            endpoint,
            model: "alpha".into(),
            key_env: String::new(),
            ..AiSettings::default()
        };
        let out = complete_all(&s, &["WF-PROMPT-9".to_string()], &no_env);
        assert!(out.is_ok_and(|a| a.len() == 1));
        let body: String = seen.try_iter().collect();
        assert!(body.contains("WF-PROMPT-9"));
        s.model.clear();
        assert!(complete(&s, "x", &no_env).is_err());
    }
}
