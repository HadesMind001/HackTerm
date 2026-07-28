# CyberTerm

A futuristic Linux terminal emulator with a hacking-movie aesthetic, built in Rust with [egui](https://github.com/emilk/egui).

![Rust](https://img.shields.io/badge/Rust-2021-orange)
![License](https://img.shields.io/badge/license-MIT-blue)

## Features

- **Terminal Emulator** — Multi-tab terminal with split panes, search, and full PTY support
- **AI Assistant** — Integrated LLM chat (Ollama / OpenAI) with tool use, code generation, and JARVIS holographic mode
- **System Monitor** — Real-time CPU, memory, disk, and process stats
- **Network Monitor** — Live traffic, connections, and bandwidth visualization
- **File Manager** — Browse, filter, and preview files with hidden-file toggle
- **Docker Manager** — List, start, stop, restart, and remove containers
- **Log Viewer** — Journalctl and dmesg integration with level-based filtering
- **SSH Manager** — Save and quickly connect to remote hosts
- **Visual Effects** — Matrix rain, particles, hex grid, scanlines, vignette, and boot sequence
- **Theming** — Cyberpunk-inspired dark theme with neon accents

## Screenshot

> *Run `cargo run` to see the full experience with animated effects.*

## Prerequisites

- Rust 1.75+ (install via [rustup](https://rustup.rs/))
- System dependencies (Linux):

```bash
# Debian/Ubuntu
sudo apt install build-essential libfontconfig1-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libgtk-3-dev \
  libpango1.0-dev libgdk-pixbuf2.0-dev libatk1.0-dev libgit2-dev \
  pkg-config cmake

# Arch
sudo pacman -S base-devel fontconfig xcb-render xcb-shape xcb-xfixes \
  xkbcommon gtk3 pango gdk-pixbuf2 atk libgit2 cmake

# Fedora
sudo dnf install gcc fontconfig-devel libxcb-render-devel \
  libxcb-shape-devel libxcb-xfixes-devel libxkbcommon-devel gtk3-devel \
  pango-devel gdk-pixbuf2-devel atk-devel libgit2-devel cmake
```

## Building

```bash
git clone https://github.com/youruser/cyberterm.git
cd cyberterm
cargo build --release
```

## Running

```bash
cargo run --release
```

## Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+T` | New terminal tab |
| `Ctrl+W` | Close current tab |
| `Ctrl+Tab` | Switch to next tab |
| `Ctrl+F` | Toggle search bar |
| `Ctrl+L` | Toggle left sidebar |
| `Ctrl+R` | Toggle right sidebar |
| `Escape` | Exit JARVIS mode |

## AI Configuration

Open the AI settings panel (gear icon) to configure:

- **Provider**: Ollama (local) or OpenAI (cloud)
- **Model**: Any model available on your provider
- **Ollama URL**: Default `http://localhost:11434`
- **API Key**: Required for OpenAI
- **Safety Level**: Autonomous, Standard, or Strict
- **Proactive Monitoring**: Enable/disable background context collection

## Project Structure

```
src/
├── main.rs              # Entry point
├── app.rs               # Main application and UI layout
└── modules/
    ├── ai/              # AI assistant (providers, tools, safety)
    ├── docker/          # Docker container management
    ├── effects/         # Visual effects (particles, matrix rain, HUD)
    ├── files/           # File manager
    ├── logs/            # Log viewer (journalctl, dmesg)
    ├── network/         # Network monitoring
    ├── ssh/             # SSH host manager
    ├── system/          # System info (CPU, memory, processes)
    ├── terminal/        # Terminal emulator core
    ├── themes/          # Theme definitions
    └── widgets/         # UI widgets (top bar, sidebars, bottom panel)
```

## License

MIT License — see [LICENSE](LICENSE) for details.
