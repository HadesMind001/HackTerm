use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct InterfaceInfo {
    pub name: String,
    pub ips: Vec<String>,
    pub is_up: bool,
    pub speed: u64,
}

#[derive(Debug, Clone)]
pub struct ConnectionInfo {
    pub local_port: u16,
    pub remote_addr: String,
    pub state: String,
}

#[derive(Debug, Clone)]
pub struct DockerContainerInfo {
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct SSHSessionInfo {
    pub host: String,
}

#[derive(Debug, Clone)]
pub struct NetworkState {
    pub interfaces: Vec<InterfaceInfo>,
    pub connections: Vec<ConnectionInfo>,
    pub listening_ports: Vec<u16>,
    pub download_speed: f64,
    pub upload_speed: f64,
    pub download_history: Vec<f64>,
    pub upload_history: Vec<f64>,
    pub ip_address: String,
    pub public_ip: String,
    pub gateway: String,
    pub dns_servers: Vec<String>,
    pub docker_containers: Vec<DockerContainerInfo>,
    pub ssh_sessions: Vec<SSHSessionInfo>,
    prev_rx: u64,
    prev_tx: u64,
    last_update: Instant,
    history_len: usize,
    public_ip_counter: u32,
}

fn run_cmd(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

fn parse_hex_ip(hex: &str) -> String {
    let parts: Vec<&str> = hex.split(':').collect();
    if parts.len() < 2 {
        return hex.to_string();
    }
    let addr_hex = parts[0];
    if addr_hex.len() == 8 {
        let bytes: Vec<u8> = (0..8)
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(&addr_hex[i..i + 2], 16).ok())
            .collect();
        if bytes.len() == 4 {
            return format!("{}.{}.{}.{}", bytes[3], bytes[2], bytes[1], bytes[0]);
        }
    } else if addr_hex.len() == 32 {
        let bytes: Vec<u8> = (0..32)
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(&addr_hex[i..i + 2], 16).ok())
            .collect();
        if bytes.len() == 16 {
            let port = parts.get(1).and_then(|p| u16::from_str_radix(p, 16).ok()).unwrap_or(0);
            return format!(
                "[{:02x}{:02x}:{:02x}{:02x}:{:02x}{:02x}:{:02x}{:02x}]:{}",
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], port
            );
        }
    }
    hex.to_string()
}

const TCP_STATES: &[&str] = &["", "ESTABLISHED", "SYN_SENT", "SYN_RECV", "FIN_WAIT1", "FIN_WAIT2",
    "TIME_WAIT", "CLOSE", "CLOSE_WAIT", "LAST_ACK", "LISTEN", "CLOSING", "UNKNOWN"];

impl NetworkState {
    pub fn new() -> Self {
        let mut state = Self {
            interfaces: Vec::new(),
            connections: Vec::new(),
            listening_ports: Vec::new(),
            download_speed: 0.0,
            upload_speed: 0.0,
            download_history: vec![0.0; 60],
            upload_history: vec![0.0; 60],
            ip_address: String::new(),
            public_ip: String::new(),
            gateway: String::new(),
            dns_servers: Vec::new(),
            docker_containers: Vec::new(),
            ssh_sessions: Vec::new(),
            prev_rx: 0,
            prev_tx: 0,
            last_update: Instant::now(),
            history_len: 60,
            public_ip_counter: 0,
        };
        state.update();
        state
    }

    pub fn update(&mut self) {
        if self.last_update.elapsed() < Duration::from_millis(1000) {
            return;
        }
        self.last_update = Instant::now();

        self.read_interfaces();
        self.read_connections();
        self.read_network_speed();
        self.read_gateway();
        self.read_dns();
        self.read_docker();
        self.read_ssh();

        self.public_ip_counter += 1;
        if self.public_ip.is_empty() || self.public_ip_counter >= 60 {
            self.public_ip = run_cmd("curl", &["-s", "--connect-timeout", "2", "https://api.ipify.org"]);
            self.public_ip_counter = 0;
        }
    }

    fn read_interfaces(&mut self) {
        self.interfaces.clear();
        if let Ok(entries) = fs::read_dir("/sys/class/net/") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name == "lo" {
                    continue;
                }
                let base = entry.path();
                let is_up = fs::read_to_string(base.join("operstate"))
                    .map(|s| s.trim() == "up").unwrap_or(false);
                let speed = fs::read_to_string(base.join("speed"))
                    .ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0u64);

                let mut ips = Vec::new();
                let output = run_cmd("ip", &["-4", "addr", "show", &name]);
                for line in output.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("inet ") {
                        if let Some(cidr) = trimmed.split_whitespace().nth(1) {
                            if let Some(ip) = cidr.split('/').next() {
                                ips.push(ip.to_string());
                            }
                        }
                    }
                }

                self.interfaces.push(InterfaceInfo { name, ips, is_up, speed });
            }
        }
    }

    fn read_connections(&mut self) {
        self.connections.clear();
        self.listening_ports.clear();

        for (_proto, path) in &[("tcp", "/proc/net/tcp"), ("tcp6", "/proc/net/tcp6")] {
            if let Ok(content) = fs::read_to_string(path) {
                for line in content.lines().skip(1) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() < 4 {
                        continue;
                    }
                    let local = parse_hex_ip(parts[1]);
                    let remote = parse_hex_ip(parts[2]);
                    let state_idx = parts[3].parse::<usize>().unwrap_or(0);
                    let state = TCP_STATES.get(state_idx).unwrap_or(&"UNKNOWN").to_string();

                    let (_, local_port) = Self::split_addr_port(&local);
                    let (remote_addr, _) = Self::split_addr_port(&remote);

                    if state == "LISTEN" {
                        self.listening_ports.push(local_port);
                    } else {
                        self.connections.push(ConnectionInfo {
                            local_port,
                            remote_addr,
                            state: state.clone(),
                        });
                    }
                }
            }
        }
    }

    fn split_addr_port(addr: &str) -> (String, u16) {
        if let Some(pos) = addr.rfind(':') {
            let a = addr[..pos].to_string();
            let p = addr[pos + 1..].parse().unwrap_or(0);
            (a, p)
        } else {
            (addr.to_string(), 0)
        }
    }

    fn read_network_speed(&mut self) {
        let mut total_rx: u64 = 0;
        let mut total_tx: u64 = 0;

        if let Ok(content) = fs::read_to_string("/proc/net/dev") {
            for line in content.lines().skip(2) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 10 {
                    continue;
                }
                let iface = parts[0].trim_end_matches(':');
                if iface == "lo" {
                    continue;
                }
                if let Ok(rx) = parts[1].parse::<u64>() {
                    total_rx += rx;
                }
                if let Ok(tx) = parts[9].parse::<u64>() {
                    total_tx += tx;
                }
            }
        }

        if self.prev_rx > 0 {
            self.download_speed = (total_rx.saturating_sub(self.prev_rx)) as f64;
            self.upload_speed = (total_tx.saturating_sub(self.prev_tx)) as f64;
        }

        self.prev_rx = total_rx;
        self.prev_tx = total_tx;

        self.download_history.push(self.download_speed);
        self.upload_history.push(self.upload_speed);
        if self.download_history.len() > self.history_len {
            self.download_history.remove(0);
        }
        if self.upload_history.len() > self.history_len {
            self.upload_history.remove(0);
        }
    }

    fn read_gateway(&mut self) {
        if let Ok(content) = fs::read_to_string("/proc/net/route") {
            for line in content.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 && parts[1] == "00000000" {
                    self.gateway = parse_hex_ip(parts[2]);
                    break;
                }
            }
        }
    }

    fn read_dns(&mut self) {
        self.dns_servers.clear();
        if let Ok(content) = fs::read_to_string("/etc/resolv.conf") {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("nameserver") {
                    if let Some(server) = trimmed.split_whitespace().nth(1) {
                        self.dns_servers.push(server.to_string());
                    }
                }
            }
        }
    }

    fn read_docker(&mut self) {
        self.docker_containers.clear();
        let output = run_cmd("docker", &[
            "ps", "-a", "--format", "{{.Names}}\t{{.Status}}"
        ]);
        for line in output.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 2 {
                self.docker_containers.push(DockerContainerInfo {
                    name: parts[0].to_string(),
                    status: parts[1].to_string(),
                });
            }
        }
    }

    fn read_ssh(&mut self) {
        self.ssh_sessions.clear();
        let output = run_cmd("ss", &["-tnp"]);
        for line in output.lines().skip(1) {
            if line.contains("ssh") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 5 {
                    let remote = parts[4].to_string();
                    let host = remote.split(':').next().unwrap_or(&remote).to_string();
                    self.ssh_sessions.push(SSHSessionInfo { host });
                }
            }
        }
    }
}
