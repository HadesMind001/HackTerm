use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortBy {
    Name,
}

pub struct FileManagerState {
    pub current_dir: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: Option<usize>,
    pub show_hidden: bool,
    pub sort_by: SortBy,
    pub sort_descending: bool,
    pub preview_content: Option<String>,
    pub search_query: String,
    pub path_input: String,
}

impl FileManagerState {
    pub fn new() -> Self {
        let current_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let mut state = Self {
            current_dir: current_dir.clone(),
            entries: Vec::new(),
            selected: None,
            show_hidden: false,
            sort_by: SortBy::Name,
            sort_descending: false,
            preview_content: None,
            search_query: String::new(),
            path_input: current_dir.to_string_lossy().to_string(),
        };
        state.refresh();
        state
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        self.selected = None;
        self.preview_content = None;

        if let Ok(read_dir) = fs::read_dir(&self.current_dir) {
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();

                if !self.show_hidden && name.starts_with('.') {
                    continue;
                }

                let is_dir = entry.file_type().map_or(false, |ft| ft.is_dir());
                self.entries.push(FileEntry {
                    name,
                    path: entry.path(),
                    is_dir,
                });
            }
        }

        self.entries.sort_by(|a, b| {
            let ord = match self.sort_by {
                SortBy::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            if self.sort_descending { ord.reverse() } else { ord }
        });
    }

    pub fn navigate_to(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.current_dir = path;
            self.path_input = self.current_dir.to_string_lossy().to_string();
            self.refresh();
        }
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.current_dir.parent() {
            self.navigate_to(parent.to_path_buf());
        }
    }

    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.refresh();
    }

    pub fn get_selected_path(&self) -> Option<PathBuf> {
        self.selected.and_then(|idx| self.entries.get(idx).map(|e| e.path.clone()))
    }

    pub fn load_preview(&mut self) {
        self.preview_content = None;
        if let Some(path) = self.get_selected_path() {
            if path.is_file() {
                let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if size < 1_000_000 { self.preview_content = fs::read_to_string(&path).ok(); }
                else { self.preview_content = Some(format!("File too large ({} bytes)", size)); }
            }
        }
    }

    pub fn filtered_entries(&self) -> Vec<(usize, &FileEntry)> {
        self.entries.iter().enumerate()
            .filter(|(_, e)| self.search_query.is_empty() || e.name.to_lowercase().contains(&self.search_query.to_lowercase()))
            .collect()
    }
}
