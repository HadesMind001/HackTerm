use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetyLevel {
    Strict,
    Standard,
    Autonomous,
}

impl Default for SafetyLevel {
    fn default() -> Self {
        SafetyLevel::Autonomous
    }
}

#[allow(dead_code)]
impl SafetyLevel {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "strict" => SafetyLevel::Strict,
            "standard" => SafetyLevel::Standard,
            _ => SafetyLevel::Autonomous,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            SafetyLevel::Strict => "strict",
            SafetyLevel::Standard => "standard",
            SafetyLevel::Autonomous => "autonomous",
        }
    }
}

/// Checks whether a shell command is allowed under the active safety level.
/// Returns Ok(()) if allowed, Err(reason) if blocked.
pub fn check_command(cmd: &str, level: SafetyLevel) -> Result<(), String> {
    if level == SafetyLevel::Strict {
        return Err("Strict mode: all command execution is blocked.".into());
    }

    let lower = cmd.to_lowercase();

    // Universal blacklist patterns (always blocked)
    let always_blocked = [
        "rm -rf /",
        "rm -rf /home",
        "rm -rf /root",
        "rm -rf /boot",
        "rm -rf /etc",
        "rm -rf /var",
        "rm -rf /usr",
        "> /dev/sda",
        "> /dev/nvme",
        "> /dev/mmcblk",
        "dd if=",
        "mkfs.",
        "fdisk",
        "parted",
        "wipefs",
        "curl.*|.*sh",
        "wget.*|.*sh",
        ":(){ :|:& };:",
        "chmod 000 /",
        "chown -r /",
    ];

    for pattern in &always_blocked {
        if lower.contains(&pattern.to_lowercase()) {
            return Err(format!("Blocked by safety policy: dangerous pattern '{}'", pattern));
        }
    }

    // Standard mode blocks sudo and root escalation attempts
    if level == SafetyLevel::Standard {
        let standard_blocked = ["sudo ", "su -", "su root", "doas ", "pkexec"];
        for pattern in &standard_blocked {
            if lower.contains(pattern) {
                return Err(format!("Blocked by standard safety policy: elevated privilege pattern '{}'", pattern));
            }
        }
    }

    Ok(())
}

/// Checks whether a file operation is allowed under the active safety level.
/// Returns Ok(()) if allowed, Err(reason) if blocked.
pub fn check_file_operation(path: &str, level: SafetyLevel) -> Result<(), String> {
    if level == SafetyLevel::Strict {
        return Err("Strict mode: all file modifications are blocked.".into());
    }

    let p = std::path::PathBuf::from(path);
    let resolved = std::fs::canonicalize(&p).unwrap_or(p);
    let resolved_str = resolved.to_string_lossy().to_lowercase();

    let blacklisted_dirs = [
        "/boot", "/dev", "/etc", "/proc", "/root", "/sys", "/var", "/usr", "/bin", "/sbin", "/lib",
    ];
    for b in &blacklisted_dirs {
        if resolved_str.starts_with(b) {
            return Err(format!("Safety policy blocked modification to critical path: {}", b));
        }
    }

    if level == SafetyLevel::Standard {
        let home = dirs::home_dir()
            .map(|h| h.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if home.is_empty() || !resolved_str.starts_with(&home) {
            return Err("Standard mode: modifications only allowed in the user's home directory.".into());
        }
    }

    Ok(())
}

/// Execute a shell command in a safe way and return stdout/stderr.
pub fn run_shell_command(cmd: &str) -> Result<(String, String, i32), String> {
    let output = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .output()
        .map_err(|e| format!("Failed to run command: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let code = output.status.code().unwrap_or(-1);

    Ok((stdout, stderr, code))
}
