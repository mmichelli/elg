//! The optional big model.  It is only ever asked to write the summary of a
//! stopped meeting (promise 8), and only through a model server running on
//! this same computer: any address that is not the local machine is refused,
//! so nothing leaves the device (promise 2).  Works with any server that
//! speaks the common chat-completions format (Ollama, llama.cpp, LM Studio).
use crate::{clock, meeting::Meeting};
use serde_json::{json, Value};
use std::time::Duration;

/// True only for http://localhost, http://127.x.x.x and http://[::1].
pub fn is_local(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') { return false }
    let host = if let Some(v6) = authority.strip_prefix('[') { v6.split(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") };
    host == "localhost" || host == "::1" || (host.starts_with("127.") && host.parse::<std::net::Ipv4Addr>().is_ok())
}

/// Ask the local model for a summary of the meeting.  Blocks; call it from a
/// worker thread.  The answer is plain Markdown.
pub fn enhance(base_url: &str, model: &str, m: &Meeting) -> Result<String, String> {
    if !is_local(base_url) { return Err("The model server must be on this computer (http://localhost…)".into()) }
    if m.segments.is_empty() { return Err("Nothing was transcribed".into()) }
    let transcript: String = m.segments.iter().filter(|s| s.keep).map(|s| format!("[{}] {}: {}\n", clock(s.at), s.speaker, s.text)).collect();
    let prompt = format!("You are writing up a meeting. Using ONLY what is in the transcript and notes below, write a short summary \
        in Markdown: a few bullet points of what was discussed, then decisions, then action items with their owner. \
        Do not add anything that was not said. Keep speaker names exactly as written.\n\n\
        ## Notes typed during the meeting\n{}\n\n## Transcript\n{}", m.notes.trim(), transcript);
    let url = format!("{}/v1/chat/completions", base_url.trim_end_matches('/'));
    let reply: Value = ureq::AgentBuilder::new().timeout(Duration::from_secs(120)).redirects(0).build().post(&url)
        .send_json(json!({"model": model, "temperature": 0.2, "messages": [{"role": "user", "content": prompt}]}))
        .map_err(|e| format!("Local model: {e}"))?
        .into_json().map_err(|e| format!("Local model: {e}"))?;
    let text = reply["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().to_string();
    if text.is_empty() { Err("The local model returned nothing".into()) } else { Ok(text) }
}

#[cfg(test)]
mod tests {
    use super::is_local;
    #[test]
    fn only_this_computer_is_allowed() {
        for ok in ["http://localhost:11434", "http://127.0.0.1:8080/", "http://[::1]:1234", "http://127.1.2.3"] { assert!(is_local(ok), "{ok}") }
        for bad in ["https://localhost", "http://example.com", "http://localhost.evil.com", "http://127.0.0.1@evil.com", "http://evil.com/127.0.0.1",
                    "http://192.168.1.5:11434", "http://127.evil.com", "localhost:11434"] { assert!(!is_local(bad), "{bad}") }
    }
}
