<div align="center">

# Differ

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/assets/differ-white.svg">
    <img src="src/assets/differ-black.svg" width="88" alt="differ logo" />
  </picture>
</p>

<p align="center">
  <strong>A native pure-Rust desktop Git change explorer built with Zed GPUI — 120 FPS virtualized diffs, commit graph, contributors, AI commit generation, and GitHub workflows.</strong>
</p>

[Website](https://differ.noirlang.tr) 

## Video

[![Differ v0.0.12](docs/differ.webp)](docs/differ.mp4)

[Watch in full quality (MP4)](docs/differ.mp4)

## Features

- Pure Rust + Zed GPUI (`wgpu`): Zero WebView, zero Node.js, ~30 MB standalone binary, native Wayland & X11 support, ~453 ms cold start, and ~186 MB single-process RAM.
- 120 FPS Virtualized Diff & Commit Graph: `uniform_list` virtualization with off-thread Syntect syntax highlighting, word-level LCS diffing, and side-by-side / unified modes.
- Multi-Provider AI Commit Generation: Support for Ollama (local), Gemini Cloud API (50+ models), and LM Studio (`127.0.0.1:1234/v1`) with 1-click model presets and automatic local model discovery.
- Commit Editing & Amending: Edit past commit messages, manage co-author chips, toggle `-s` (`Signed-off-by:`), or execute `git commit --amend`.
- SMTP Email Patching & Notifications: Send patch emails directly from the app with configurable SMTP server host, port, TLS encryption, and recipient authentication.
- High-Contrast Compact Timeline: Timeline grid with 7-character pill badges (`5c81c00`), graph tracks, branch labels (`main`, `origin/main`), and unpushed indicators.
- Automatic Git Initialization & CLI Launch: Open any repository directly via `differ /path/to/repo`, detect non-Git folders to run `git init`, and handle 0-commit empty repositories gracefully.
- Noir Dark & Light Themes + UI Scale: Embedded Geist, Cal Sans, and Geist Mono fonts, 83 vector Lucide SVG icons, instant theme switching, and persistent zoom (`75%`–`125%`).
- External Code Editor Launchers: One-click launchers for VS Code, Code OSS, Zed, Cursor, and VSCodium.
- GitHub Integration: Dedicated navigation tabs for History, Issues, Pull Requests, and Actions.
- Contributor Profiles & Avatars: Avatar resolution via GitHub commit API or noreply email address formats.
- Git Identity & GPG Signing: Custom Git author profiles, email addresses, and GPG commit signing keys (`commit.gpgsign`).

## Download Links

| Platform | Package File | Direct Download |
| --- | --- | --- |
| Linux (x86_64, Wayland & X11) | `differ-linux-x64.tar.gz` | [Download](https://github.com/noirlang/differ/releases/latest/download/differ-linux-x64.tar.gz) |
| Windows (x86_64) | `differ-windows-x64.zip` | [Download](https://github.com/noirlang/differ/releases/latest/download/differ-windows-x64.zip) |

## Build from Source (Pure Rust + Zed GPUI)

```bash
cargo run --release
```

All Releases: [GitHub Releases](https://github.com/noirlang/differ/releases/latest)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://forgetag.noirlang.tr/sirket.png">
    <img src="https://forgetag.noirlang.tr/sirket.png" width="88" alt="differ logo" />
  </picture>
</p>
