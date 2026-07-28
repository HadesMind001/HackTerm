use std::process::Command;

#[derive(Debug, Clone)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
}

pub struct DockerState {
    pub containers: Vec<DockerContainer>,
    pub is_available: bool,
}

impl DockerState {
    pub fn new() -> Self {
        let mut state = Self {
            containers: Vec::new(),
            is_available: Self::check_docker(),
        };
        if state.is_available {
            state.refresh_containers();
        }
        state
    }

    fn check_docker() -> bool {
        Command::new("docker")
            .arg("info")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn refresh_containers(&mut self) {
        self.containers.clear();
        if let Ok(output) = Command::new("docker")
            .args(["ps", "-a", "--format", "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.State}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 5 {
                    self.containers.push(DockerContainer {
                        id: parts[0].to_string(),
                        name: parts[1].to_string(),
                        image: parts[2].to_string(),
                        status: parts[3].to_string(),
                        state: parts[4].to_string(),
                    });
                }
            }
        }
    }

    pub fn start_container(&mut self, id: &str) {
        let _ = Command::new("docker").args(["start", id]).output();
        self.refresh_containers();
    }

    pub fn stop_container(&mut self, id: &str) {
        let _ = Command::new("docker").args(["stop", id]).output();
        self.refresh_containers();
    }

    pub fn restart_container(&mut self, id: &str) {
        let _ = Command::new("docker").args(["restart", id]).output();
        self.refresh_containers();
    }

    pub fn remove_container(&mut self, id: &str) {
        let _ = Command::new("docker").args(["rm", "-f", id]).output();
        self.refresh_containers();
    }
}
