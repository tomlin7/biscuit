# Morsel (GPUI)

A GPU-accelerated native code editor built with Rust and [gpui](https://github.com/zed-industries/zed/tree/main/crates/gpui), cloning the island UI and editor features of Morsel.

## Prerequisites

- Rust stable toolchain
- `vendor/zed` (recreated by `scripts/vendor-gpui.sh` or cloning `zed-industries/zed` at the pinned revision)

## Build & Run

```sh
cargo run --manifest-path Cargo.toml -p morsel-gpui
```

## Features

- **Island Chrome**: Floating rounded islands for Sidebar, Editor, AI Assistant, and Bottom Panel with `dark`, `light`, `gruvbox`, and `catppuccin` themes.
- **Workspace & Explorer**: Multi-root folder tree, file/folder creation, renaming, deletion, filtering, and dotfile toggle.
- **Editor & Specialized Viewers**: Multi-tab & split-pane code editor with syntax highlighting, line numbers, find/replace, go-to-line, breadcrumbs, Markdown preview, CSV/TSV table view, Hex view, and Image viewer.
- **Search, Git SCM, Terminal & AI**: Workspace-wide text/regex search & replace, Git status/stage/unstage/commit/diff, integrated multi-session terminal, Problems & Logs panels, AI assistant panel, Command Palette (`Ctrl+Shift+P` / `Ctrl+P`), and Settings.
