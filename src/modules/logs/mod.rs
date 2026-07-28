use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogSource {
    Journalctl,
    Dmesg,
}

pub struct LogState {
    pub source: LogSource,
    pub entries: Vec<LogEntry>,
    pub filter_text: String,
    pub max_lines: u32,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level: String,
    pub message: String,
}

impl LogState {
    pub fn new() -> Self {
        let mut state = Self {
            source: LogSource::Journalctl,
            entries: Vec::new(),
            filter_text: String::new(),
            max_lines: 200,
        };
        state.refresh();
        state
    }

    pub fn set_source(&mut self, source: LogSource) {
        self.source = source;
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        let source = self.source.clone();
        match &source {
            LogSource::Journalctl => self.load_journalctl(),
            LogSource::Dmesg => self.load_dmesg(),
        }
    }

    fn load_journalctl(&mut self) {
        if let Ok(output) = Command::new("journalctl")
            .args(["--no-pager", "-n", &self.max_lines.to_string(), "-o", "short-iso"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if line.is_empty() { continue; }
                let rest = if line.len() > 25 { &line[26..] } else { line };
                let (level, message) = Self::parse_level(rest);
                self.entries.push(LogEntry {
                    level: level.to_string(),
                    message: message.to_string(),
                });
            }
        }
    }

    fn load_dmesg(&mut self) {
        if let Ok(output) = Command::new("dmesg")
            .args(["--time-format=iso", "-T"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines().take(self.max_lines as usize) {
                if line.is_empty() { continue; }
                let (level, message) = Self::parse_level(line);
                self.entries.push(LogEntry {
                    level: level.to_string(),
                    message: message.to_string(),
                });
            }
        }
    }

    pub fn filtered_entries(&self) -> Vec<&LogEntry> {
        if self.filter_text.is_empty() {
            self.entries.iter().collect()
        } else {
            let filter = self.filter_text.to_lowercase();
            self.entries.iter()
                .filter(|e| e.message.to_lowercase().contains(&filter) || e.level.to_lowercase().contains(&filter))
                .collect()
        }
    }

    fn parse_level(line: &str) -> (&str, &str) {
        let upper = line.to_uppercase();
        if upper.contains("[ERROR]") || upper.contains("ERROR") || upper.contains("ERR]") {
            ("ERROR", line)
        } else if upper.contains("[WARN]") || upper.contains("WARNING") {
            ("WARN", line)
        } else if upper.contains("[DEBUG]") || upper.contains("DEBUG") {
            ("DEBUG", line)
        } else if upper.contains("CRITICAL") || upper.contains("FATAL") {
            ("CRIT", line)
        } else {
            ("INFO", line)
        }
    }
}
