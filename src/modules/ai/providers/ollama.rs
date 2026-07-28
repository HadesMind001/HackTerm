use std::sync::mpsc;
use std::thread;

use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::modules::ai::provider::{AIProvider, ProviderMessage, ProviderType, ProviderUpdate, ToolCall, ToolDefinition};

#[derive(Debug, Clone)]
pub struct OllamaProvider {
    pub url: String,
    pub model: String,
}

#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    messages: Vec<ProviderMessage>,
    stream: bool,
    tools: Vec<ToolDefinition>,
}

#[derive(Debug, Deserialize)]
struct OllamaResponse {
    message: Option<OllamaResponseMessage>,
    done: Option<bool>,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaResponseMessage {
    content: Option<String>,
    tool_calls: Option<Vec<ToolCall>>,
}

impl OllamaProvider {
    pub fn new(url: impl Into<String>, model: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            model: model.into(),
        }
    }
}

impl AIProvider for OllamaProvider {
    fn stream_chat(&self, messages: Vec<ProviderMessage>, tools: Vec<ToolDefinition>) -> mpsc::Receiver<ProviderUpdate> {
        let (tx, rx) = mpsc::channel();
        let url = self.url.clone();
        let model = self.model.clone();
        let request = OllamaRequest {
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
                    .post(format!("{}/api/chat", url))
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
                while let Some(item) = futures_util::StreamExt::next(&mut stream).await {
                    match item {
                        Ok(bytes) => {
                            let text = String::from_utf8_lossy(&bytes);
                            for line in text.lines() {
                                if line.is_empty() {
                                    continue;
                                }
                                if let Ok(parsed) = serde_json::from_str::<OllamaResponse>(line) {
                                    if let Some(error) = parsed.error {
                                        let _ = tx.send(ProviderUpdate::Error(error));
                                        return;
                                    }
                                    if let Some(msg) = parsed.message {
                                        if let Some(content) = msg.content {
                                            if !content.is_empty() {
                                                let _ = tx.send(ProviderUpdate::TextChunk(content));
                                            }
                                        }
                                        if let Some(tool_calls) = msg.tool_calls {
                                            for call in tool_calls {
                                                let _ = tx.send(ProviderUpdate::ToolCall(call));
                                            }
                                        }
                                    }
                                    if parsed.done.unwrap_or(false) {
                                        let _ = tx.send(ProviderUpdate::Complete);
                                        return;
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
        let url = format!("{}/api/tags", self.url);
        let client = Client::new();
        match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(async {
                client.get(&url).send().await.map(|r| r.status().is_success()).unwrap_or(false)
            }),
            Err(_) => false,
        }
    }

    fn list_models(&self) -> Vec<String> {
        let url = format!("{}/api/tags", self.url);
        let client = Client::new();
        match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(async {
                if let Ok(resp) = client.get(&url).send().await {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(models) = body.get("models").and_then(|m| m.as_array()) {
                            return models
                                .iter()
                                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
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
        ProviderType::Ollama
    }

    fn model_name(&self) -> String {
        self.model.clone()
    }
}
