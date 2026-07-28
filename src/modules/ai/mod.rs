use std::sync::mpsc;
use std::thread;

pub mod provider;
mod providers;
mod tools;
pub mod safety;
mod launcher_config;


use crate::modules::ai::provider::{AIProvider, MessageRole, ProviderMessage, ProviderType, ProviderUpdate, ToolCall, ToolDefinition};
use crate::modules::ai::providers::{OllamaProvider, OpenAiProvider};
use crate::modules::ai::safety::SafetyLevel;
use crate::modules::ai::tools::{build_tool_registry, execute_tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub content: String,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub tool_call_id: Option<String>,
    pub name: Option<String>,
    pub collapsed: bool,
}

impl ChatMessage {
    pub fn to_provider_message(&self) -> ProviderMessage {
        let role = match self.role {
            ChatRole::User => MessageRole::User,
            ChatRole::Assistant => MessageRole::Assistant,
            ChatRole::Tool => MessageRole::Tool,
        };
        ProviderMessage {
            role,
            content: self.content.clone(),
            tool_calls: self.tool_calls.clone(),
            tool_call_id: self.tool_call_id.clone(),
            name: self.name.clone(),
        }
    }
}

pub struct AIState {
    pub messages: Vec<ChatMessage>,
    pub input_text: String,
    pub selected_model: String,
    pub available_models: Vec<String>,
    pub is_generating: bool,
    pub is_available: bool,
    pub provider_type: ProviderType,
    pub ollama_url: String,
    pub openai_api_key: String,
    pub openai_base_url: String,
    pub system_prompt: String,
    pub persona_name: String,
    pub safety_level: SafetyLevel,
    pub enable_proactive: bool,
    pub current_tool_status: Option<String>,
    pub stream_activity: f32,

    tools: Vec<ToolDefinition>,
    rx: Option<mpsc::Receiver<ProviderUpdate>>,
    pending_content: String,
    availability_rx: Option<mpsc::Receiver<(bool, Vec<String>)>>,
    pending_tool_calls: Vec<ToolCall>,
    awaiting_tool_results: bool,
    tool_result_rx: Option<mpsc::Receiver<Vec<(ToolCall, crate::modules::ai::tools::ToolResult)>>>,
}

impl AIState {
    pub fn new() -> Self {
        let tools = build_tool_registry();
        let mut state = Self {
            messages: Vec::new(),
            input_text: String::new(),
            selected_model: String::new(),
            available_models: Vec::new(),
            is_generating: false,
            is_available: false,
            provider_type: ProviderType::Ollama,
            ollama_url: "http://localhost:11434".into(),
            openai_api_key: String::new(),
            openai_base_url: "https://api.openai.com/v1".into(),
            system_prompt: String::new(),
            persona_name: "JARVIS".into(),
            safety_level: SafetyLevel::Autonomous,
            enable_proactive: true,
            current_tool_status: None,
            stream_activity: 0.0,
            tools,
            rx: None,
            pending_content: String::new(),
            availability_rx: None,
            pending_tool_calls: Vec::new(),
            awaiting_tool_results: false,
            tool_result_rx: None,
        };
        state.check_availability_async();
        state
    }

    pub fn default_system_prompt(&self) -> String {
        format!(
            "You are {}, an autonomous AI assistant embedded in CyberTerm, a futuristic Linux terminal emulator. \
            You can control the user's PC using the available tools, including opening websites and launching applications. \
            Be concise, helpful, and proactive. When you need to run a command, read a file, open a website, or launch an app, use a tool call. \
            When returning bash commands in text, format them in fenced code blocks. \
            If a command fails, explain the error briefly and suggest a fix. \
            Current safety mode: {}. You may execute safe shell commands automatically; dangerous patterns are blocked.",
            self.persona_name,
            self.safety_level.as_str(),
        )
    }

    fn build_provider(&self) -> Option<Box<dyn AIProvider + Send + Sync>> {
        match self.provider_type {
            ProviderType::Ollama => {
                let model = if self.selected_model.is_empty() {
                    self.available_models.first().cloned().unwrap_or_default()
                } else {
                    self.selected_model.clone()
                };
                if !model.is_empty() {
                    Some(Box::new(OllamaProvider::new(self.ollama_url.clone(), model)) as Box<dyn AIProvider + Send + Sync>)
                } else {
                    None
                }
            }
            ProviderType::OpenAi => {
                if !self.openai_api_key.is_empty() && !self.selected_model.is_empty() {
                    let provider = OpenAiProvider::new(self.openai_api_key.clone(), self.selected_model.clone())
                        .with_base_url(self.openai_base_url.clone());
                    Some(Box::new(provider) as Box<dyn AIProvider + Send + Sync>)
                } else {
                    None
                }
            }
        }
    }

    /// Non-blocking availability probe. Results are applied in `update()`.
    pub fn check_availability_async(&mut self) {
        if self.availability_rx.is_some() {
            return;
        }

        let (tx, rx) = mpsc::channel::<(bool, Vec<String>)>();
        self.availability_rx = Some(rx);

        // If we can build a provider, use it asynchronously; otherwise fall back to Ollama probe.
        if let Some(provider) = self.build_provider() {
            thread::spawn(move || {
                let available = provider.check_connection();
                let models = provider.list_models();
                let _ = tx.send((available, models));
            });
            return;
        }

        let url = self.ollama_url.clone();
        thread::spawn(move || {
            let client = reqwest::Client::new();
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(_) => {
                    let _ = tx.send((false, Vec::new()));
                    return;
                }
            };

            let (available, models) = rt.block_on(async {
                let tags_url = format!("{}/api/tags", url);
                let available = client
                    .get(&tags_url)
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .unwrap_or(false);

                if !available {
                    return (false, Vec::new());
                }

                if let Ok(resp) = client.get(&tags_url).send().await {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(models) = body.get("models").and_then(|m| m.as_array()) {
                            let models: Vec<String> = models
                                .iter()
                                .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                                .collect();
                            return (true, models);
                        }
                    }
                }
                (true, Vec::new())
            });

            let _ = tx.send((available, models));
        });
    }

    /// Poll incoming streamed chunks and availability results. Call once per frame.
    pub fn update(&mut self) {
        let updates: Vec<ProviderUpdate> = self.rx.as_ref().map(|rx| {
            let mut updates = Vec::new();
            while let Ok(update) = rx.try_recv() {
                updates.push(update);
            }
            updates
        }).unwrap_or_default();

        for update in updates {
            match update {
                ProviderUpdate::TextChunk(chunk) => {
                    self.pending_content.push_str(&chunk);
                    self.stream_activity = 1.0;
                    if let Some(last) = self.messages.last_mut() {
                        if last.role == ChatRole::Assistant {
                            last.content.push_str(&chunk);
                        }
                    }
                }
                ProviderUpdate::ToolCall(call) => {
                    self.pending_tool_calls.push(call);
                }                    ProviderUpdate::Complete => {
                        let calls = std::mem::take(&mut self.pending_tool_calls);
                        if calls.is_empty() {
                            self.is_generating = false;
                            self.pending_content.clear();
                            self.current_tool_status = None;
                        } else {
                            // Store the tool calls on the assistant message that requested them.
                            if let Some(last) = self.messages.last_mut() {
                                if last.role == ChatRole::Assistant {
                                    last.tool_calls = Some(calls.clone());
                                }
                            }
                            self.execute_pending_tool_calls(calls);
                        }
                    }                    ProviderUpdate::Error(err) => {        self.messages.push(ChatMessage {
            role: ChatRole::Assistant,
            content: format!("Error: {}", err),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            collapsed: false,
        });
                        self.is_generating = false;
                        self.pending_content.clear();
                        self.current_tool_status = None;
                    }
            }
        }

        // Handle tool execution results
        if let Some(rx) = &self.tool_result_rx {
            while let Ok(results) = rx.try_recv() {
                for (call, result) in results {
                    let content = if result.success {
                        format!("{}\n{}", result.stdout, result.stderr).trim().to_string()
                    } else {
                        format!("ERROR: {}\n{}", result.message, result.stderr).trim().to_string()
                    };
                    self.messages.push(ChatMessage {
                        role: ChatRole::Tool,
                        content,
                        tool_calls: None,
                        tool_call_id: Some(call.id.clone()),
                        name: Some(call.function.name.clone()),
                        collapsed: true,
                    });
                }
                self.awaiting_tool_results = false;
                self.current_tool_status = None;
            }
        }

        // After all tool results are received, restart the stream automatically
        if !self.awaiting_tool_results && !self.is_generating && self.messages.last().map_or(false, |m| m.role == ChatRole::Tool) {
            self.start_stream_internal();
        }

        if let Some(rx) = &self.availability_rx {
            if let Ok((available, models)) = rx.try_recv() {
                self.is_available = available;
                self.available_models = models;
                if self.selected_model.is_empty() && !self.available_models.is_empty() {
                    self.selected_model = self.available_models[0].clone();
                }
                self.availability_rx = None;
            }
        }

        // Decay streaming activity for the JARVIS voice waveform.
        let decay_rate = 2.0; // per second
        self.stream_activity = (self.stream_activity - decay_rate * 0.016).max(0.0);
    }

    fn execute_pending_tool_calls(&mut self, calls: Vec<ToolCall>) {
        if calls.is_empty() {
            return;
        }

        self.current_tool_status = Some(format!("Running {} tool(s)...", calls.len()));
        self.awaiting_tool_results = true;
        self.is_generating = false;

        let (tx, rx) = mpsc::channel();
        self.tool_result_rx = Some(rx);
        let safety = self.safety_level;

        thread::spawn(move || {
            let mut results = Vec::new();
            for call in calls {
                let result = execute_tool(&call.function.name, &call.function.arguments, safety);
                results.push((call, result));
            }
            let _ = tx.send(results);
        });
    }

    fn build_messages_for_provider(&self) -> Vec<ProviderMessage> {
        let mut full_messages = vec![ProviderMessage::system(self.system_prompt.clone())];
        for msg in &self.messages {
            full_messages.push(msg.to_provider_message());
        }
        full_messages
    }

    fn start_stream_internal(&mut self) {
        let provider = match self.build_provider() {
            Some(p) => p,
            None => {
            self.messages.push(ChatMessage {
                role: ChatRole::Assistant,
                content: "Error: Could not build an AI provider. Please check your model, API key, and connection settings.".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                collapsed: false,
            });
                return;
            }
        };

        let messages = self.build_messages_for_provider();
        let tools = self.tools.clone();

        self.rx = Some(provider.stream_chat(messages, tools));
        self.is_generating = true;
        self.pending_content.clear();
    }

    pub fn ask(&mut self, prompt: &str) {
        if self.system_prompt.is_empty() {
            self.system_prompt = self.default_system_prompt();
        }

        // Ensure we have a usable provider before adding the assistant placeholder.
        if self.build_provider().is_none() {
            self.messages.push(ChatMessage {
                role: ChatRole::Assistant,
                content: "Error: No AI model is available. Check that Ollama is running or that an OpenAI API key and model are configured.".into(),
                tool_calls: None,
                tool_call_id: None,
                name: None,
                collapsed: false,
            });
            return;
        }

        self.messages.push(ChatMessage {
            role: ChatRole::User,
            content: prompt.to_string(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            collapsed: false,
        });

        self.messages.push(ChatMessage {
            role: ChatRole::Assistant,
            content: String::new(),
            tool_calls: None,
            tool_call_id: None,
            name: None,
            collapsed: false,
        });

        self.start_stream_internal();
    }

    pub fn explain_output(&mut self, output: &str) {
        let prompt = format!("Explain the following terminal output concisely:\n\n{}", output);
        self.ask(&prompt);
    }

    pub fn summarize_output(&mut self, output: &str) {
        let prompt = format!("Summarize the following terminal output concisely:\n\n{}", output);
        self.ask(&prompt);
    }

    pub fn generate_command(&mut self, description: &str) {
        let prompt = format!("Generate a bash command for: {}", description);
        self.ask(&prompt);
    }

    pub fn clear_conversation(&mut self) {
        self.messages.clear();
        self.pending_content.clear();
        self.is_generating = false;
        self.pending_tool_calls.clear();
        self.awaiting_tool_results = false;
        self.tool_result_rx = None;
        self.current_tool_status = None;
    }

    pub fn cancel_generation(&mut self) {
        self.is_generating = false;
        self.pending_content.clear();
        self.rx = None;
        self.current_tool_status = None;
        self.pending_tool_calls.clear();
        self.awaiting_tool_results = false;
        if let Some(last) = self.messages.last() {
            if last.role == ChatRole::Assistant && last.content.is_empty() && last.tool_calls.is_none() {
                self.messages.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn ask_ollama_no_error() {
        // Pick a model that is known to be available and supports tools.
        let mut ai = AIState::new();
        ai.selected_model = "llama3.1:latest".into();
        ai.persona_name = "JARVIS".into();

        // Wait up to 10 seconds for Ollama availability.
        let start = Instant::now();
        while !ai.is_available && start.elapsed().as_secs() < 10 {
            ai.update();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        if !ai.is_available {
            eprintln!("Ollama not available, skipping live test");
            return;
        }

        ai.ask("Say hello and tell me your name.");

        let start = Instant::now();
        while ai.is_generating && start.elapsed().as_secs() < 30 {
            ai.update();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        for msg in &ai.messages {
            println!("{:?}: {}", msg.role, msg.content);
        }

        let assistant_messages: Vec<_> = ai.messages.iter().filter(|m| m.role == ChatRole::Assistant).collect();
        assert!(!assistant_messages.is_empty(), "No assistant response received");
        for msg in assistant_messages {
            assert!(!msg.content.starts_with("Error:"), "Assistant returned an error: {}", msg.content);
        }
    }
}

pub fn extract_code_block(text: &str) -> Option<String> {
    let start = text.find("```")?;
    let after_open = &text[start + 3..];
    let end = after_open.find("```")?;
    let block = after_open[..end].trim();

    if let Some(pos) = block.find('\n') {
        let first = &block[..pos].trim();
        if !first.is_empty() && first.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '+' || c == '_' || c == '.') {
            return Some(block[pos + 1..].trim().to_string());
        }
    }

    Some(block.to_string())
}
