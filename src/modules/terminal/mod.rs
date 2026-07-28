use std::collections::VecDeque;
use std::io::{Read, Write};
use std::sync::mpsc;
use std::thread;

use egui::Color32;
use portable_pty::{CommandBuilder, PtySize, native_pty_system, MasterPty};

#[derive(Debug, Clone)]
pub struct Cell {
    pub ch: char,
    pub fg: Color32,
    pub bg: Color32,
    pub bold: bool,
    pub underline: bool,
    pub reverse: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color32::from_rgb(0, 255, 65),
            bg: Color32::from_rgb(0, 10, 0),
            bold: false,
            underline: false,
            reverse: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerminalBuffer {
    pub lines: Vec<Vec<Cell>>,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub width: usize,
    pub height: usize,
    pub scrollback: VecDeque<Vec<Cell>>,
    pub dirty: bool,
    pub cursor_visible: bool,
}

impl TerminalBuffer {
    pub fn new(width: usize, height: usize, fg: Color32, bg: Color32) -> Self {
        let line = vec![Cell { fg, bg, ..Cell::default() }; width];
        Self {
            lines: vec![line; height],
            cursor_x: 0,
            cursor_y: 0,
            width,
            height,
            scrollback: VecDeque::with_capacity(5000),
            dirty: true,
            cursor_visible: true,
        }
    }

    pub fn resize(&mut self, new_width: usize, new_height: usize, fg: Color32, bg: Color32) {
        let old_lines = std::mem::take(&mut self.lines);
        let mut new_lines = Vec::with_capacity(new_height);
        for y in 0..new_height {
            let mut line = vec![Cell { fg, bg, ..Cell::default() }; new_width];
            if y < old_lines.len() {
                for (x, cell) in old_lines[y].iter().enumerate() {
                    if x < new_width {
                        line[x] = cell.clone();
                    }
                }
            }
            new_lines.push(line);
        }
        self.lines = new_lines;
        self.width = new_width;
        self.height = new_height;
        self.cursor_x = self.cursor_x.min(new_width.saturating_sub(1));
        self.cursor_y = self.cursor_y.min(new_height.saturating_sub(1));
        self.dirty = true;
    }

    pub fn scroll_up(&mut self, n: usize) {
        for _ in 0..n {
            if let Some(line) = self.lines.first() {
                self.scrollback.push_back(line.clone());
                if self.scrollback.len() > 5000 {
                    self.scrollback.pop_front();
                }
            }
            self.lines.remove(0);
            let line = vec![Cell { fg: self.lines.first().map_or(Color32::BLACK, |l| l.first().map_or(Color32::BLACK, |c| c.bg)), ..Cell::default() }; self.width];
            self.lines.push(line);
        }
        self.dirty = true;
    }

    pub fn scroll_down(&mut self, n: usize) {
        for _ in 0..n {
            self.lines.pop();
            if let Some(line) = self.scrollback.pop_back() {
                self.lines.insert(0, line);
            } else {
                self.lines.insert(0, vec![Cell { ..Cell::default() }; self.width]);
            }
        }
        self.dirty = true;
    }

    pub fn clear(&mut self, fg: Color32, bg: Color32) {
        for line in &mut self.lines {
            for cell in line.iter_mut() {
                cell.ch = ' ';
                cell.fg = fg;
                cell.bg = bg;
                cell.bold = false;
                cell.underline = false;
                cell.reverse = false;
            }
        }
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.dirty = true;
    }

    pub fn erase_to_end(&mut self, fg: Color32, bg: Color32) {
        if let Some(line) = self.lines.get_mut(self.cursor_y) {
            for x in self.cursor_x..line.len() {
                line[x] = Cell { fg, bg, ..Cell::default() };
            }
        }
        self.dirty = true;
    }

    pub fn erase_line(&mut self, fg: Color32, bg: Color32) {
        if let Some(line) = self.lines.get_mut(self.cursor_y) {
            for cell in line.iter_mut() {
                *cell = Cell { fg, bg, ..Cell::default() };
            }
        }
        self.dirty = true;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnsiState {
    Ground,
    Escape,
    Csi,
    Osc,
    OscString,
}

#[derive(Debug, Clone)]
pub struct AnsiAttributes {
    fg: Color32,
    bg: Color32,
    bold: bool,
    underline: bool,
    reverse: bool,
    dim: bool,
}

impl Default for AnsiAttributes {
    fn default() -> Self {
        Self {
            fg: Color32::from_rgb(0, 255, 65),
            bg: Color32::from_rgb(0, 10, 0),
            bold: false,
            underline: false,
            reverse: false,
            dim: false,
        }
    }
}

pub struct AnsiParser {
    state: AnsiState,
    params: Vec<u32>,
    current_param: String,
    attrs: AnsiAttributes,
    default_attrs: AnsiAttributes,
}

impl AnsiParser {
    pub fn new(fg: Color32, bg: Color32) -> Self {
        let default = AnsiAttributes { fg, bg, ..AnsiAttributes::default() };
        Self {
            state: AnsiState::Ground,
            params: Vec::new(),
            current_param: String::new(),
            attrs: default.clone(),
            default_attrs: default,
        }
    }

    fn ansi_color(index: u32, base_fg: Color32, _base_bg: Color32) -> Color32 {
        match index {
            0 => Color32::from_rgb(0, 0, 0),
            1 => Color32::from_rgb(170, 0, 0),
            2 => Color32::from_rgb(0, 180, 0),
            3 => Color32::from_rgb(180, 180, 0),
            4 => Color32::from_rgb(0, 0, 200),
            5 => Color32::from_rgb(180, 0, 180),
            6 => Color32::from_rgb(0, 180, 180),
            7 => Color32::from_rgb(200, 200, 200),
            8 => Color32::from_rgb(100, 100, 100),
            9 => Color32::from_rgb(255, 50, 50),
            10 => Color32::from_rgb(0, 255, 65),
            11 => Color32::from_rgb(255, 255, 50),
            12 => Color32::from_rgb(50, 100, 255),
            13 => Color32::from_rgb(255, 50, 255),
            14 => Color32::from_rgb(50, 255, 255),
            15 => Color32::from_rgb(255, 255, 255),
            _ => base_fg,
        }
    }

    fn ansi_color_256(index: u32) -> Color32 {
        if index < 8 {
            Self::ansi_color(index, Color32::BLACK, Color32::BLACK)
        } else if index < 16 {
            Self::ansi_color(index, Color32::BLACK, Color32::BLACK)
        } else if index < 232 {
            let i = index - 16;
            let r = i / 36;
            let g = (i % 36) / 6;
            let b = i % 6;
            let conv = |v: u32| -> u8 { ((v * 40 + (if v > 0 { 55 } else { 0 })) as f32).min(255.0) as u8 };
            Color32::from_rgb(conv(r), conv(g), conv(b))
        } else {
            let v = ((index - 232) as f32 * 10.0 + 8.0).min(255.0) as u8;
            Color32::from_rgb(v, v, v)
        }
    }

    pub fn process_sgr(&mut self) {
        if self.params.is_empty() {
            self.attrs = self.default_attrs.clone();
            return;
        }
        let mut i = 0;
        while i < self.params.len() {
            match self.params[i] {
                0 => self.attrs = self.default_attrs.clone(),
                1 => self.attrs.bold = true,
                2 => self.attrs.dim = true,
                4 => self.attrs.underline = true,
                7 => self.attrs.reverse = true,
                22 => { self.attrs.bold = false; self.attrs.dim = false; }
                24 => self.attrs.underline = false,
                27 => self.attrs.reverse = false,
                30..=37 => {
                    self.attrs.fg = Self::ansi_color(self.params[i] - 30, self.default_attrs.fg, self.default_attrs.bg);
                }
                38 => {
                    if i + 1 < self.params.len() {
                        match self.params[i + 1] {
                            5 => {
                                if i + 2 < self.params.len() {
                                    self.attrs.fg = Self::ansi_color_256(self.params[i + 2]);
                                    i += 2;
                                }
                            }
                            2 => {
                                if i + 4 < self.params.len() {
                                    self.attrs.fg = Color32::from_rgb(
                                        self.params[i + 2] as u8,
                                        self.params[i + 3] as u8,
                                        self.params[i + 4] as u8,
                                    );
                                    i += 4;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                39 => self.attrs.fg = self.default_attrs.fg,
                40..=47 => {
                    self.attrs.bg = Self::ansi_color(self.params[i] - 40, self.default_attrs.fg, self.default_attrs.bg);
                }
                48 => {
                    if i + 1 < self.params.len() {
                        match self.params[i + 1] {
                            5 => {
                                if i + 2 < self.params.len() {
                                    self.attrs.bg = Self::ansi_color_256(self.params[i + 2]);
                                    i += 2;
                                }
                            }
                            2 => {
                                if i + 4 < self.params.len() {
                                    self.attrs.bg = Color32::from_rgb(
                                        self.params[i + 2] as u8,
                                        self.params[i + 3] as u8,
                                        self.params[i + 4] as u8,
                                    );
                                    i += 4;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                49 => self.attrs.bg = self.default_attrs.bg,
                90..=97 => {
                    self.attrs.fg = Self::ansi_color(self.params[i] - 90 + 8, self.default_attrs.fg, self.default_attrs.bg);
                }
                100..=107 => {
                    self.attrs.bg = Self::ansi_color(self.params[i] - 100 + 8, self.default_attrs.fg, self.default_attrs.bg);
                }
                _ => {}
            }
            i += 1;
        }
    }

    pub fn attrs(&self) -> &AnsiAttributes {
        &self.attrs
    }

    pub fn reset_params(&mut self) {
        self.params.clear();
        self.current_param.clear();
    }

    pub fn push_param_digit(&mut self, d: char) {
        self.current_param.push(d);
    }

    pub fn finish_param(&mut self) {
        if let Ok(v) = self.current_param.parse::<u32>() {
            self.params.push(v);
        } else if self.current_param.is_empty() {
            self.params.push(0);
        }
        self.current_param.clear();
    }

    pub fn set_state(&mut self, state: AnsiState) {
        self.state = state;
    }

    pub fn state(&self) -> AnsiState {
        self.state
    }
}

pub enum TerminalUpdate {
    Output(Vec<u8>),
    Exited,
}

pub struct TerminalPane {
    pub pty_writer: Option<Box<dyn Write + Send>>,
    pub buffer: TerminalBuffer,
    pub rx: Option<mpsc::Receiver<TerminalUpdate>>,
    pub search_text: String,
    pub search_visible: bool,
}

pub struct TerminalTab {
    pub title: String,
    pub panes: Vec<TerminalPane>,
    pub active_pane: usize,
}

pub struct TerminalState {
    pub tabs: Vec<TerminalTab>,
    pub active_tab: usize,
    next_id: usize,
    fg: Color32,
    bg: Color32,
}

impl TerminalState {
    pub fn new(fg: Color32, bg: Color32) -> Self {
        let mut state = Self {
            tabs: Vec::new(),
            active_tab: 0,
            next_id: 0,
            fg,
            bg,
        };
        state.new_tab();
        state
    }

    pub fn new_tab(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let title = format!("Terminal {}", id + 1);
        let pane = self.create_pane();
        self.tabs.push(TerminalTab {
            title,
            panes: vec![pane],
            active_pane: 0,
        });
        self.active_tab = self.tabs.len() - 1;
        id
    }

    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.len() > 1 {
            self.tabs.remove(index);
            if self.active_tab >= self.tabs.len() {
                self.active_tab = self.tabs.len() - 1;
            }
        }
    }

    fn create_pane(&self) -> TerminalPane {
        let (_master, writer, rx, _pid) = self.spawn_pty(80, 24);
        TerminalPane {
            pty_writer: Some(writer),
            buffer: TerminalBuffer::new(80, 24, self.fg, self.bg),
            rx: Some(rx),
            search_text: String::new(),
            search_visible: false,
        }
    }

    fn spawn_pty(&self, cols: u16, rows: u16) -> (Box<dyn MasterPty>, Box<dyn Write + Send>, mpsc::Receiver<TerminalUpdate>, u32) {
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        }).expect("Failed to open PTY");

        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut cmd = CommandBuilder::new(&shell);
        cmd.cwd(dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/")));

        if let Ok(term) = std::env::var("TERM") {
            cmd.env("TERM", &term);
        } else {
            cmd.env("TERM", "xterm-256color");
        }
        cmd.env("CYBETERM", "1");

        let child = pair.slave.spawn_command(cmd).expect("Failed to spawn shell");
        let pid = child.process_id().unwrap_or(0);

        let mut reader = pair.master.try_clone_reader().expect("Failed to clone reader");
        let writer = pair.master.take_writer().expect("Failed to take writer");

        let (tx, rx) = mpsc::channel();

        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => { let _ = tx.send(TerminalUpdate::Exited); break; }
                    Ok(n) => {
                        let data = buf[..n].to_vec();
                        let _ = tx.send(TerminalUpdate::Output(data));
                    }
                    Err(_) => { let _ = tx.send(TerminalUpdate::Exited); break; }
                }
            }
        });

        (pair.master, writer, rx, pid)
    }

    pub fn active_tab(&self) -> Option<&TerminalTab> {
        self.tabs.get(self.active_tab)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut TerminalTab> {
        self.tabs.get_mut(self.active_tab)
    }

    pub fn process_updates(&mut self) {
        for tab in &mut self.tabs {
            for pane in &mut tab.panes {
                if let Some(rx) = &pane.rx {
                    while let Ok(update) = rx.try_recv() {
                        match update {
                            TerminalUpdate::Output(data) => {
                                Self::process_ansi_bytes(&data, &mut pane.buffer, self.fg, self.bg);
                            }
                            TerminalUpdate::Exited => {}
                        }
                    }
                }
            }
        }
    }

    fn process_ansi_bytes(data: &[u8], buffer: &mut TerminalBuffer, default_fg: Color32, default_bg: Color32) {
        let mut parser = AnsiParser::new(default_fg, default_bg);
        let mut buf = Vec::new();

        for &byte in data {
            match parser.state() {
                AnsiState::Ground => {
                    match byte {
                        0x1B => { parser.set_state(AnsiState::Escape); }
                        b'\r' => { buffer.cursor_x = 0; }
                        b'\n' => {
                            buffer.cursor_y += 1;
                            if buffer.cursor_y >= buffer.height {
                                buffer.scroll_up(1);
                                buffer.cursor_y = buffer.height - 1;
                            }
                        }
                        b'\t' => {
                            buffer.cursor_x = (buffer.cursor_x + 8) & !7;
                            if buffer.cursor_x >= buffer.width {
                                buffer.cursor_x = buffer.width - 1;
                            }
                        }
                        b'\x08' => {
                            if buffer.cursor_x > 0 { buffer.cursor_x -= 1; }
                        }
                        b'\x07' => {}
                        b'\x0B' | b'\x0C' => {
                            buffer.cursor_y += 1;
                            if buffer.cursor_y >= buffer.height {
                                buffer.scroll_up(1);
                                buffer.cursor_y = buffer.height - 1;
                            }
                        }
                        b if b >= 0x20 && b < 0x7F => {
                            let ch = b as char;
                            let attrs = parser.attrs();
                            let (fg, bg) = if attrs.reverse { (attrs.bg, attrs.fg) } else { (attrs.fg, attrs.bg) };
                            if buffer.cursor_x < buffer.width && buffer.cursor_y < buffer.height {
                                if let Some(line) = buffer.lines.get_mut(buffer.cursor_y) {
                                    if let Some(cell) = line.get_mut(buffer.cursor_x) {
                                        cell.ch = ch;
                                        cell.fg = fg;
                                        cell.bg = bg;
                                        cell.bold = attrs.bold;
                                        cell.underline = attrs.underline;
                                        cell.reverse = false;
                                    }
                                }
                            }
                            buffer.cursor_x += 1;
                            if buffer.cursor_x >= buffer.width {
                                buffer.cursor_x = 0;
                                buffer.cursor_y += 1;
                                if buffer.cursor_y >= buffer.height {
                                    buffer.scroll_up(1);
                                    buffer.cursor_y = buffer.height - 1;
                                }
                            }
                        }
                        _ => {}
                    }
                    buffer.dirty = true;
                }
                AnsiState::Escape => {
                    match byte {
                        b'[' => { parser.set_state(AnsiState::Csi); parser.reset_params(); }
                        b']' => { parser.set_state(AnsiState::Osc); parser.reset_params(); }
                        b'M' => {
                            if buffer.cursor_y > 0 { buffer.cursor_y -= 1; }
                            else { buffer.scroll_down(1); }
                            buffer.dirty = true;
                        }
                        b'D' => {
                            buffer.cursor_y += 1;
                            if buffer.cursor_y >= buffer.height {
                                buffer.scroll_up(1);
                                buffer.cursor_y = buffer.height - 1;
                            }
                            buffer.dirty = true;
                        }
                        b'7' => {}
                        b'8' => {}
                        b'c' => {
                            buffer.clear(default_fg, default_bg);
                        }
                        _ => { parser.set_state(AnsiState::Ground); }
                    }
                    if parser.state() == AnsiState::Escape {
                        parser.set_state(AnsiState::Ground);
                    }
                }
                AnsiState::Csi => {
                    match byte {
                        b'0'..=b'9' => { parser.push_param_digit(byte as char); }
                        b';' => { parser.finish_param(); }
                        b'?' | b'>' | b'!' => {}
                        b'A' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_y = buffer.cursor_y.saturating_sub(n);
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'B' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_y = (buffer.cursor_y + n).min(buffer.height.saturating_sub(1));
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'C' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_x = (buffer.cursor_x + n).min(buffer.width.saturating_sub(1));
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'D' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_x = buffer.cursor_x.saturating_sub(n);
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'E' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_x = 0;
                            buffer.cursor_y = (buffer.cursor_y + n).min(buffer.height.saturating_sub(1));
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'F' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_x = 0;
                            buffer.cursor_y = buffer.cursor_y.saturating_sub(n);
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'G' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.cursor_x = (n.saturating_sub(1)).min(buffer.width.saturating_sub(1));
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'H' | b'f' => {
                            parser.finish_param();
                            let row = parser.params.first().copied().unwrap_or(1).max(1) as usize;
                            let col = parser.params.get(1).copied().unwrap_or(1).max(1) as usize;
                            buffer.cursor_y = (row - 1).min(buffer.height.saturating_sub(1));
                            buffer.cursor_x = (col - 1).min(buffer.width.saturating_sub(1));
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'J' => {
                            parser.finish_param();
                            let mode = parser.params.first().copied().unwrap_or(0);
                            match mode {
                                0 => buffer.erase_to_end(default_fg, default_bg),
                                1 => {
                                    for y in 0..=buffer.cursor_y {
                                        if let Some(line) = buffer.lines.get_mut(y) {
                                            let end = if y == buffer.cursor_y { buffer.cursor_x } else { line.len() };
                                            for cell in line.iter_mut().take(end) {
                                                *cell = Cell { fg: default_fg, bg: default_bg, ..Cell::default() };
                                            }
                                        }
                                    }
                                    buffer.dirty = true;
                                }
                                2 | 3 => buffer.clear(default_fg, default_bg),
                                _ => {}
                            }
                            parser.set_state(AnsiState::Ground);
                        }
                        b'K' => {
                            parser.finish_param();
                            let mode = parser.params.first().copied().unwrap_or(0);
                            match mode {
                                0 => buffer.erase_to_end(default_fg, default_bg),
                                1 => {
                                    if let Some(line) = buffer.lines.get_mut(buffer.cursor_y) {
                                        for cell in line.iter_mut().take(buffer.cursor_x) {
                                            *cell = Cell { fg: default_fg, bg: default_bg, ..Cell::default() };
                                        }
                                    }
                                    buffer.dirty = true;
                                }
                                2 => buffer.erase_line(default_fg, default_bg),
                                _ => {}
                            }
                            parser.set_state(AnsiState::Ground);
                        }
                        b'L' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            let empty = vec![Cell { fg: default_fg, bg: default_bg, ..Cell::default() }; buffer.width];
                            for _ in 0..n {
                                if buffer.cursor_y < buffer.lines.len() {
                                    buffer.lines.insert(buffer.cursor_y, empty.clone());
                                }
                            }
                            while buffer.lines.len() > buffer.height {
                                buffer.lines.pop();
                            }
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'M' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            for _ in 0..n {
                                if buffer.cursor_y < buffer.lines.len() {
                                    buffer.lines.remove(buffer.cursor_y);
                                }
                            }
                            while buffer.lines.len() < buffer.height {
                                buffer.lines.push(vec![Cell { fg: default_fg, bg: default_bg, ..Cell::default() }; buffer.width]);
                            }
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'P' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            if let Some(line) = buffer.lines.get_mut(buffer.cursor_y) {
                                let start = buffer.cursor_x;
                                let end = (start + n).min(line.len());
                                if end > start && end <= line.len() {
                                    line.drain(start..end);
                                    while line.len() < buffer.width {
                                        line.push(Cell { fg: default_fg, bg: default_bg, ..Cell::default() });
                                    }
                                }
                            }
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        b'S' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.scroll_up(n as usize);
                            parser.set_state(AnsiState::Ground);
                        }
                        b'T' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            buffer.scroll_down(n as usize);
                            parser.set_state(AnsiState::Ground);
                        }
                        b'h' | b'l' => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                        b'n' => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                        b'm' => {
                            parser.finish_param();
                            parser.process_sgr();
                            parser.set_state(AnsiState::Ground);
                        }
                        b'r' => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                        b's' => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                        b'u' => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                        b'X' => {
                            parser.finish_param();
                            let n = parser.params.first().copied().unwrap_or(1) as usize;
                            if let Some(line) = buffer.lines.get_mut(buffer.cursor_y) {
                                for x in buffer.cursor_x..(buffer.cursor_x + n).min(line.len()) {
                                    line[x] = Cell { fg: default_fg, bg: default_bg, ..Cell::default() };
                                }
                            }
                            buffer.dirty = true;
                            parser.set_state(AnsiState::Ground);
                        }
                        _ => {
                            parser.finish_param();
                            parser.set_state(AnsiState::Ground);
                        }
                    }
                }
                AnsiState::Osc => {
                    match byte {
                        b'\x07' => {
                            parser.set_state(AnsiState::Ground);
                        }
                        b'\x1B' => {
                            parser.set_state(AnsiState::OscString);
                        }
                        b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => {
                            buf.push(byte);
                        }
                        b';' => {
                            buf.clear();
                        }
                        _ => {}
                    }
                }
                AnsiState::OscString => {
                    if byte == b'\\' {
                        buf.clear();
                        parser.set_state(AnsiState::Ground);
                    }
                }
            }
        }
    }

    pub fn send_input(&mut self, text: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if let Some(pane) = tab.panes.get_mut(tab.active_pane) {
                if let Some(writer) = &mut pane.pty_writer {
                    let _ = writer.write_all(text.as_bytes());
                    let _ = writer.flush();
                }
            }
        }
    }

    pub fn resize_active_pane(&mut self, cols: u16, rows: u16) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if let Some(pane) = tab.panes.get_mut(tab.active_pane) {
                pane.buffer.resize(cols as usize, rows as usize, self.fg, self.bg);
            }
        }
    }

    pub fn toggle_search(&mut self) {
        if let Some(tab) = self.active_tab_mut() {
            if let Some(pane) = tab.panes.get_mut(tab.active_pane) {
                pane.search_visible = !pane.search_visible;
                if !pane.search_visible {
                    pane.search_text.clear();
                }
            }
        }
    }

    pub fn search_in_buffer(buffer: &TerminalBuffer, query: &str) -> Vec<(usize, usize)> {
        if query.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for (y, line) in buffer.lines.iter().enumerate() {
            let text: String = line.iter().map(|c| c.ch).collect();
            let mut start = 0;
            while let Some(pos) = text[start..].find(query) {
                matches.push((y, start + pos));
                start += pos + 1;
            }
        }
        matches
    }

    pub fn active_pane_text(&self, max_lines: usize) -> String {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            if let Some(pane) = tab.panes.get(tab.active_pane) {
                let lines: Vec<String> = pane
                    .buffer
                    .lines
                    .iter()
                    .map(|line| line.iter().map(|c| c.ch).collect::<String>())
                    .collect();
                let trimmed: Vec<String> = lines
                    .iter()
                    .rev()
                    .skip_while(|l| l.trim().is_empty())
                    .take(max_lines)
                    .cloned()
                    .collect();
                trimmed.into_iter().rev().collect::<Vec<_>>().join("\n")
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    }
}
