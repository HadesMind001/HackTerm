use std::sync::mpsc;
use std::thread;

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::modules::ai::provider::{AIProvider, ProviderMessage, ProviderType, ProviderUpdate, ToolCall, ToolDefinition};

#[derive(Debug, Clone)]
pub struct OpenAiProvider {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
}

#[derive(Debug, Serialize)]
struct OpenAiRequest {
    model: String,
    messages: Vec<ProviderMessage>,
    stream: bool,
    tools: Vec<ToolDefinition>,
}

#[derive(Debug, Deserialize)]
struct OpenAiStreamChunk {
    choices: Option<Vec<OpenAiChoice>>,
    error: Option<OpenAiError>,
}

#[derive(Debug, Deserialize)]
struct OpenAiChoice {
    delta: Option<OpenAiDelta>,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct OpenAiDelta {
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<OpenAiToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
struct OpenAiToolCallDelta {
    index: usize,
    id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    function: Option<OpenAiFunctionDelta>,
}

#[derive(Debug, Deserialize)]
struct OpenAiFunctionDelta {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OpenAiError {
    message: String,
    #[serde(rename = "type")]
    #[allow(dead_code)]
    error_type: Option<String>,
}

#[allow(dead_code)]
impl OpenAiProvider {
    pub fn new(api_key: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            model: model.into(),
            base_url: "https://api.openai.com/v1".into(),
        }
    }

    pub fn with_base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }
}

impl AIProvider for OpenAiProvider {
    fn stream_chat(&self, messages: Vec<ProviderMessage>, tools: Vec<ToolDefinition>) -> mpsc::Receiver<ProviderUpdate> {
        let (tx, rx) = mpsc::channel();
        let api_key = self.api_key.clone();
        let model = self.model.clone();
        let base_url = self.base_url.clone();

        let request = OpenAiRequest {
            model,
            messages,
            stream: true,
            tools,
        };

        thread::spawn(move || {
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(ProviderUpdate::Error(format!("Runtime: {}", e)));
                    return;
                }
            };

            rt.block_on(async {
                let client = Client::new();
                let response = match client
                    .post(format!("{}/chat/completions", base_url))
                    .header("Authorization", format!("Bearer {}", api_key))
                    .header("Content-Type", "application/json")
                    .json(&request)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = tx.send(ProviderUpdate::Error(format!("Request failed: {}", e)));
                        return;
                    }
                };

                let status = response.status();
                if !status.is_success() {
                    let body = response.text().await.unwrap_or_default();
                    let _ = tx.send(ProviderUpdate::Error(format!("HTTP {}: {}", status, body)));
                    return;
                }

                let mut stream = response.bytes_stream();
                let mut tool_call_buffer: std::collections::HashMap<usize, OpenAiToolCallDelta> = std::collections::HashMap::new();

                while let Some(item) = futures_util::StreamExt::next(&mut stream).await {
                    match item {
                        Ok(bytes) => {
                            let text = String::from_utf8_lossy(&bytes);
                            for line in text.lines() {
                                let line = line.trim();
                                if line.is_empty() || line == ": done" || line.starts_with(":") {
                                    continue;
                                }
                                if !line.starts_with("data: ") {
                                    continue;
                                }
                                let data = &line[6..];
                                if data == "[DONE]" {
                                    let _ = tx.send(ProviderUpdate::Complete);
                                    continue;
                                }

                                let parsed: OpenAiStreamChunk = match serde_json::from_str(data) {
                                    Ok(v) => v,
                                    Err(_) => continue,
                                };

                                if let Some(error) = parsed.error {
                                    let _ = tx.send(ProviderUpdate::Error(error.message));
                                    return;
                                }

                                if let Some(choices) = parsed.choices {
                                    for choice in choices {
                                        if let Some(delta) = choice.delta {
                                            if let Some(content) = delta.content {
                                                if !content.is_empty() {
                                                    let _ = tx.send(ProviderUpdate::TextChunk(content));
                                                }
                                            }
                                            if let Some(tcs) = delta.tool_calls {
                                                for tc in tcs {
                                                    let entry = tool_call_buffer.entry(tc.index).or_insert(OpenAiToolCallDelta {
                                                        index: tc.index,
                                                        id: None,
                                                        kind: None,
                                                        function: None,
                                                    });
                                                    if let Some(id) = tc.id {
                                                        entry.id = Some(id);
                                                    }
                                                    if let Some(kind) = tc.kind {
                                                        entry.kind = Some(kind);
                                                    }
                                                    if let Some(func) = tc.function {
                                                        let entry_func = entry.function.get_or_insert(OpenAiFunctionDelta { name: None, arguments: None });
                                                        if let Some(name) = func.name {
                                                            entry_func.name = Some(name);
                                                        }
                                                        if let Some(args) = func.arguments {
                                                            if let Some(existing) = &mut entry_func.arguments {
                                                                existing.push_str(&args);
                                                            } else {
                                                                entry_func.arguments = Some(args);
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if choice.finish_reason.as_deref() == Some("tool_calls") {
                                            for (_, tc) in &tool_call_buffer {
                                                if let Some(name) = &tc.function.as_ref().and_then(|f| f.name.clone()) {
                                                    let id = tc.id.clone().unwrap_or_else(|| format!("call_{}", tc.index));
                                                    let arguments = tc.function.as_ref().and_then(|f| f.arguments.clone()).unwrap_or_default();
                                                    let call = ToolCall::new(id, name.clone(), arguments);
                                                    let _ = tx.send(ProviderUpdate::ToolCall(call));
                                                }
                                            }
                                            tool_call_buffer.clear();
                                        }
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(ProviderUpdate::Error(format!("Stream error: {}", e)));
                            return;
                        }
                    }
                }
                let _ = tx.send(ProviderUpdate::Complete);
            });
        });

        rx
    }

    fn check_connection(&self) -> bool {
        if self.api_key.is_empty() {
            return false;
        }
        let client = Client::new();
        match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(async {
                client
                    .get(format!("{}/models", self.base_url))
                    .header("Authorization", format!("Bearer {}", self.api_key))
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .unwrap_or(false)
            }),
            Err(_) => false,
        }
    }

    fn list_models(&self) -> Vec<String> {
        if self.api_key.is_empty() {
            return Vec::new();
        }
        let client = Client::new();
        match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(async {
                let response = client
                    .get(format!("{}/models", self.base_url))
                    .header("Authorization", format!("Bearer {}", self.api_key))
                    .send()
                    .await;
                if let Ok(resp) = response {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(data) = body.get("data").and_then(|d| d.as_array()) {
                            return data
                                .iter()
                                .filter_map(|m| m.get("id").and_then(|n| n.as_str()).map(|s| s.to_string()))
                                .collect();
                        }
                    }
                }
                Vec::new()
            }),
            Err(_) => Vec::new(),
        }
    }

    fn provider_type(&self) -> ProviderType {
        ProviderType::OpenAi
    }

    fn model_name(&self) -> String {
        self.model.clone()
    }
}
