//! Online translation through Google Translate's free web endpoint (the one its website widget uses): much better
//! than the small offline models on names and long sentences, ~0.2 s. Only the caption text is sent, never audio.
//! Not an official API: it may be rate-limited or closed some day, so the caller falls back to offline.

use std::time::Duration;

fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(3)))
            .user_agent("Mozilla/5.0")
            .build()
            .into()
    })
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Translate `text` from `from` to `to` (language codes: uk, en).
pub fn translate(from: &str, to: &str, text: &str) -> Result<String, String> {
    let parts = parts(from, to, text)?;
    let out: String = parts.into_iter().map(|(_, t)| t).collect();
    if out.trim().is_empty() {
        return Err("empty answer".into());
    }
    Ok(out.trim().to_string())
}

/// The answer as (original, translation) per sentence.
fn parts(from: &str, to: &str, text: &str) -> Result<Vec<(String, String)>, String> {
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={from}&tl={to}&dt=t&q={}",
        encode(text)
    );
    let body = agent()
        .get(&url)
        .call()
        .map_err(|e| e.to_string())?
        .into_body()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    // [[["translated", "original", ...], ...], ...]: the sentences' translations in order
    let parts = v.get(0).and_then(|x| x.as_array()).ok_or("unexpected answer")?;
    Ok(parts
        .iter()
        .filter_map(|p| {
            let t = p.get(0)?.as_str()?;
            let o = p.get(1)?.as_str()?;
            Some((o.to_string(), t.to_string()))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_utf8() {
        assert_eq!(super::encode("Ми, 18 років?"), "%D0%9C%D0%B8%2C%2018%20%D1%80%D0%BE%D0%BA%D1%96%D0%B2%3F");
    }
}
