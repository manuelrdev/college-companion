use super::{
    routing::{enforce, Purpose},
    types::{AuthMethod, Model, Provider, Usage},
};
use crate::error::{AppError, Result};
use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response};
use serde_json::{json, Value};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct Gateway {
    client: Client,
    test_base: Option<String>,
}
#[derive(Clone)]
pub struct WireMessage {
    pub role: &'static str,
    pub text: String,
    /// Inline images, sent only on Vision-tier turns.
    pub images: Vec<ImagePart>,
}
#[derive(Clone)]
pub struct ImagePart {
    pub mime: &'static str,
    pub base64: String,
}
impl WireMessage {
    pub fn text(role: &'static str, text: String) -> Self {
        Self {
            role,
            text,
            images: vec![],
        }
    }
}
pub struct Generation<'a> {
    pub model: &'a Model,
    pub tier: super::types::Tier,
    pub purpose: Purpose,
    pub effort: Option<&'a str>,
    pub system: &'a str,
    pub messages: &'a [WireMessage],
    pub classifier: bool,
    /// Strict JSON schema (name, schema) for structured study-assistant tasks.
    /// When absent, structured requests use the intent-classifier schema.
    pub schema: Option<(&'a str, &'a Value)>,
    pub auth_method: AuthMethod,
    pub quota_project: Option<&'a str>,
}
#[derive(Default)]
pub struct Completion {
    pub text: String,
    pub usage: Usage,
    pub terminal: bool,
    pub limited: bool,
}

fn network_error(error: reqwest::Error) -> AppError {
    if error.is_timeout() {
        AppError::new("provider_timeout","The provider took too long to respond. Your conversation is saved. You can retry or lower the reasoning effort.")
    } else {
        AppError::new("provider_network","Could not reach the provider. Check your internet connection and try again. Your conversation is saved.")
    }
}
fn protocol_error() -> AppError {
    AppError::new("provider_protocol","The provider returned an invalid or interrupted response. Any received text has been preserved.")
}
fn status_error(response: &Response) -> Result<()> {
    if response.status().is_success() {
        return Ok(());
    }
    let (code,message)=match response.status().as_u16(){
        401|403=>("provider_auth","This provider rejected the key or model access. Reconnect it in Models & providers."),
        404=>("model_unavailable","This model is no longer available to this account. Refresh the provider's models and choose another model in the same tier."),
        429=>("provider_limit","The provider's rate or billing limit was reached. Check your provider account, then retry when ready."),
        400|422=>("provider_request","The provider rejected these model settings or this conversation. Check the model and reasoning effort. No fallback model was called."),
        _=>("provider_unavailable","The provider could not complete the request. Your conversation is saved; no fallback model was called."),
    };
    Err(AppError::new(code, message))
}

impl Gateway {
    pub fn new(test_base: Option<String>) -> Result<Self> {
        if let Some(base) = &test_base {
            let url = reqwest::Url::parse(base).map_err(|_| protocol_error())?;
            if url.scheme() != "http"
                || url.host_str() != Some("127.0.0.1")
                || url.port().is_none()
                || url.path() != "/"
                || url.query().is_some()
                || !url.username().is_empty()
            {
                return Err(AppError::new(
                    "test_configuration",
                    "A test API must be an explicit loopback HTTP origin.",
                ));
            }
        }
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("CollegeCompanion/0.2")
            .build()
            .map_err(network_error)?;
        Ok(Self { client, test_base })
    }
    fn origin(&self, provider: Provider) -> String {
        self.test_base
            .as_ref()
            .map(|base| format!("{}/{}/", base.trim_end_matches('/'), provider.id()))
            .unwrap_or_else(|| match provider {
                Provider::Openai => "https://api.openai.com/".into(),
                Provider::Anthropic => "https://api.anthropic.com/".into(),
                Provider::Gemini => "https://generativelanguage.googleapis.com/".into(),
                Provider::Copilot => "https://api.githubcopilot.com/".into(),
            })
    }
    fn auth(
        &self,
        builder: RequestBuilder,
        provider: Provider,
        key: &str,
        method: AuthMethod,
        project: Option<&str>,
    ) -> RequestBuilder {
        match provider {
            Provider::Openai => builder.bearer_auth(key),
            Provider::Anthropic => builder
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01"),
            Provider::Gemini if method == AuthMethod::Google => {
                let builder = builder.bearer_auth(key);
                if let Some(project) = project {
                    builder.header("x-goog-user-project", project)
                } else {
                    builder
                }
            }
            Provider::Gemini => builder.header("x-goog-api-key", key),
            Provider::Copilot => builder.bearer_auth(key),
        }
    }
    pub async fn discover(&self, provider: Provider, key: &str) -> Result<Vec<String>> {
        self.discover_authenticated(provider, key, AuthMethod::ApiKey, None)
            .await
    }
    pub async fn discover_authenticated(
        &self,
        provider: Provider,
        key: &str,
        method: AuthMethod,
        project: Option<&str>,
    ) -> Result<Vec<String>> {
        if provider == Provider::Copilot {
            return super::copilot::models(key).await;
        }
        let mut ids = vec![];
        let mut cursor = String::new();
        for _ in 0..10 {
            let path = match provider {
                Provider::Openai => "v1/models",
                Provider::Anthropic => "v1/models?limit=100",
                Provider::Gemini => "v1beta/models?pageSize=1000",
                Provider::Copilot => unreachable!(),
            };
            let mut url = reqwest::Url::parse(&format!("{}{path}", self.origin(provider)))
                .map_err(|_| protocol_error())?;
            if !cursor.is_empty() {
                url.query_pairs_mut().append_pair(
                    if provider == Provider::Gemini {
                        "pageToken"
                    } else {
                        "after_id"
                    },
                    &cursor,
                );
            }
            let response = self
                .auth(self.client.get(url), provider, key, method, project)
                .timeout(Duration::from_secs(20))
                .send()
                .await
                .map_err(network_error)?;
            status_error(&response)?;
            let value = bounded_json(response).await?;
            let items = value
                .get(
                    if provider == Provider::Gemini || method == AuthMethod::Chatgpt {
                        "models"
                    } else {
                        "data"
                    },
                )
                .and_then(Value::as_array)
                .ok_or_else(protocol_error)?;
            for item in items {
                if method == AuthMethod::Chatgpt && item["visibility"] != "list" {
                    continue;
                }
                if provider == Provider::Gemini
                    && !item["supportedGenerationMethods"]
                        .as_array()
                        .is_some_and(|methods| methods.iter().any(|m| m == "generateContent"))
                {
                    continue;
                }
                if let Some(id) = item
                    .get(if method == AuthMethod::Chatgpt {
                        "slug"
                    } else if provider == Provider::Gemini {
                        "name"
                    } else {
                        "id"
                    })
                    .and_then(Value::as_str)
                {
                    ids.push(id.trim_start_matches("models/").to_string());
                }
            }
            cursor = match provider {
                Provider::Gemini => value["nextPageToken"].as_str().unwrap_or("").into(),
                Provider::Anthropic if value["has_more"] == true => {
                    value["last_id"].as_str().unwrap_or("").into()
                }
                _ => String::new(),
            };
            if cursor.is_empty() {
                ids.sort();
                ids.dedup();
                return Ok(ids);
            }
        }
        Err(AppError::new(
            "model_list_limit",
            "The provider's model list could not be fully retrieved. Try refreshing it later.",
        ))
    }
    pub async fn generate(
        &self,
        key: &str,
        generation: &Generation<'_>,
        cancel: &CancellationToken,
        mut on_delta: impl FnMut(&str) -> Result<()>,
    ) -> (Completion, Result<()>) {
        if self.test_base.is_none() {
            if let Err(error) = super::billing::require_plan(generation.auth_method) {
                return (Completion::default(), Err(error));
            }
        }
        if generation.model.provider == Provider::Copilot {
            return super::copilot::generate(key, generation, cancel, on_delta).await;
        }
        let mut output = Completion::default();
        let result = async {
            enforce(generation.purpose, generation.tier)?;
            let model = generation.model;
            let body = request_body(generation);
            let path = match model.provider {
                Provider::Openai => "v1/responses".into(),
                Provider::Anthropic => "v1/messages".into(),
                Provider::Gemini => format!(
                    "v1beta/models/{}:{}",
                    model.api_id,
                    if generation.classifier { "generateContent" } else { "streamGenerateContent?alt=sse" },
                ),
                Provider::Copilot => return Err(protocol_error()),
            };
            let request = self.auth(
                self.client.post(format!("{}{path}", self.origin(model.provider))),
                model.provider,
                key,
                generation.auth_method,
                generation.quota_project,
            ).json(&body).timeout(Duration::from_secs(if generation.classifier { 30 } else { 600 }));
            let response = tokio::select! {
                _ = cancel.cancelled() => return Err(canceled()),
                result = request.send() => result.map_err(network_error)?,
            };
            status_error(&response)?;
            if generation.classifier && generation.auth_method!=AuthMethod::Chatgpt {
                let value = tokio::select! {
                    _ = cancel.cancelled() => return Err(canceled()),
                    result = bounded_json(response) => result?,
                };
                parse_complete(model.provider, &value, &mut output)?;
                return Ok(());
            }
            let mut stream = response.bytes_stream();
            let mut decoder = SseDecoder::default();
            loop {
                let chunk = tokio::select! {
                    _ = cancel.cancelled() => return Err(canceled()),
                    result = tokio::time::timeout(Duration::from_secs(90), stream.next()) => result.map_err(|_| {
                        AppError::new("provider_timeout", "The response paused for too long. Received text was saved; you can retry.")
                    })?,
                };
                let Some(chunk) = chunk else { break };
                let chunk = chunk.map_err(network_error)?;
                for event in decoder.push(&chunk)? {
                    if event == "[DONE]" { continue; }
                    let value: Value = serde_json::from_str(&event).map_err(|_| protocol_error())?;
                    let before = output.text.len();
                    parse_event(model.provider, &value, &mut output)?;
                    if output.text.len() > 120_000 {
                        output.text.truncate(before);
                        return Err(AppError::new("response_limit", "The response reached this app's text limit. The received portion is saved; ask a shorter follow-up."));
                    }
                    if output.text.len() > before { on_delta(&output.text[before..])?; }
                }
                if output.terminal && (model.provider != Provider::Gemini || output.usage.output_tokens.is_some()) {
                    break;
                }
            }
            if !output.terminal { return Err(protocol_error()); }
            if output.text.trim().is_empty() {
                return Err(AppError::new("empty_response", "The provider returned no answer text. It may have refused the request or used its output budget for thinking. Try a shorter question or lower reasoning effort."));
            }
            Ok(())
        }.await;
        (output, result)
    }
}
fn canceled() -> AppError {
    AppError::new(
        "canceled",
        "Generation stopped. Received text is saved; provider usage may be incomplete.",
    )
}
async fn bounded_json(response: Response) -> Result<Value> {
    let mut stream = response.bytes_stream();
    let mut bytes = vec![];
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(network_error)?;
        if bytes.len() + chunk.len() > 4_000_000 {
            return Err(protocol_error());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| protocol_error())
}

fn classifier_schema() -> Value {
    json!({"type":"object","properties":{"tier":{"type":"string","enum":["coding","strong"]},"reason":{"type":"string","minLength":1,"maxLength":160}},"required":["tier","reason"],"additionalProperties":false})
}
fn openai_content(m: &WireMessage) -> Value {
    if m.images.is_empty() {
        return json!(m.text);
    }
    let mut parts = vec![json!({"type":"input_text","text":m.text})];
    parts.extend(m.images.iter().map(
        |i| json!({"type":"input_image","image_url":format!("data:{};base64,{}",i.mime,i.base64)}),
    ));
    json!(parts)
}
fn anthropic_content(m: &WireMessage) -> Value {
    if m.images.is_empty() {
        return json!(m.text);
    }
    let mut parts: Vec<Value> = m
        .images
        .iter()
        .map(|i| json!({"type":"image","source":{"type":"base64","media_type":i.mime,"data":i.base64}}))
        .collect();
    parts.push(json!({"type":"text","text":m.text}));
    json!(parts)
}
fn gemini_parts(m: &WireMessage) -> Value {
    let mut parts = vec![json!({"text":m.text})];
    parts.extend(
        m.images
            .iter()
            .map(|i| json!({"inlineData":{"mimeType":i.mime,"data":i.base64}})),
    );
    json!(parts)
}
pub fn request_body(g: &Generation<'_>) -> Value {
    let limit = if g.classifier { 2048 } else { 8192 };
    let default_schema = classifier_schema();
    let (schema_name, schema) = g.schema.unwrap_or(("learning_intent", &default_schema));
    match g.model.provider {
        Provider::Openai => {
            let mut messages = vec![json!({"role":"developer","content":g.system})];
            messages.extend(
                g.messages
                    .iter()
                    .map(|m| json!({"role":m.role,"content":openai_content(m)})),
            );
            let mut body = json!({"model":g.model.api_id,"input":messages,"stream":!g.classifier || g.auth_method==AuthMethod::Chatgpt,"store":false});
            if g.auth_method != AuthMethod::Chatgpt {
                body["max_output_tokens"] = json!(limit);
            }
            if let Some(effort) = g.effort {
                body["reasoning"] = json!({"effort":effort});
            }
            if g.classifier {
                body["text"] = json!({"format":{"type":"json_schema","name":schema_name,"strict":true,"schema":schema}});
            }
            body
        }
        Provider::Anthropic => {
            let mut body = json!({"model":g.model.api_id,"system":g.system,"messages":g.messages.iter().map(|m|json!({"role":m.role,"content":anthropic_content(m)})).collect::<Vec<_>>(),"stream":!g.classifier,"max_tokens":limit});
            let mut config = json!({});
            if let Some(effort) = g.effort {
                config["effort"] = json!(effort);
            }
            if g.classifier {
                config["format"] = json!({"type":"json_schema","schema":schema});
            }
            if config.as_object().is_some_and(|o| !o.is_empty()) {
                body["output_config"] = config;
            }
            body
        }
        Provider::Gemini => {
            let mut config = json!({"maxOutputTokens":limit});
            if let Some(effort) = g.effort {
                config["thinkingConfig"] = json!({"thinkingLevel":effort.to_uppercase()});
            }
            if g.classifier {
                config["responseMimeType"] = json!("application/json");
                config["responseJsonSchema"] = schema.clone();
            }
            json!({"systemInstruction":{"parts":[{"text":g.system}]},"contents":g.messages.iter().map(|m|json!({"role":if m.role=="assistant"{"model"}else{"user"},"parts":gemini_parts(m)})).collect::<Vec<_>>(),"generationConfig":config})
        }
        Provider::Copilot => Value::Null,
    }
}
fn number(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or(0)
}
fn openai_usage(value: &Value) -> Usage {
    Usage {
        input_tokens: value["input_tokens"].as_u64(),
        output_tokens: value["output_tokens"].as_u64(),
        cached_input_tokens: number(&value["input_tokens_details"], "cached_tokens"),
        cache_write_tokens: number(&value["input_tokens_details"], "cache_creation_tokens"),
        reasoning_tokens: number(&value["output_tokens_details"], "reasoning_tokens"),
    }
}
fn gemini_usage(value: &Value) -> Usage {
    let thoughts = number(value, "thoughtsTokenCount");
    Usage {
        input_tokens: value["promptTokenCount"].as_u64(),
        output_tokens: value["candidatesTokenCount"]
            .as_u64()
            .map(|n| n.saturating_add(thoughts)),
        cached_input_tokens: number(value, "cachedContentTokenCount"),
        cache_write_tokens: 0,
        reasoning_tokens: thoughts,
    }
}
fn anthropic_input(value: &Value, usage: &mut Usage) {
    let cached = number(value, "cache_read_input_tokens");
    let write = number(value, "cache_creation_input_tokens");
    usage.input_tokens = value["input_tokens"]
        .as_u64()
        .map(|v| v.saturating_add(cached).saturating_add(write));
    usage.cached_input_tokens = cached;
    usage.cache_write_tokens = write;
    usage.output_tokens = value["output_tokens"].as_u64();
}
fn parse_complete(provider: Provider, value: &Value, output: &mut Completion) -> Result<()> {
    match provider {
        Provider::Openai => {
            for item in value["output"].as_array().ok_or_else(protocol_error)? {
                if let Some(content) = item["content"].as_array() {
                    for part in content {
                        if let Some(text) = part["text"].as_str() {
                            output.text.push_str(text);
                        }
                    }
                }
            }
            output.usage = openai_usage(&value["usage"]);
            output.terminal = value["status"] == "completed";
        }
        Provider::Anthropic => {
            for part in value["content"].as_array().ok_or_else(protocol_error)? {
                if part["type"] == "text" {
                    output.text.push_str(part["text"].as_str().unwrap_or(""));
                }
            }
            anthropic_input(&value["usage"], &mut output.usage);
            output.terminal = true;
        }
        Provider::Gemini => {
            parse_event(provider, value, output)?;
        }
        Provider::Copilot => return Err(protocol_error()),
    };
    if !output.terminal || output.text.is_empty() {
        return Err(protocol_error());
    }
    Ok(())
}
pub fn parse_event(provider: Provider, value: &Value, output: &mut Completion) -> Result<()> {
    match provider {
        Provider::Openai => {
            match value["type"].as_str().unwrap_or("") {
                "response.output_text.delta" | "response.refusal.delta" => output
                    .text
                    .push_str(value["delta"].as_str().ok_or_else(protocol_error)?),
                "response.completed" | "response.incomplete" => {
                    output.usage = openai_usage(&value["response"]["usage"]);
                    output.terminal = true;
                    output.limited = value["type"] == "response.incomplete";
                }
                "error" | "response.failed" => return Err(AppError::new(
                    "provider_generation",
                    "The provider stopped generation with an error. Received text was preserved.",
                )),
                _ => {}
            }
        }
        Provider::Anthropic => match value["type"].as_str().unwrap_or("") {
            "message_start" => anthropic_input(&value["message"]["usage"], &mut output.usage),
            "content_block_delta" if value["delta"]["type"] == "text_delta" => output
                .text
                .push_str(value["delta"]["text"].as_str().ok_or_else(protocol_error)?),
            "message_delta" => {
                if let Some(n) = value["usage"]["output_tokens"].as_u64() {
                    output.usage.output_tokens = Some(n);
                }
                output.limited = value["delta"]["stop_reason"] == "max_tokens";
            }
            "message_stop" => output.terminal = true,
            "error" => {
                return Err(AppError::new(
                    "provider_generation",
                    "Anthropic stopped generation with an error. Received text was preserved.",
                ))
            }
            _ => {}
        },
        Provider::Gemini => {
            if let Some(parts) = value["candidates"][0]["content"]["parts"].as_array() {
                for part in parts {
                    if part["thought"] != true {
                        if let Some(text) = part["text"].as_str() {
                            output.text.push_str(text);
                        }
                    }
                }
            }
            if let Some(reason) = value["candidates"][0]["finishReason"].as_str() {
                output.terminal = true;
                output.limited = reason == "MAX_TOKENS";
            }
            if value.get("usageMetadata").is_some() {
                output.usage = gemini_usage(&value["usageMetadata"]);
            }
            if value.get("error").is_some() || value["promptFeedback"].get("blockReason").is_some()
            {
                return Err(AppError::new(
                    "provider_blocked",
                    "Gemini could not answer this request. Your conversation has been saved.",
                ));
            }
        }
        Provider::Copilot => return Err(protocol_error()),
    }
    Ok(())
}

#[derive(Default)]
pub struct SseDecoder {
    buffer: Vec<u8>,
    data: Vec<String>,
    frame_bytes: usize,
}
impl SseDecoder {
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>> {
        self.buffer.extend_from_slice(bytes);
        if self.buffer.len() > 2_000_000 {
            return Err(protocol_error());
        }
        let mut events = vec![];
        while let Some(end) = self.buffer.iter().position(|b| *b == b'\n') {
            let mut line = self.buffer.drain(..=end).collect::<Vec<_>>();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let line = std::str::from_utf8(&line).map_err(|_| protocol_error())?;
            if line.is_empty() {
                if !self.data.is_empty() {
                    events.push(self.data.join("\n"));
                    self.data.clear();
                    self.frame_bytes = 0;
                }
            } else if let Some(data) = line.strip_prefix("data:") {
                let data = data.strip_prefix(' ').unwrap_or(data);
                self.frame_bytes += data.len();
                if self.frame_bytes > 2_000_000 {
                    return Err(protocol_error());
                }
                self.data.push(data.into());
            }
        }
        Ok(events)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn production_gateway_blocks_api_credentials_before_any_dispatch() {
        let catalog: super::super::types::Catalog =
            serde_json::from_str(include_str!("../../../model-catalog.json")).unwrap();
        let model = catalog
            .models
            .iter()
            .find(|m| m.provider == Provider::Gemini)
            .unwrap();
        for method in [AuthMethod::ApiKey, AuthMethod::Google] {
            let generation = Generation {
                model,
                tier: super::super::types::Tier::Strong,
                purpose: Purpose::ConceptualTutor,
                effort: None,
                system: "Tutor.",
                messages: &[],
                classifier: false,
                schema: None,
                auth_method: method,
                quota_project: None,
            };
            let (completion, result) = Gateway::new(None)
                .unwrap()
                .generate(
                    "not-a-real-credential",
                    &generation,
                    &CancellationToken::new(),
                    |_| panic!("A blocked provider cannot emit text"),
                )
                .await;
            assert!(completion.text.is_empty());
            assert_eq!(result.unwrap_err().code, "plan_only");
        }
    }
    #[test]
    fn chatgpt_plan_requests_stream_and_omit_unsupported_api_fields() {
        let catalog: super::super::types::Catalog =
            serde_json::from_str(include_str!("../../../model-catalog.json")).unwrap();
        let model = catalog
            .models
            .iter()
            .find(|m| m.provider == Provider::Openai)
            .unwrap();
        let messages = [WireMessage {
            role: "user",
            text: "Classify this intent.".into(),
            images: vec![],
        }];
        let generation = Generation {
            model,
            tier: super::super::types::Tier::Cheap,
            purpose: Purpose::IntentClassifier,
            effort: None,
            system: "Return classification JSON only.",
            messages: &messages,
            classifier: true,
            schema: None,
            auth_method: AuthMethod::Chatgpt,
            quota_project: None,
        };
        let body = request_body(&generation);
        assert_eq!(body["stream"], true);
        assert_eq!(body["store"], false);
        assert!(body.get("max_output_tokens").is_none());
        assert_eq!(body["text"]["format"]["type"], "json_schema");
    }
    #[test]
    fn handles_fragmented_utf8_crlf_and_multiline_events() {
        let mut decoder = SseDecoder::default();
        let bytes =
            "event: text\r\ndata: {\"text\":\"λ\"}\r\n\r\ndata: one\ndata: two\n\n".as_bytes();
        let mut frames = vec![];
        for byte in bytes {
            frames.extend(decoder.push(&[*byte]).unwrap());
        }
        assert_eq!(frames, vec!["{\"text\":\"λ\"}", "one\ntwo"]);
    }
    #[test]
    fn normalizes_usage_and_ignores_private_thinking() {
        let mut a = Completion::default();
        parse_event(Provider::Anthropic,&json!({"type":"message_start","message":{"usage":{"input_tokens":10,"cache_read_input_tokens":20,"cache_creation_input_tokens":5,"output_tokens":1}}}),&mut a).unwrap();
        parse_event(Provider::Anthropic,&json!({"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"private"}}),&mut a).unwrap();
        parse_event(
            Provider::Anthropic,
            &json!({"type":"message_delta","usage":{"output_tokens":30}}),
            &mut a,
        )
        .unwrap();
        assert_eq!(a.usage.input_tokens, Some(35));
        assert_eq!(a.usage.output_tokens, Some(30));
        assert!(a.text.is_empty());
        let mut g = Completion::default();
        parse_event(Provider::Gemini,&json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"private"},{"text":"Visible"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":20,"candidatesTokenCount":5,"thoughtsTokenCount":3}}),&mut g).unwrap();
        assert_eq!(g.text, "Visible");
        assert_eq!(g.usage.output_tokens, Some(8));
    }
}
