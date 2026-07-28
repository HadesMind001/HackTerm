use std::fs;
use std::time::{Duration, Instant};
use sysinfo::{System, Disks, ProcessesToUpdate};

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
}

#[derive(Debug, Clone)]
pub struct SystemState {
    pub cpu_total: f32,
    pub cpu_history: Vec<Vec<f32>>,
    pub ram_usage_percent: f32,
    pub ram_history: Vec<f32>,
    pub disk_history: Vec<f32>,
    pub temperature: f32,
    pub temp_history: Vec<f32>,
    pub battery_percent: Option<f32>,
    pub battery_charging: bool,
    pub battery_history: Vec<f32>,
    pub processes: Vec<ProcessInfo>,
    pub hostname: String,
    pub username: String,
    last_update: Instant,
}

const HISTORY_LEN: usize = 60;

impl SystemState {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();

        let hostname = System::host_name().unwrap_or_else(|| "unknown".into());
        let username = std::env::var("USER").unwrap_or_else(|_| "user".into());
        let cpu_count = sys.cpus().len();
        let mut state = Self {
            cpu_total: 0.0,
            cpu_history: vec![vec![0.0; HISTORY_LEN]; cpu_count],
            ram_usage_percent: 0.0,
            ram_history: vec![0.0; HISTORY_LEN],
            disk_history: vec![0.0; HISTORY_LEN],
            temperature: 0.0,
            temp_history: vec![0.0; HISTORY_LEN],
            battery_percent: None,
            battery_charging: false,
            battery_history: vec![0.0; HISTORY_LEN],
            processes: Vec::new(),
            hostname,
            username,
            last_update: Instant::now(),
        };
        state.update();
        state
    }

    pub fn update(&mut self) {
        if self.last_update.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_update = Instant::now();

        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let cpu_count = sys.cpus().len();
        if self.cpu_history.len() != cpu_count {
            self.cpu_history.resize(cpu_count, vec![0.0; HISTORY_LEN]);
        }

        let mut total = 0.0f32;
        for (i, cpu) in sys.cpus().iter().enumerate() {
            let usage = cpu.cpu_usage();
            if i < self.cpu_history.len() {
                self.cpu_history[i].push(usage);
                if self.cpu_history[i].len() > HISTORY_LEN {
                    self.cpu_history[i].remove(0);
                }
            }
            total += usage;
        }
        self.cpu_total = if cpu_count > 0 { total / cpu_count as f32 } else { 0.0 };

        let ram_total = sys.total_memory();
        let ram_used = sys.used_memory();
        self.ram_usage_percent = if ram_total > 0 {
            (ram_used as f32 / ram_total as f32) * 100.0
        } else {
            0.0
        };

        let disks = Disks::new_with_refreshed_list();
        let avg_disk = if disks.len() > 0 {
            disks.iter().map(|d| {
                let total = d.total_space();
                let available = d.available_space();
                let used = total.saturating_sub(available);
                if total > 0 { (used as f32 / total as f32) * 100.0 } else { 0.0 }
            }).sum::<f32>() / disks.len() as f32
        } else {
            0.0
        };

        self.read_temperatures();
        self.read_battery();

        self.processes = sys.processes().iter().map(|(pid, proc_info)| {
            ProcessInfo {
                pid: pid.as_u32(),
                name: proc_info.name().to_string_lossy().to_string(),
                cpu: proc_info.cpu_usage(),
            }
        }).collect();
        self.processes.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal));
        self.processes.truncate(20);

        Self::push_history(&mut self.ram_history, self.ram_usage_percent, HISTORY_LEN);
        Self::push_history(&mut self.disk_history, avg_disk, HISTORY_LEN);
        Self::push_history(&mut self.temp_history, self.temperature, HISTORY_LEN);
        Self::push_history(&mut self.battery_history, self.battery_percent.unwrap_or(0.0), HISTORY_LEN);
    }

    fn push_history(history: &mut Vec<f32>, value: f32, max_len: usize) {
        history.push(value);
        if history.len() > max_len {
            history.remove(0);
        }
    }

    fn read_temperatures(&mut self) {
        self.temperature = 0.0;

        if let Ok(entries) = fs::read_dir("/sys/class/thermal/") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if name_str.starts_with("thermal_zone") {
                    if let Ok(temp_str) = fs::read_to_string(entry.path().join("temp")) {
                        if let Ok(temp_raw) = temp_str.trim().parse::<f32>() {
                            let temp = temp_raw / 1000.0;
                            if temp > self.temperature {
                                self.temperature = temp;
                            }
                        }
                    }
                }
            }
        }
    }

    fn read_battery(&mut self) {
        if let Ok(capacity) = fs::read_to_string("/sys/class/power_supply/BAT0/capacity") {
            if let Ok(percent) = capacity.trim().parse::<f32>() {
                self.battery_percent = Some(percent);
            }
        } else {
            self.battery_percent = None;
        }

        if let Ok(status) = fs::read_to_string("/sys/class/power_supply/BAT0/status") {
            self.battery_charging = status.trim() == "Charging";
        }
    }
}
