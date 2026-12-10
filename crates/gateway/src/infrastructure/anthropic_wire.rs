//! The request body as Anthropic receives it: the model swapped in place.

use std::borrow::Cow;

use axum::body::Bytes;
use serde_json::Value;

use crate::domain::model_choice::ALIAS;

/// Replace the model value, leaving every other byte of the body as sent.
pub fn set_model(body: &Bytes, model: &str) -> Bytes {
    let needle = format!("\"model\":\"{ALIAS}\"");
    // A valid UTF-8 body (every JSON request) is searched in place: `from_utf8_lossy`
    // walks it far slower than `from_utf8` checks it.
    let text = match std::str::from_utf8(body) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => String::from_utf8_lossy(body),
    };
    if let Some(i) = text.find(&needle) {
        // Sized exactly: a longer model name used to outgrow the buffer and copy the
        // whole multi-megabyte body a second time.
        let replacement = format!("\"model\":\"{model}\"");
        let mut out = String::with_capacity(text.len() - needle.len() + replacement.len());
        out.push_str(&text[..i]);
        out.push_str(&replacement);
        out.push_str(&text[i + needle.len()..]);
        return Bytes::from(out);
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(mut v) => {
            v["model"] = Value::String(model.into());
            serde_json::to_vec(&v).map(Bytes::from).unwrap_or_else(|_| body.clone())
        }
        Err(_) => body.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_model_value_changes() {
        let body = Bytes::from_static(br#"{"model":"jev-code","messages":[{"role":"user","content":"h\u00e9 \"model\":\"jev-code\""}]}"#);
        let out = set_model(&body, "claude-sonnet-4-5");
        assert_eq!(&out[..], &br#"{"model":"claude-sonnet-4-5","messages":[{"role":"user","content":"h\u00e9 \"model\":\"jev-code\""}]}"#[..]);
        assert_eq!(&set_model(&body, "m")[..], &br#"{"model":"m","messages":[{"role":"user","content":"h\u00e9 \"model\":\"jev-code\""}]}"#[..]);
        let spaced = Bytes::from_static(br#"{"stream":true, "model": "jev-code"}"#);
        assert_eq!(&set_model(&spaced, "m")[..], &br#"{"model":"m","stream":true}"#[..]);
        let accented = Bytes::from("{\"model\":\"jev-code\",\"x\":\"hé ✓\"}");
        assert_eq!(&set_model(&accented, "claude-haiku")[..], "{\"model\":\"claude-haiku\",\"x\":\"hé ✓\"}".as_bytes());
        let invalid = Bytes::from_static(b"{\"model\":\"jev-code\",\"x\":\"\xff\"}");
        assert_eq!(&set_model(&invalid, "m")[..], "{\"model\":\"m\",\"x\":\"\u{fffd}\"}".as_bytes());
    }
}
