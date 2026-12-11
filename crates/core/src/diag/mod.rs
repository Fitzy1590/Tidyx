//! Toggle-controlled diagnostics (SPEC §4.8). Off by default: nothing is recorded and no file is opened.
use regex::Regex;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

const KEYS: &str = "swid|espn_s2|token|access[_-]?token|refresh[_-]?token|password|passwd|pwd|secret|api[_-]?key|apikey|authorization|cookie|session[_-]?id|pairing[_-]?code|private[_-]?key|credential";

fn kv() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(&format!(r#"(?i)\b({KEYS})\b(["']?\s*[=:]\s*["']?)([^\s"',;&}}]+)"#)).unwrap())
}
fn bearer() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}").unwrap())
}
fn pairing() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)(pair[^\n]{0,60}?\b)\d{6}\b").unwrap())
}

/// Masks secrets in free text.
pub fn redact(s: &str) -> String {
    // bearer first: otherwise `Authorization: Bearer <tok>` would only mask the word "Bearer"
    let s = bearer().replace_all(s, "$1 [REDACTED]");
    let s = kv().replace_all(&s, "$1$2[REDACTED]");
    pairing().replace_all(&s, "$1[REDACTED]").into_owned()
}

/// Masks secrets in a JSON snapshot: by key name and by string content.
pub fn redact_json(v: &Value) -> Value {
    let key_rx = Regex::new(&format!("(?i)^({KEYS})$|{KEYS}")).unwrap();
    match v {
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), if key_rx.is_match(k) { Value::String("[REDACTED]".into()) } else { redact_json(x) })).collect()),
        Value::Array(a) => Value::Array(a.iter().map(redact_json).collect()),
        Value::String(s) => Value::String(redact(s)),
        o => o.clone(),
    }
}

pub struct Diag {
    on: AtomicBool,
    cap: usize,
    lines: Mutex<VecDeque<String>>,
}

impl Diag {
    pub fn new(cap: usize) -> Self {
        Self { on: AtomicBool::new(false), cap, lines: Mutex::new(VecDeque::new()) }
    }
    pub fn set_enabled(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        if !on {
            self.lines.lock().unwrap().clear();
        }
    }
    pub fn enabled(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }
    /// A single atomic load when disabled. `msg` is only built when enabled.
    pub fn log(&self, level: &str, ts: &str, msg: impl FnOnce() -> String) {
        if !self.enabled() {
            return;
        }
        let line = format!("{ts} {level} {}", redact(&msg()));
        let mut q = self.lines.lock().unwrap();
        if q.len() == self.cap {
            q.pop_front();
        }
        q.push_back(line);
    }
    /// One text report: metadata, sanitized settings, recent log lines.
    pub fn export(&self, meta: &[(&str, &str)], settings: &Value) -> String {
        let mut out = String::from("TidyX diagnostic package\n");
        for (k, v) in meta {
            out += &format!("{k}: {}\n", redact(v));
        }
        out += &format!("\n[settings]\n{}\n\n[log]\n", serde_json::to_string_pretty(&redact_json(settings)).unwrap_or_default());
        for l in self.lines.lock().unwrap().iter() {
            out += l;
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redacts_known_secret_shapes() {
        let cases = [
            ("SWID={ABC-123} ok", "SWID={ABC-123}"),
            ("cookie: espn_s2=AEBxyz123; path=/", "AEBxyz123"),
            ("Authorization: Bearer abcdef123456.xyz", "abcdef123456"),
            ("api_key=sk-live-999", "sk-live-999"),
            ("{\"password\": \"hunter2\"}", "hunter2"),
            ("adb pair 192.168.1.5:4000 code 482916", "482916"),
            ("pairing code: 123456", "123456"),
        ];
        for (input, secret) in cases {
            let o = redact(input);
            assert!(!o.contains(secret), "{input} -> {o}");
            assert!(o.contains("[REDACTED]"), "{input} -> {o}");
        }
        assert_eq!(redact("copied 3 files to D:\\x"), "copied 3 files to D:\\x");
    }

    #[test]
    fn json_redaction_by_key_and_content() {
        let v = json!({"theme":"dark","adbPairingCode":"123456","nested":{"api_key":"k","note":"token=abc"},"list":[{"password":"p"}]});
        let r = redact_json(&v).to_string();
        for s in ["123456", "\"k\"", "abc", "\"p\""] {
            assert!(!r.contains(s), "{s} in {r}");
        }
        assert!(r.contains("dark"));
    }

    #[test]
    fn off_by_default_records_nothing_and_never_builds_message() {
        let d = Diag::new(3);
        d.log("INFO", "t", || panic!("message closure must not run while off"));
        assert!(!d.export(&[], &json!({})).contains("INFO"));
    }

    #[test]
    fn ring_buffer_and_export() {
        let d = Diag::new(2);
        d.set_enabled(true);
        for i in 0..4 {
            d.log("INFO", "t", || format!("line {i} token=SECRET{i}"));
        }
        let out = d.export(&[("version", "0.1.0")], &json!({"cookie":"x"}));
        assert!(out.contains("version: 0.1.0") && out.contains("line 3") && out.contains("line 2"));
        assert!(!out.contains("line 1") && !out.contains("SECRET") && !out.contains("\"x\""));
        d.set_enabled(false);
        assert!(!d.export(&[], &json!({})).contains("line 3"), "turning off clears the buffer");
    }
}
