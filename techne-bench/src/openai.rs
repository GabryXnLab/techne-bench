//! Client OpenAI-compatibile (chat completions con `tools`) per `--live`. Corpo e parsing sono puri e
//! provati su risposte registrate; solo [`OpenAiClient`] fa rete, dietro la feature `live`.

use serde_json::{Value, json};

use crate::provider::{ChatMessage, ChatRequest, ChatResponse, ProviderError, ToolCallRequest, Usage};

/// Corpo della richiesta. `thinking` disattivato: il banco misura il ciclo, non il ragionamento interno
/// (e un modello che pensa pretende `reasoning_content` rimandato a ogni giro).
pub fn build_body(req: &ChatRequest) -> Value {
    let messages: Vec<Value> = req
        .messages
        .iter()
        .map(|m| match m {
            ChatMessage::System { content } => json!({"role": "system", "content": content}),
            ChatMessage::User { content } => json!({"role": "user", "content": content}),
            ChatMessage::Assistant { content, tool_calls } => {
                let mut v = json!({"role": "assistant", "content": content});
                if !tool_calls.is_empty() {
                    v["tool_calls"] = tool_calls
                        .iter()
                        .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args.to_string()}}))
                        .collect();
                }
                v
            }
            ChatMessage::Tool { tool_call_id, content } => json!({"role": "tool", "tool_call_id": tool_call_id, "content": content}),
        })
        .collect();
    let mut body = json!({"model": req.model, "messages": messages, "thinking": {"type": "disabled"}, "temperature": 0.0});
    if !req.tools.is_empty() {
        body["tools"] = req.tools.iter().map(|t| json!({"type": "function", "function": t})).collect();
    }
    body
}

/// Legge una risposta di chat completions: testo, `tool_calls` (argomenti JSON in stringa) e uso, con la
/// cache nella forma DeepSeek (`prompt_cache_hit_tokens`) o OpenAI (`prompt_tokens_details.cached_tokens`).
pub fn parse_response(v: &Value, latency_ms: u64) -> Result<ChatResponse, ProviderError> {
    if let Some(e) = v.get("error") {
        return Err(ProviderError::Http(e.to_string()));
    }
    let msg = v.pointer("/choices/0/message").ok_or_else(|| ProviderError::Http(format!("risposta senza choices: {v}")))?;
    let mut tool_calls = Vec::new();
    for c in msg["tool_calls"].as_array().into_iter().flatten() {
        let raw = c.pointer("/function/arguments").and_then(Value::as_str).unwrap_or("{}");
        // Argomenti non JSON validi: restano come stringa, il banco li conta come chiamata sbagliata.
        let args = serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
        tool_calls.push(ToolCallRequest {
            id: c["id"].as_str().unwrap_or_default().to_string(),
            name: c.pointer("/function/name").and_then(Value::as_str).unwrap_or_default().to_string(),
            args,
        });
    }
    let u = &v["usage"];
    let n = |p: &str| u.pointer(p).and_then(Value::as_u64).map_or(0, |x| x as u32);
    let hit = n("/prompt_cache_hit_tokens").max(n("/prompt_tokens_details/cached_tokens"));
    Ok(ChatResponse {
        content: msg["content"].as_str().unwrap_or_default().to_string(),
        tool_calls,
        usage: Usage { prompt_tokens: n("/prompt_tokens"), completion_tokens: n("/completion_tokens"), cache_hit_tokens: hit },
        latency_ms,
    })
}

#[cfg(feature = "live")]
pub struct OpenAiClient {
    http: reqwest::blocking::Client,
    url: String,
    key: String,
}

#[cfg(feature = "live")]
impl OpenAiClient {
    pub fn new(base_url: &str, key: String) -> Result<Self, ProviderError> {
        let http = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(180)).build().map_err(|e| ProviderError::Http(e.to_string()))?;
        Ok(OpenAiClient { http, url: format!("{}/chat/completions", base_url.trim_end_matches('/')), key })
    }
}

#[cfg(feature = "live")]
impl crate::provider::LlmProvider for OpenAiClient {
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let t0 = std::time::Instant::now();
        let mut last = ProviderError::Http("nessun tentativo".into());
        for attempt in 0..3u64 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_secs(2 * attempt));
            }
            match self.http.post(&self.url).bearer_auth(&self.key).json(&build_body(req)).send() {
                Ok(r) => {
                    let status = r.status();
                    let text = r.text().map_err(|e| ProviderError::Http(e.to_string()))?;
                    if status.is_server_error() || status.as_u16() == 429 {
                        last = ProviderError::Http(format!("{status}: {text}"));
                        continue;
                    }
                    let v: Value = serde_json::from_str(&text).map_err(|e| ProviderError::Http(format!("{status}: {e}: {text}")))?;
                    return parse_response(&v, t0.elapsed().as_millis() as u64);
                }
                Err(e) => last = ProviderError::Http(e.to_string()),
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tool_calls_and_cache_usage() {
        let v = json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
            {"id": "call_1", "type": "function", "function": {"name": "autovalori", "arguments": "{\"n\": 2}"}}]}}],
            "usage": {"prompt_tokens": 100, "completion_tokens": 7, "prompt_cache_hit_tokens": 64, "prompt_cache_miss_tokens": 36}});
        let r = parse_response(&v, 12).unwrap();
        assert_eq!(r.tool_calls, vec![ToolCallRequest { id: "call_1".into(), name: "autovalori".into(), args: json!({"n": 2}) }]);
        assert_eq!(r.usage, Usage { prompt_tokens: 100, completion_tokens: 7, cache_hit_tokens: 64 });
        assert_eq!(r.content, "");
    }

    #[test]
    fn openai_cache_shape_and_error() {
        let v = json!({"choices": [{"message": {"content": "ok"}}], "usage": {"prompt_tokens": 9, "completion_tokens": 1, "prompt_tokens_details": {"cached_tokens": 4}}});
        let r = parse_response(&v, 0).unwrap();
        assert_eq!((r.content.as_str(), r.usage.cache_hit_tokens), ("ok", 4));
        assert!(parse_response(&json!({"error": {"message": "x"}}), 0).is_err());
    }

    #[test]
    fn body_wraps_tools_and_serializes_call_arguments() {
        let req = ChatRequest {
            model: "m".into(),
            messages: vec![
                ChatMessage::User { content: "u".into() },
                ChatMessage::Assistant { content: String::new(), tool_calls: vec![ToolCallRequest { id: "c".into(), name: "f".into(), args: json!({"a": 1}) }] },
                ChatMessage::Tool { tool_call_id: "c".into(), content: "r".into() },
            ],
            tools: vec![json!({"name": "f", "description": "d", "parameters": {"type": "object"}})],
        };
        let b = build_body(&req);
        assert_eq!(b["tools"][0]["function"]["name"], "f");
        assert_eq!(b["messages"][1]["tool_calls"][0]["function"]["arguments"], "{\"a\":1}");
        assert_eq!(b["messages"][2]["tool_call_id"], "c");
    }
}
