use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SSHHost {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub key_path: Option<String>,
    pub group: Option<String>,
}

pub struct SSHState {
    pub hosts: Vec<SSHHost>,
    pub selected_host: Option<usize>,
    pub config_path: PathBuf,
    pub new_host_name: String,
    pub new_host_addr: String,
    pub new_host_port: String,
    pub new_host_user: String,
    pub new_host_key: String,
    pub show_add_dialog: bool,
}

impl SSHState {
    pub fn new() -> Self {
        let config_path = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join(".config")
            .join("cyberterm")
            .join("ssh_hosts.json");

        let mut state = Self {
            hosts: Vec::new(),
            selected_host: None,
            config_path,
            new_host_name: String::new(),
            new_host_addr: String::new(),
            new_host_port: "22".into(),
            new_host_user: "root".into(),
            new_host_key: String::new(),
            show_add_dialog: false,
        };
        state.load();
        state
    }

    pub fn load(&mut self) {
        if let Ok(content) = fs::read_to_string(&self.config_path) {
            self.hosts = serde_json::from_str(&content).unwrap_or_default();
        }
    }

    pub fn save(&self) {
        if let Some(parent) = self.config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.hosts) {
            let _ = fs::write(&self.config_path, json);
        }
    }

    pub fn add_host(&mut self) {
        if self.new_host_name.is_empty() || self.new_host_addr.is_empty() {
            return;
        }
        let port = self.new_host_port.parse().unwrap_or(22);
        let key = if self.new_host_key.is_empty() { None } else { Some(self.new_host_key.clone()) };

        self.hosts.push(SSHHost {
            name: self.new_host_name.clone(),
            host: self.new_host_addr.clone(),
            port,
            user: self.new_host_user.clone(),
            key_path: key,
            group: None,
        });
        self.save();
        self.new_host_name.clear();
        self.new_host_addr.clear();
        self.new_host_port = "22".into();
        self.new_host_user = "root".into();
        self.new_host_key.clear();
        self.show_add_dialog = false;
    }

    pub fn remove_host(&mut self, index: usize) {
        if index < self.hosts.len() {
            self.hosts.remove(index);
            self.save();
            self.selected_host = None;
        }
    }

    pub fn get_connect_command(&self, index: usize) -> Option<String> {
        self.hosts.get(index).map(|host| {
            let port_flag = if host.port != 22 { format!(" -p {}", host.port) } else { String::new() };
            let key_flag = host.key_path.as_ref()
                .map(|k| format!(" -i {}", k))
                .unwrap_or_default();
            format!("ssh{}{} {}@{}", port_flag, key_flag, host.user, host.host)
        })
    }
}
