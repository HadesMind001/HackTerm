use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

use crate::modules::ai::launcher_config::LauncherConfig;
use crate::modules::ai::provider::ToolDefinition;
use crate::modules::ai::safety::{run_shell_command, SafetyLevel};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub message: String,
}

impl ToolResult {
    pub fn success(stdout: impl Into<String>) -> Self {
        let stdout = stdout.into();
        Self {
            success: true,
            stdout,
            stderr: String::new(),
            message: String::new(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            success: false,
            stdout: String::new(),
            stderr: String::new(),
            message: message.into(),
        }
    }
}

pub fn build_tool_registry() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition::new(
            "execute_command",
            "Run a shell command on the local machine and return stdout, stderr, and exit code. Use this sparingly and only for safe operations.",
            build_params(&[(
                "command",
                "The shell command to execute.".into(),
                "string",
                true,
            )]),
        ),
        ToolDefinition::new(
            "read_file",
            "Read the contents of a file on the local machine. Returns the file content or an error message.",
            build_params(&[(
                "path",
                "Absolute path to the file to read.".into(),
                "string",
                true,
            )]),
        ),
        ToolDefinition::new(
            "list_directory",
            "List files and directories inside a given directory. Returns names and basic metadata.",
            build_params(&[(
                "path",
                "Absolute path to the directory to list. Defaults to the user's home directory if omitted.".into(),
                "string",
                false,
            )]),
        ),
        ToolDefinition::new(
            "write_file",
            "Write text content to a file, overwriting existing content if it exists.",
            build_params(&[
                ("path", "Absolute path to the file to write.".into(), "string", true),
                ("content", "Content to write into the file.".into(), "string", true),
            ]),
        ),
        ToolDefinition::new(
            "create_directory",
            "Create a new directory (and any parent directories as needed).",
            build_params(&[("path", "Absolute path of the directory to create.".into(), "string", true)]),
        ),
        ToolDefinition::new(
            "delete_file",
            "Delete a file. Use with caution.",
            build_params(&[("path", "Absolute path to the file to delete.".into(), "string", true)]),
        ),
        ToolDefinition::new(
            "move_file",
            "Move or rename a file or directory from a source path to a destination path.",
            build_params(&[
                ("source", "Absolute source path.".into(), "string", true),
                ("destination", "Absolute destination path.".into(), "string", true),
            ]),
        ),
        ToolDefinition::new(
            "copy_file",
            "Copy a file from a source path to a destination path.",
            build_params(&[
                ("source", "Absolute source path.".into(), "string", true),
                ("destination", "Absolute destination path.".into(), "string", true),
            ]),
        ),
        ToolDefinition::new(
            "system_info",
            "Get current system information such as CPU, memory, disk usage, hostname, and uptime.",
            serde_json::json!({
                "type": "object",
                "properties": {},
            }),
        ),
        ToolDefinition::new(
            "network_info",
            "Get current network information such as interfaces, IP addresses, gateway, and public IP.",
            serde_json::json!({
                "type": "object",
                "properties": {},
            }),
        ),
        ToolDefinition::new(
            "open_website",
            "Open a website in the user's default browser.",
            build_params(&[(
                "url",
                "The full URL to open (e.g. https://www.google.com).".into(),
                "string",
                true,
            )]),
        ),
        ToolDefinition::new(
            "open_application",
            "Open an application by name. On Linux this runs the binary directly first, then falls back to gtk-launch for .desktop files. On macOS it uses 'open -a', and on Windows it uses 'start'.",
            build_params(&[(
                "name",
                "The application name or command to launch (e.g. 'firefox', 'code', 'obs').".into(),
                "string",
                true,
            )]),
        ),
    ]
}

fn build_params(params: &[(&str, &str, &str, bool)]) -> serde_json::Value {
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for (name, desc, kind, is_required) in params {
        let mut prop = serde_json::Map::new();
        prop.insert("type".into(), serde_json::Value::String(kind.to_string()));
        prop.insert("description".into(), serde_json::Value::String(desc.to_string()));
        properties.insert(name.to_string(), serde_json::Value::Object(prop));
        if *is_required {
            required.push(serde_json::Value::String(name.to_string()));
        }
    }
    let mut map = serde_json::Map::new();
    map.insert("type".into(), serde_json::Value::String("object".into()));
    map.insert("properties".into(), serde_json::Value::Object(properties));
    if !required.is_empty() {
        map.insert("required".into(), serde_json::Value::Array(required));
    }
    serde_json::Value::Object(map)
}

pub fn execute_tool(name: &str, arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    match name {
        "execute_command" => execute_command(arguments_json, safety_level),
        "read_file" => read_file(arguments_json),
        "list_directory" => list_directory(arguments_json),
        "write_file" => write_file(arguments_json, safety_level),
        "create_directory" => create_directory(arguments_json, safety_level),
        "delete_file" => delete_file(arguments_json, safety_level),
        "move_file" => move_file(arguments_json, safety_level),
        "copy_file" => copy_file(arguments_json, safety_level),
        "system_info" => system_info(),
        "network_info" => network_info(),
        "open_website" => open_website(arguments_json),
        "open_application" => open_application(arguments_json),
        _ => ToolResult::error(format!("Unknown tool: {}", name)),
    }
}

fn parse_args<T: serde::de::DeserializeOwned>(arguments_json: &str) -> Result<T, ToolResult> {
    serde_json::from_str(arguments_json).map_err(|e| ToolResult::error(format!("Invalid tool arguments: {}", e)))
}

fn execute_command(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let command = match args.get("command").and_then(|v| v.as_str()) {
        Some(c) => c,
        None => return ToolResult::error("Missing 'command' argument"),
    };

    if let Err(reason) = super::safety::check_command(command, safety_level) {
        return ToolResult::error(reason);
    }

    match run_shell_command(command) {
        Ok((stdout, stderr, code)) => ToolResult {
            success: code == 0,
            stdout,
            stderr,
            message: format!("Exit code: {}", code),
        },
        Err(e) => ToolResult::error(e),
    }
}

fn read_file(arguments_json: &str) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolResult::error("Missing 'path' argument"),
    };

    match fs::read_to_string(path) {
        Ok(content) => ToolResult::success(content),
        Err(e) => ToolResult::error(format!("Failed to read file: {}", e)),
    }
}

fn list_directory(arguments_json: &str) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path: PathBuf = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p.into(),
        None => dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")),
    };

    match fs::read_dir(&path) {
        Ok(entries) => {
            let mut lines: Vec<String> = Vec::new();
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let meta = entry.metadata();
                let kind = if meta.as_ref().map(|m| m.is_dir()).unwrap_or(false) { "dir" } else { "file" };
                lines.push(format!("{}\t{}", kind, name));
            }
            lines.sort();
            ToolResult::success(lines.join("\n"))
        }
        Err(e) => ToolResult::error(format!("Failed to list directory: {}", e)),
    }
}

fn write_file(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolResult::error("Missing 'path' argument"),
    };
    let content = match args.get("content").and_then(|v| v.as_str()) {
        Some(c) => c,
        None => return ToolResult::error("Missing 'content' argument"),
    };

    if let Err(reason) = super::safety::check_file_operation(path, safety_level) {
        return ToolResult::error(reason);
    }

    match fs::write(path, content) {
        Ok(_) => ToolResult::success(format!("Successfully wrote to {}", path)),
        Err(e) => ToolResult::error(format!("Failed to write file: {}", e)),
    }
}

fn create_directory(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolResult::error("Missing 'path' argument"),
    };

    if let Err(reason) = super::safety::check_file_operation(path, safety_level) {
        return ToolResult::error(reason);
    }

    match fs::create_dir_all(path) {
        Ok(_) => ToolResult::success(format!("Successfully created directory {}", path)),
        Err(e) => ToolResult::error(format!("Failed to create directory: {}", e)),
    }
}

fn delete_file(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let path = match args.get("path").and_then(|v| v.as_str()) {
        Some(p) => p,
        None => return ToolResult::error("Missing 'path' argument"),
    };

    if let Err(reason) = super::safety::check_file_operation(path, safety_level) {
        return ToolResult::error(reason);
    }

    match fs::remove_file(path) {
        Ok(_) => ToolResult::success(format!("Successfully deleted {}", path)),
        Err(e) => ToolResult::error(format!("Failed to delete file: {}", e)),
    }
}

fn move_file(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let source = match args.get("source").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolResult::error("Missing 'source' argument"),
    };
    let destination = match args.get("destination").and_then(|v| v.as_str()) {
        Some(d) => d,
        None => return ToolResult::error("Missing 'destination' argument"),
    };

    if let Err(reason) = super::safety::check_file_operation(source, safety_level) {
        return ToolResult::error(reason);
    }
    if let Err(reason) = super::safety::check_file_operation(destination, safety_level) {
        return ToolResult::error(reason);
    }

    match fs::rename(source, destination) {
        Ok(_) => ToolResult::success(format!("Moved {} to {}", source, destination)),
        Err(e) => ToolResult::error(format!("Failed to move: {}", e)),
    }
}

fn copy_file(arguments_json: &str, safety_level: SafetyLevel) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let source = match args.get("source").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return ToolResult::error("Missing 'source' argument"),
    };
    let destination = match args.get("destination").and_then(|v| v.as_str()) {
        Some(d) => d,
        None => return ToolResult::error("Missing 'destination' argument"),
    };

    if let Err(reason) = super::safety::check_file_operation(source, safety_level) {
        return ToolResult::error(reason);
    }
    if let Err(reason) = super::safety::check_file_operation(destination, safety_level) {
        return ToolResult::error(reason);
    }

    match fs::copy(source, destination) {
        Ok(_) => ToolResult::success(format!("Copied {} to {}", source, destination)),
        Err(e) => ToolResult::error(format!("Failed to copy: {}", e)),
    }
}

fn system_info() -> ToolResult {
    use sysinfo::{Disks, System};

    let mut info = Vec::new();
    let sys = System::new_all();
    info.push(format!("Hostname: {}", System::host_name().unwrap_or_else(|| "unknown".into())));
    info.push(format!("OS: {}", System::name().unwrap_or_else(|| "unknown".into())));
    info.push(format!("Kernel: {}", System::kernel_version().unwrap_or_else(|| "unknown".into())));
    info.push(format!("CPUs: {}", sys.cpus().len()));

    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    info.push(format!("Memory: {} MB / {} MB", used_mem / 1024 / 1024, total_mem / 1024 / 1024));

    let disks = Disks::new_with_refreshed_list();
    for disk in disks.iter() {
        let total = disk.total_space();
        let available = disk.available_space();
        let used = total.saturating_sub(available);
        if total > 0 {
            info.push(format!("Disk: {} - {}% used", disk.name().to_string_lossy(), (used as f64 / total as f64 * 100.0) as u32));
        }
    }

    ToolResult::success(info.join("\n"))
}

fn open_website(arguments_json: &str) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let url = match args.get("url").and_then(|v| v.as_str()) {
        Some(u) => u,
        None => return ToolResult::error("Missing 'url' argument"),
    };

    let trimmed = url.trim();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return ToolResult::error("URL must use http:// or https:// scheme");
    }

    let config = LauncherConfig::load();
    if let Some(browser) = &config.default_browser {
        let Some(program) = browser.program() else {
            return ToolResult::error("Configured default_browser is empty");
        };
        let mut cmd = std::process::Command::new(program);
        cmd.args(browser.args()).arg(trimmed);
        return spawn_launcher(&mut cmd, "open website", trimmed);
    }

    #[cfg(target_os = "linux")]
    {
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(trimmed);
        return spawn_launcher(&mut cmd, "open website", trimmed);
    }
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        cmd.arg(trimmed);
        return spawn_launcher(&mut cmd, "open website", trimmed);
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/c", "start", "", trimmed]);
        return spawn_launcher(&mut cmd, "open website", trimmed);
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        ToolResult::error("open_website is not supported on this operating system")
    }
}

fn open_application(arguments_json: &str) -> ToolResult {
    let args: serde_json::Value = match parse_args(arguments_json) {
        Ok(v) => v,
        Err(e) => return e,
    };
    let name = match args.get("name").and_then(|v| v.as_str()) {
        Some(n) => n,
        None => return ToolResult::error("Missing 'name' argument"),
    };

    let trimmed = name.trim();
    if trimmed.is_empty() {
        return ToolResult::error("Application name cannot be empty");
    }

    // Honor user-defined preferred apps from the launcher config.
    let config = LauncherConfig::load();
    if let Some(app_cmd) = config.resolve_app(trimmed) {
        let Some(program) = app_cmd.program() else {
            return ToolResult::error("Configured preferred app command is empty");
        };
        let mut cmd = std::process::Command::new(program);
        cmd.args(app_cmd.args());
        return spawn_launcher(&mut cmd, "launch application", trimmed);
    }

    #[cfg(target_os = "linux")]
    {
        // Try the binary directly first to avoid GLib warnings from
        // gtk-launch when it is not needed. Fall back to gtk-launch for
        // .desktop-only applications.
        let mut cmd = std::process::Command::new(trimmed);
        let direct = spawn_launcher(&mut cmd, "launch application", trimmed);
        if direct.success {
            return direct;
        }

        let mut gtk = std::process::Command::new("gtk-launch");
        gtk.arg(trimmed);
        return spawn_launcher(&mut gtk, "launch application", trimmed);
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        cmd.arg("-a").arg(trimmed);
        return spawn_launcher(&mut cmd, "launch application", trimmed);
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/c", "start", "", trimmed]);
        return spawn_launcher(&mut cmd, "launch application", trimmed);
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        ToolResult::error("open_application is not supported on this operating system")
    }
}

/// Spawn a launcher command with stdio fully detached and in its own process
/// group so it survives the parent and isn't blocked by it.
fn spawn_launcher(cmd: &mut std::process::Command, action: &str, target: &str) -> ToolResult {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    match cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(_) => ToolResult::success(format!("{}: {}", action, target)),
        Err(e) => ToolResult::error(format!("Failed to {} {}: {}", action, target, e)),
    }
}

fn network_info() -> ToolResult {
    use std::process::Command;

    let mut info = Vec::new();

    let output = Command::new("ip")
        .args(&["-4", "addr", "show"])
        .output();
    if let Ok(out) = output {
        info.push(String::from_utf8_lossy(&out.stdout).to_string());
    }

    let gateway = Command::new("ip").args(&["route", "show", "default"]).output();
    if let Ok(out) = gateway {
        info.push(String::from_utf8_lossy(&out.stdout).to_string());
    }

    let public_ip = Command::new("curl")
        .args(&["-s", "--connect-timeout", "2", "https://api.ipify.org"])
        .output();
    if let Ok(out) = public_ip {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            info.push(format!("Public IP: {}", s));
        }
    }

    ToolResult::success(info.join("\n"))
}
