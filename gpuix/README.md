# Morsel GPUIX (GPU-Accelerated Code Editor)

A GPU-native code editor built with React 19 and **GPUIX** (the React reconciler over Zed's native GPUI engine). 

Morsel GPUIX renders its entire interface directly on the GPU at 120 FPS without Electron, Chromium, or webview overhead, delivering sub-50ms cold starts and fluid motion.

![Morsel GPUIX Code Editor](.github/image.png)

---

## Mission: Feature Parity with `tauri/`

`gpuix/` is structured alongside [`tauri/`](../tauri/) to provide a hyper-responsive native GPUI alternative. Both frontends share design language, keyboard bindings, and layout structure:

| Feature Surface | Tauri (`tauri/`) | GPUIX (`gpuix/`) | Capabilities in GPUIX |
| :--- | :--- | :--- | :--- |
| **Window Chrome & TitleBar** | Tauri 2 Custom Windows | Native GPUI Borderless | Island chrome, Win32/macOS custom dragging, traffic lights, project switcher, window controls |
| **Activity Navigation** | Sidebar icon rail | TitleBar & Activity Bar modes | Explorer, Search, Outline, SCM, Debug, Extensions, and AI toggles |
| **Code Editor Buffer** | Monaco Engine (DOM) | Native GPUI Editor Buffer | Virtualized buffer manager, syntax highlighting, line numbers, cursor Ln/Col tracking |
| **Welcome Surface** | Welcome screen | `WelcomeView` | Quick start actions (New File, Open Folder, Quick Open, Command Palette) and shortcut cheat sheet |
| **Dockable Panes** | CSS Grid / split layout | Multi-pane `DockContainer` | Horizontal & vertical split groups, draggable tabs, and dynamic pane docking |
| **File Explorer** | Tree view + file watcher | `FileTreeExplorer` | Workspace file tree, directory expansion, file badges, and path opening |
| **Search in Files** | Search panel with hits | `SearchPanel` | Buffer search, match case (`Aa`), whole word (`\b`), regex (`.*`), line match previews |
| **Source Control (Git)** | SCM panel + diff viewer | `ScmPanel` | Git branch indicator, staged/unstaged changes, stage/unstage all, and commit composer (`Ctrl+Enter`) |
| **Document Outline** | LSP outline panel | `OutlinePanel` | Symbol extraction for classes, interfaces, functions, variables, and line jumps |
| **Run & Debug** | Debug panel + breakpoints | `DebugPanel` | Start/stop debugging controls, active file breakpoint list, and toggle points |
| **Extensions** | Web Worker extension host | `ExtensionsPanel` | Extensions marketplace search, installed list, and enable/disable/uninstall actions |
| **Integrated Terminal & Dock** | PTY bottom panel | `BottomPanel` | Dockable bottom panel with Terminal CLI buffer, Problems with error/warning counters, Logs, and Processes |
| **AI Assistant** | Inline & sidebar chat | `AiPanel` | Multi-turn coding assistant with quick prompt action chips (*Explain*, *Generate Tests*, *Find Bugs*) |
| **Command Palette & Quick Open** | Modal fuzzy search | `CommandPalette` | Quick Open (`Ctrl+P`) and Command Palette (`Ctrl+Shift+P`) with fuzzy filtering |
| **Status Bar** | Bottom status bar | `StatusBar` | Git branch, diagnostics error/warning counts, Ln/Col, indentation, UTF-8, line endings, and language picker |

---

## Architecture

1. **GPU Renderer (`@gpuix/react`)**:
   - Reconciles React 19 components directly into GPUI primitives.
   - Zero HTML/DOM or browser process overhead; fluid 120 FPS animations.
   - Custom borderless window dragging with Win32 `SetWindowPos` / `SetCapture` FFI and macOS titlebar handling.

2. **Dockable Layout Engine (`src/dock/`)**:
   - Multi-pane dockable layout supporting flexible horizontal and vertical splits.
   - Tab header grouping, drag-and-drop docking, and active pane focus management.

3. **Editor Core (`src/editor/`)**:
   - In-memory buffer management with syntax detection for TypeScript, JavaScript, Rust, Python, JSON, Markdown, and CSS.
   - Cursor position tracking, line metrics, and dirty state preservation.

4. **Workbench Commands (`src/commands/`)**:
   - Unified command registry powering the Command Palette, Quick Open, and global keyboard shortcuts.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+P` | Quick Open file search |
| `Ctrl+Shift+P` | Command Palette |
| `Ctrl+S` | Save active buffer |
| `Ctrl+N` | Create new untitled file |
| `Ctrl+W` | Close active editor panel/tab |
| `Ctrl+\` | Split editor horizontally to the right |
| `Ctrl+Shift+E` | Open/Focus File Tree Explorer |
| `Ctrl+Shift+F` | Open Search in Workspace |
| `Ctrl+Shift+G` | Open Source Control (Git) |
| `Ctrl+Shift+D` | Open Run & Debug |
| `Ctrl+Shift+X` | Open Extensions |
| `Ctrl+` ` | Toggle Terminal bottom panel |

*(On macOS, substitute `Cmd` for `Ctrl`.)*

---

## Quickstart

Requires [Bun](https://bun.sh/) (>= 1.4.2) and Git.

### From Repository Root
```bash
# Run GPUIX desktop editor in development mode
bun run gpuix:dev

# Run all test suites
bun run gpuix:test
```

### From `gpuix/` Directory
```bash
cd gpuix
bun install

# Launch desktop app with hot reloading
bun run dev

# Run unit and automation tests
bun run test

# Typecheck with TypeScript
bun run typecheck

# Launch browser preview via Wasm renderer
bun run web:dev
```

---

## Testing & Automation

Morsel GPUIX includes automated UI tests executed through the GPUI native test renderer:

```bash
# Run all vitest suites
bun run test

# Run Morsel editor layout tests specifically
bun run test src/layout/morsel-editor.test.tsx
```

All 34 test files and 150 automated test cases pass with zero regressions.

---

## Related Packages

- [`tauri/`](../tauri/): Primary desktop code editor powered by Tauri 2 and Monaco.
- [`www/`](../www/): Project landing page and documentation site.
- [`legacy/`](../legacy/): Biscuit v1 Python codebase and legacy site.
