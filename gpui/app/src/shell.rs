//! Morsel GPUI main application shell: minimal, icon-first Island chrome,
//! working TitleBar with drag spacers, real CodeEditor integration, and dedicated Settings window.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui::{
    div, prelude::*, px, rgba, uniform_list, AnyElement, App, ClipboardItem, Context, Entity,
    FocusHandle, Focusable, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, ScrollStrategy, SharedString, Subscription,
    UniformListScrollHandle, Window, WindowBackgroundAppearance, WindowControlArea,
};

use crate::actions::*;
use crate::code_editor::CodeEditor;
use crate::editor::{
    render_csv_view, render_diff_view, render_hex_view, render_image_view,
    render_markdown_preview, render_welcome_view, EditorTab, TabKind,
};
use crate::panels::{query_ai, AiMessage, AiRole, DebugState};
use crate::terminal::PtyTerminal;
use crate::settings_window::open_settings_window;
use crate::state::{
    build_tree_rows, collect_all_workspace_files, default_extensions, file_icon_badge,
    fuzzy_match, git_branch_and_status, git_status_map, global_settings, now_hms, scan_outline,
    scan_problems_for_file, search_workspace, BackdropMode, BottomTab, ExtensionEntry,
    GlobalSettings, LogEntry, NotificationItem, PaletteMode, ProblemItem, ProblemSeverity,
    RecentHistory, ResizeTarget, ScmEntry, SearchHit, SidebarMode, TreeRow,
};
use crate::style::{
    current_theme, icon, icon_button, island, theme, ThemeKind, CONTROL_RADIUS, SHELL_GAP,
    STATUSBAR_HEIGHT, TITLEBAR_HEIGHT,
};
use crate::text_input::{Changed as InputChanged, Enter as InputEnter, TextInput};

#[derive(Clone)]
pub struct TreeContextMenu {
    pub pos: Point<Pixels>,
    pub path: PathBuf,
    pub is_dir: bool,
}

#[derive(Clone)]
struct PaletteCommand {
    title: &'static str,
    category: &'static str,
    shortcut: &'static str,
    action: fn(&mut MorselApp, &mut Window, &mut Context<MorselApp>),
}

const PALETTE_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand { title: "Open Folder...", category: "File", shortcut: "Ctrl+O", action: |this, _w, cx| this.prompt_open_folder(cx) },
    PaletteCommand { title: "New File", category: "File", shortcut: "Ctrl+N", action: |this, w, cx| this.new_untitled(w, cx) },
    PaletteCommand { title: "Save File", category: "File", shortcut: "Ctrl+S", action: |this, _w, cx| this.save_active(cx) },
    PaletteCommand { title: "Save All", category: "File", shortcut: "", action: |this, _w, cx| this.save_all(cx) },
    PaletteCommand { title: "Close Tab", category: "View", shortcut: "Ctrl+W", action: |this, _w, cx| this.close_active_tab(cx) },
    PaletteCommand { title: "Close Other Editors", category: "View", shortcut: "", action: |this, _w, cx| this.close_other_tabs(cx) },
    PaletteCommand { title: "Close All Tabs", category: "View", shortcut: "", action: |this, _w, cx| this.close_all_tabs(cx) },
    PaletteCommand { title: "Pin / Unpin Tab", category: "View", shortcut: "", action: |this, _w, cx| this.toggle_pin_active(cx) },
    PaletteCommand { title: "Reopen Closed Editor", category: "View", shortcut: "Ctrl+Shift+T", action: |this, w, cx| this.reopen_closed(w, cx) },
    PaletteCommand { title: "Split Editor", category: "View", shortcut: "Ctrl+\\", action: |this, _w, cx| { this.split_open = !this.split_open; cx.notify(); } },
    PaletteCommand { title: "Toggle Sidebar", category: "View", shortcut: "Ctrl+B", action: |this, _w, cx| { this.sidebar_open = !this.sidebar_open; cx.notify(); } },
    PaletteCommand { title: "Toggle Bottom Panel", category: "View", shortcut: "Ctrl+J", action: |this, _w, cx| { this.bottom_open = !this.bottom_open; cx.notify(); } },
    PaletteCommand { title: "Toggle AI Assistant", category: "View", shortcut: "Ctrl+Shift+I", action: |this, _w, cx| { this.ai_open = !this.ai_open; cx.notify(); } },
    PaletteCommand { title: "Open Settings", category: "Preferences", shortcut: "Ctrl+,", action: |_this, _w, cx| open_settings_window(cx) },
    PaletteCommand { title: "Keyboard Shortcuts", category: "Preferences", shortcut: "Ctrl+K Ctrl+S", action: |this, _w, cx| { this.shortcuts_open = true; cx.notify(); } },
    PaletteCommand { title: "Format Document", category: "Editor", shortcut: "", action: |this, _w, cx| this.format_active(cx) },
    PaletteCommand { title: "Toggle Line Comment", category: "Editor", shortcut: "Ctrl+/", action: |this, _w, cx| this.toggle_comment_active(cx) },
    PaletteCommand { title: "Reopen with Hex Editor", category: "View", shortcut: "", action: |this, _w, cx| this.reopen_active_as(TabKind::Hex, cx) },
    PaletteCommand { title: "Reopen with Text Editor", category: "View", shortcut: "", action: |this, _w, cx| this.reopen_active_as(TabKind::Text, cx) },
    PaletteCommand { title: "Toggle Markdown Preview", category: "View", shortcut: "", action: |this, _w, cx| this.toggle_markdown_preview(cx) },
];

pub struct MorselApp {
    focus_handle: FocusHandle,
    pub history: RecentHistory,

    // Layout & Resizing
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub sidebar_mode: SidebarMode,
    pub bottom_open: bool,
    pub bottom_height: f32,
    pub bottom_tab: BottomTab,
    pub ai_open: bool,
    pub ai_width: f32,
    pub split_open: bool,
    pub split_ratio: f32,
    pub resizing: Option<(ResizeTarget, f32, f32)>,
    pub applied_backdrop: BackdropMode,

    // Workspace & Explorer
    pub roots: Vec<PathBuf>,
    pub expanded_dirs: HashSet<PathBuf>,
    pub selected_tree_path: Option<PathBuf>,
    pub tree_rows: Vec<TreeRow>,
    pub explorer_filter_input: Entity<TextInput>,
    pub new_entry_prompt: Option<bool>,
    pub new_entry_input: Entity<TextInput>,
    pub rename_target: Option<PathBuf>,
    pub rename_input: Entity<TextInput>,
    pub tree_menu: Option<TreeContextMenu>,

    // Tabs & Editor
    pub next_id: u64,
    pub tabs: Vec<EditorTab>,
    pub active_tab: usize,
    pub secondary_tab: usize,
    pub closed_paths: Vec<PathBuf>,
    pub find_open: bool,
    pub find_input: Entity<TextInput>,
    pub replace_input: Entity<TextInput>,

    // Search
    pub search_input: Entity<TextInput>,
    pub search_replace_input: Entity<TextInput>,
    pub search_match_case: bool,
    pub search_regex: bool,
    pub search_hits: Vec<SearchHit>,

    // Git SCM
    pub git_branch: Option<String>,
    pub git_ahead: i32,
    pub git_behind: i32,
    pub scm_entries: Vec<ScmEntry>,
    pub scm_status_map: HashMap<PathBuf, String>,
    pub scm_commit_input: Entity<TextInput>,

    // Terminal, Problems, Logs
    pub terminals: Vec<Entity<PtyTerminal>>,
    pub active_terminal: usize,
    pub problems: Vec<ProblemItem>,
    pub logs: Vec<LogEntry>,

    // AI Assistant
    pub ai_messages: Vec<AiMessage>,
    pub ai_attach_active: bool,
    pub ai_busy: bool,
    pub ai_input: Entity<TextInput>,

    // Debug & Extensions
    pub debug: DebugState,
    pub extensions: Vec<ExtensionEntry>,

    // Modals & Popovers
    pub palette_mode: Option<PaletteMode>,
    pub palette_input: Entity<TextInput>,
    pub palette_index: usize,
    pub palette_scroll: UniformListScrollHandle,
    pub shortcuts_open: bool,
    pub notifications_open: bool,
    pub notifications: Vec<NotificationItem>,

    _subs: Vec<Subscription>,
}

impl Focusable for MorselApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl MorselApp {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let history = RecentHistory::load();

        let explorer_filter_input = cx.new(|cx| TextInput::new("Filter...", cx));
        let new_entry_input = cx.new(|cx| TextInput::new("Name...", cx));
        let rename_input = cx.new(|cx| TextInput::new("New name...", cx));
        let find_input = cx.new(|cx| TextInput::new("Find...", cx));
        let replace_input = cx.new(|cx| TextInput::new("Replace...", cx));
        let search_input = cx.new(|cx| TextInput::new("Search...", cx));
        let search_replace_input = cx.new(|cx| TextInput::new("Replace...", cx));
        let scm_commit_input = cx.new(|cx| TextInput::new("Message...", cx));
        let ai_input = cx.new(|cx| TextInput::new("Ask AI...", cx));
        let palette_input = cx.new(|cx| TextInput::new("Type to search...", cx));

        let mut subs = Vec::new();
        let store = cx.global::<GlobalSettings>().0.clone();
        subs.push(cx.observe(&store, |this, _, cx| {
            this.rebuild_tree_with_cx(cx);
            cx.notify();
        }));
        subs.push(cx.subscribe(&explorer_filter_input, |this, _, _: &InputChanged, cx| {
            this.rebuild_tree_with_cx(cx);
            cx.notify();
        }));
        subs.push(cx.subscribe(&new_entry_input, |this, _, _: &InputEnter, cx| {
            this.confirm_new_entry(cx);
        }));
        subs.push(cx.subscribe(&rename_input, |this, _, _: &InputEnter, cx| {
            this.confirm_rename(cx);
        }));
        subs.push(cx.subscribe(&find_input, |this, _, _: &InputChanged, cx| {
            let q = this.find_input.read(cx).text().to_string();
            if let Some(ed) = this.active_code_editor() {
                ed.update(cx, |e, cx| {
                    e.find_query = q;
                    cx.notify();
                });
            }
        }));
        subs.push(cx.subscribe(&find_input, |this, _, _: &InputEnter, cx| {
            let q = this.find_input.read(cx).text().to_string();
            if let Some(ed) = this.active_code_editor() {
                ed.update(cx, |e, cx| e.jump_next_match(&q, cx));
            }
        }));
        subs.push(cx.subscribe(&search_input, |this, _, _: &InputEnter, cx| {
            this.run_workspace_search(cx);
        }));
        subs.push(cx.subscribe(&ai_input, |this, _, _: &InputEnter, cx| {
            this.submit_ai_prompt(cx);
        }));
        subs.push(cx.subscribe(&palette_input, |this, _, _: &InputChanged, cx| {
            this.palette_index = 0;
            cx.notify();
        }));

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let term = cx.new(|cx| PtyTerminal::new(1, "powershell", cwd, cx));
        let applied_backdrop = global_settings(cx).backdrop;

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            history,
            sidebar_open: true,
            sidebar_width: 260.0,
            sidebar_mode: SidebarMode::Explorer,
            bottom_open: false,
            bottom_height: 210.0,
            bottom_tab: BottomTab::Terminal,
            ai_open: false,
            ai_width: 340.0,
            split_open: false,
            split_ratio: 0.5,
            resizing: None,
            applied_backdrop,
            roots: Vec::new(),
            expanded_dirs: HashSet::new(),
            selected_tree_path: None,
            tree_rows: Vec::new(),
            explorer_filter_input,
            new_entry_prompt: None,
            new_entry_input,
            rename_target: None,
            rename_input,
            tree_menu: None,
            next_id: 2,
            tabs: vec![EditorTab::welcome(1)],
            active_tab: 0,
            secondary_tab: 0,
            closed_paths: Vec::new(),
            find_open: false,
            find_input,
            replace_input,
            search_input,
            search_replace_input,
            search_match_case: false,
            search_regex: false,
            search_hits: Vec::new(),
            git_branch: None,
            git_ahead: 0,
            git_behind: 0,
            scm_entries: Vec::new(),
            scm_status_map: HashMap::new(),
            scm_commit_input,
            terminals: vec![term],
            active_terminal: 0,
            problems: Vec::new(),
            logs: vec![LogEntry {
                timestamp: now_hms(),
                source: "app".into(),
                message: "Morsel started.".into(),
            }],
            ai_messages: vec![AiMessage {
                role: AiRole::Assistant,
                content: "Ready.".into(),
                attachment: None,
            }],
            ai_attach_active: true,
            ai_busy: false,
            ai_input,
            debug: DebugState::default(),
            extensions: default_extensions(),
            palette_mode: None,
            palette_input,
            palette_index: 0,
            palette_scroll: UniformListScrollHandle::new(),
            shortcuts_open: false,
            notifications_open: false,
            notifications: vec![NotificationItem {
                id: 1,
                title: "Morsel".into(),
                detail: "Ready.".into(),
                unread: false,
            }],
            _subs: subs,
        };

        if let Some(first_arg) = std::env::args().nth(1) {
            let p = PathBuf::from(first_arg);
            if p.is_dir() {
                app.open_folder_at(p, cx);
            } else if p.is_file() {
                app.open_file_at(&p, None, None, None, cx);
            }
        }
        app
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn active_code_editor(&self) -> Option<Entity<CodeEditor>> {
        self.tabs
            .get(self.active_tab)
            .and_then(|t| t.code_editor.clone())
    }

    fn push_log(&mut self, source: &str, message: impl Into<String>) {
        self.logs.push(LogEntry {
            timestamp: now_hms(),
            source: source.into(),
            message: message.into(),
        });
        if self.logs.len() > 300 {
            self.logs.remove(0);
        }
    }

    fn push_notification(&mut self, title: impl Into<String>, detail: impl Into<String>) {
        let id = self.alloc_id();
        self.notifications.insert(
            0,
            NotificationItem {
                id,
                title: title.into(),
                detail: detail.into(),
                unread: true,
            },
        );
    }

    pub fn prompt_open_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update(cx, |app, cx| app.open_folder_at(dir, cx));
                }
            }
        })
        .detach();
    }

    pub fn open_folder_at(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_dir() {
            return;
        }
        self.roots = vec![path.clone()];
        self.expanded_dirs.insert(path.clone());
        self.selected_tree_path = Some(path.clone());
        self.history.push_folder(&path);
        self.rebuild_tree_with_cx(cx);
        self.refresh_scm();
        if let Some(t) = self.terminals.get(self.active_terminal).cloned() {
            let p = path.clone();
            t.update(cx, |term, _| term.cwd = p);
        }
        self.push_log("workspace", format!("Opened {}", path.display()));
        cx.notify();
    }

    pub fn add_folder_root(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_dir() || self.roots.contains(&path) {
            return;
        }
        self.roots.push(path.clone());
        self.expanded_dirs.insert(path);
        self.rebuild_tree_with_cx(cx);
        cx.notify();
    }

    pub fn remove_folder_root(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.roots.len() <= 1 {
            return;
        }
        self.roots.retain(|r| r != path);
        self.rebuild_tree_with_cx(cx);
        cx.notify();
    }

    fn reveal_in_os(&self, path: &Path) {
        #[cfg(target_os = "windows")]
        {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("open")
                .args(["-R", &path.to_string_lossy()])
                .spawn();
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Some(parent) = path.parent() {
                let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
            }
        }
    }

    fn rebuild_tree_with_cx(&mut self, cx: &App) {
        let filter = self.explorer_filter_input.read(cx).text().to_string();
        let hide = global_settings(cx).hide_dotfiles;
        self.tree_rows = build_tree_rows(&self.roots, &self.expanded_dirs, &filter, hide);
    }

    pub fn refresh_scm(&mut self) {
        if let Some(root) = self.roots.first() {
            let (branch, ahead, behind, entries) = git_branch_and_status(root);
            self.git_branch = branch;
            self.git_ahead = ahead;
            self.git_behind = behind;
            self.scm_status_map = git_status_map(root, &entries);
            self.scm_entries = entries;
        } else {
            self.git_branch = None;
            self.git_ahead = 0;
            self.git_behind = 0;
            self.scm_entries.clear();
            self.scm_status_map.clear();
        }
    }

    pub fn new_untitled(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.alloc_id();
        let mut tab = EditorTab::untitled(id, self.tabs.len() + 1);
        let ed = tab.ensure_code_editor(cx);
        let fh = ed.read(cx).focus_handle.clone();
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        window.focus(&fh, cx);
        cx.notify();
    }

    pub fn open_file_at(
        &mut self,
        path: &Path,
        line: Option<usize>,
        col: Option<usize>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(path))
        {
            self.active_tab = idx;
            let ed = self.tabs[idx].ensure_code_editor(cx);
            if let Some(l) = line {
                ed.update(cx, |e, cx| e.jump_to(l, col.unwrap_or(1), cx));
            }
            if let Some(w) = window {
                let fh = ed.read(cx).focus_handle.clone();
                w.focus(&fh, cx);
            }
            cx.notify();
            return;
        }

        let id = self.alloc_id();
        match EditorTab::from_file(id, path) {
            Ok(mut tab) => {
                if tab.kind == TabKind::Text {
                    let ed = tab.ensure_code_editor(cx);
                    if let Some(l) = line {
                        ed.update(cx, |e, cx| e.jump_to(l, col.unwrap_or(1), cx));
                    }
                    if let Some(w) = window {
                        let fh = ed.read(cx).focus_handle.clone();
                        w.focus(&fh, cx);
                    }
                }
                self.history.push_file(path);
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.recompute_problems(cx);
                self.push_log("editor", format!("Opened {}", path.display()));
            }
            Err(err) => {
                self.push_log("editor", format!("Open failed: {err}"));
                self.push_notification("Open failed", err);
            }
        }
        cx.notify();
    }

    fn recompute_problems(&mut self, cx: &App) {
        let mut all = Vec::new();
        for tab in &self.tabs {
            if let Some(p) = &tab.path {
                let lines = tab
                    .code_editor
                    .as_ref()
                    .map(|ed| &ed.read(cx).lines)
                    .unwrap_or(&tab.lines);
                all.extend(scan_problems_for_file(p, lines));
            }
        }
        self.problems = all;
    }

    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let title = tab.title.clone();
            if let Some(ed) = &tab.code_editor {
                let res = ed.update(cx, |e, _| e.save());
                match res {
                    Ok(()) => {
                        self.push_log("fs", format!("Saved {title}"));
                        self.recompute_problems(cx);
                        self.refresh_scm();
                    }
                    Err(e) => self.push_log("fs", format!("Save error: {e}")),
                }
            }
        }
        cx.notify();
    }

    pub fn save_all(&mut self, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            if let Some(ed) = &tab.code_editor {
                let dirty = ed.read(cx).dirty && ed.read(cx).path.is_some();
                if dirty {
                    let _ = ed.update(cx, |e, _| e.save());
                }
            }
        }
        self.recompute_problems(cx);
        self.refresh_scm();
        cx.notify();
    }

    pub fn close_tab_at(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        let removed = self.tabs.remove(idx);
        if let Some(p) = removed.path {
            self.closed_paths.push(p);
        }
        if self.tabs.is_empty() {
            let id = self.alloc_id();
            self.tabs.push(EditorTab::welcome(id));
            self.active_tab = 0;
            self.secondary_tab = 0;
        } else {
            self.active_tab = self.active_tab.min(self.tabs.len() - 1);
            self.secondary_tab = self.secondary_tab.min(self.tabs.len() - 1);
        }
        self.recompute_problems(cx);
        cx.notify();
    }

    pub fn close_active_tab(&mut self, cx: &mut Context<Self>) {
        self.close_tab_at(self.active_tab, cx);
    }

    pub fn close_other_tabs(&mut self, cx: &mut Context<Self>) {
        if let Some(active) = self.tabs.get(self.active_tab).cloned() {
            self.tabs.retain(|t| t.id == active.id || t.pinned);
            self.active_tab = self
                .tabs
                .iter()
                .position(|t| t.id == active.id)
                .unwrap_or(0);
            self.secondary_tab = 0;
            self.recompute_problems(cx);
            cx.notify();
        }
    }

    pub fn close_all_tabs(&mut self, cx: &mut Context<Self>) {
        self.tabs.clear();
        let id = self.alloc_id();
        self.tabs.push(EditorTab::welcome(id));
        self.active_tab = 0;
        self.secondary_tab = 0;
        self.recompute_problems(cx);
        cx.notify();
    }

    pub fn toggle_pin_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.pinned = !tab.pinned;
        }
        cx.notify();
    }

    pub fn reopen_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.closed_paths.pop() {
            self.open_file_at(&path, None, None, Some(window), cx);
        }
    }

    pub fn reopen_active_as(&mut self, kind: TabKind, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if tab.path.is_some() || !tab.lines.is_empty() {
                tab.kind = kind;
            }
        }
        cx.notify();
    }

    pub fn toggle_markdown_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if tab.kind == TabKind::MarkdownPreview {
                tab.kind = TabKind::Text;
            } else if tab.language == "markdown" {
                if let Some(ed) = &tab.code_editor {
                    tab.lines = ed.read(cx).lines.clone();
                }
                tab.kind = TabKind::MarkdownPreview;
            }
        }
        cx.notify();
    }

    pub fn format_active(&mut self, cx: &mut Context<Self>) {
        if let Some(ed) = self.active_code_editor() {
            ed.update(cx, |e, cx| e.format_document(cx));
        }
    }

    pub fn toggle_comment_active(&mut self, cx: &mut Context<Self>) {
        if let Some(ed) = self.active_code_editor() {
            ed.update(cx, |e, cx| e.toggle_comment(cx));
        }
    }

    pub fn run_active_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.tabs.get(self.active_tab).and_then(|t| t.path.clone()) else {
            return;
        };
        let lang = self
            .tabs
            .get(self.active_tab)
            .map(|t| t.language.as_str())
            .unwrap_or("plaintext");
        let cmd = match lang {
            "python" => format!("python \"{}\"", path.display()),
            "rust" => "cargo run".to_string(),
            "typescript" | "javascript" => format!("bun \"{}\"", path.display()),
            _ => format!("\"{}\"", path.display()),
        };
        self.bottom_open = true;
        self.bottom_tab = BottomTab::Terminal;
        self.execute_in_active_terminal(cmd, cx);
    }

    fn selected_base_dir(&self) -> Option<PathBuf> {
        if let Some(sel) = &self.selected_tree_path {
            if sel.is_dir() {
                return Some(sel.clone());
            }
            if let Some(parent) = sel.parent() {
                return Some(parent.to_path_buf());
            }
        }
        self.roots.first().cloned()
    }

    fn confirm_new_entry(&mut self, cx: &mut Context<Self>) {
        let Some(is_dir) = self.new_entry_prompt.take() else {
            return;
        };
        let name = self.new_entry_input.read(cx).text().trim().to_string();
        self.new_entry_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        if name.is_empty() {
            cx.notify();
            return;
        }
        if let Some(base) = self.selected_base_dir() {
            let target = base.join(&name);
            let res = if is_dir {
                fs::create_dir_all(&target)
            } else {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                fs::write(&target, "")
            };
            match res {
                Ok(()) => {
                    self.expanded_dirs.insert(base);
                    self.rebuild_tree_with_cx(cx);
                    if !is_dir {
                        self.open_file_at(&target, None, None, None, cx);
                    }
                }
                Err(e) => self.push_log("fs", format!("Create failed: {e}")),
            }
        }
        cx.notify();
    }

    fn confirm_rename(&mut self, cx: &mut Context<Self>) {
        let Some(old_path) = self.rename_target.take() else {
            return;
        };
        let new_name = self.rename_input.read(cx).text().trim().to_string();
        self.rename_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        if new_name.is_empty() {
            cx.notify();
            return;
        }
        if let Some(parent) = old_path.parent() {
            let new_path = parent.join(&new_name);
            if let Err(e) = fs::rename(&old_path, &new_path) {
                self.push_log("fs", format!("Rename failed: {e}"));
            } else {
                for tab in &mut self.tabs {
                    if tab.path.as_ref() == Some(&old_path) {
                        tab.path = Some(new_path.clone());
                        tab.title = new_name.clone();
                        if let Some(ed) = &tab.code_editor {
                            let np = new_path.clone();
                            ed.update(cx, |e, _| e.path = Some(np));
                        }
                    }
                }
                self.rebuild_tree_with_cx(cx);
            }
        }
        cx.notify();
    }

    fn delete_tree_entry(&mut self, path: &Path, cx: &mut Context<Self>) {
        let res = if path.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        match res {
            Ok(()) => {
                self.push_log("fs", format!("Deleted {}", path.display()));
                self.rebuild_tree_with_cx(cx);
            }
            Err(e) => self.push_log("fs", format!("Delete failed: {e}")),
        }
        cx.notify();
    }

    fn run_workspace_search(&mut self, cx: &mut Context<Self>) {
        let q = self.search_input.read(cx).text().to_string();
        let hide = global_settings(cx).hide_dotfiles;
        self.search_hits = search_workspace(
            &self.roots,
            &q,
            self.search_match_case,
            self.search_regex,
            hide,
        );
        cx.notify();
    }

    fn run_workspace_replace(&mut self, cx: &mut Context<Self>) {
        let find = self.search_input.read(cx).text().to_string();
        let replace = self.search_replace_input.read(cx).text().to_string();
        if find.is_empty() {
            return;
        }
        let mut files_touched = HashSet::new();
        for hit in &self.search_hits {
            files_touched.insert(hit.path.clone());
        }
        for path in files_touched {
            if let Ok(content) = fs::read_to_string(&path) {
                let _ = fs::write(&path, content.replace(&find, &replace));
            }
        }
        self.run_workspace_search(cx);
        cx.notify();
    }

    fn run_git(&mut self, args: &[&str], cx: &mut Context<Self>) {
        let Some(root) = self.roots.first().cloned() else {
            return;
        };
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(&root)
            .output();
        match out {
            Ok(o) => {
                let msg = if o.status.success() {
                    String::from_utf8_lossy(&o.stdout).trim().to_string()
                } else {
                    String::from_utf8_lossy(&o.stderr).trim().to_string()
                };
                if !msg.is_empty() {
                    self.push_log("git", msg);
                }
            }
            Err(e) => self.push_log("git", format!("git error: {e}")),
        }
        self.refresh_scm();
        cx.notify();
    }

    fn open_git_diff(&mut self, rel_path: &str, staged: bool, cx: &mut Context<Self>) {
        let Some(root) = self.roots.first() else {
            return;
        };
        let mut args = vec!["diff"];
        if staged {
            args.push("--cached");
        }
        args.push("--");
        args.push(rel_path);
        let output = std::process::Command::new("git")
            .args(&args)
            .current_dir(root)
            .output();
        let diff_lines: Vec<String> = match output {
            Ok(o) => {
                let text = String::from_utf8_lossy(&o.stdout);
                if text.trim().is_empty() {
                    vec!["(No diff)".into()]
                } else {
                    text.lines().map(|l| l.to_string()).collect()
                }
            }
            Err(e) => vec![format!("git diff error: {e}")],
        };
        let id = self.alloc_id();
        self.tabs
            .push(EditorTab::diff(id, format!("Diff: {rel_path}"), diff_lines));
        self.active_tab = self.tabs.len() - 1;
        cx.notify();
    }

    fn execute_in_active_terminal(&mut self, cmd: String, cx: &mut Context<Self>) {
        if let Some(term) = self.terminals.get(self.active_terminal) {
            term.read(cx).write_command(&cmd);
        }
        cx.notify();
    }

    fn submit_ai_prompt(&mut self, cx: &mut Context<Self>) {
        let prompt = self.ai_input.read(cx).text().to_string();
        self.ai_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        if prompt.trim().is_empty() {
            return;
        }
        self.run_ai_with_prompt(prompt, cx);
    }

    fn run_ai_with_prompt(&mut self, prompt: String, cx: &mut Context<Self>) {
        let (attachment_name, attachment_body) = if self.ai_attach_active {
            if let Some(tab) = self.tabs.get(self.active_tab) {
                if let Some(ed) = &tab.code_editor {
                    (Some(tab.title.clone()), Some(ed.read(cx).text_value()))
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        self.ai_messages.push(AiMessage {
            role: AiRole::User,
            content: prompt.clone(),
            attachment: attachment_name,
        });
        self.ai_busy = true;

        let settings = global_settings(cx);
        let history = self.ai_messages.clone();
        cx.spawn(async move |this, cx| {
            let reply = query_ai(&settings, &history, &prompt, attachment_body.as_deref());
            let _ = this.update(cx, |app, cx| {
                app.ai_messages.push(AiMessage {
                    role: AiRole::Assistant,
                    content: reply,
                    attachment: None,
                });
                app.ai_busy = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn regenerate_last_ai(&mut self, cx: &mut Context<Self>) {
        if self.ai_messages.last().map(|m| m.role) == Some(AiRole::Assistant) {
            self.ai_messages.pop();
        }
        if let Some(last_user) = self
            .ai_messages
            .iter()
            .rev()
            .find(|m| m.role == AiRole::User)
            .map(|m| m.content.clone())
        {
            self.ai_messages.pop();
            self.run_ai_with_prompt(last_user, cx);
        }
    }

    fn open_palette(&mut self, mode: PaletteMode, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_mode = Some(mode);
        self.palette_index = 0;
        self.palette_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        self.palette_input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn filtered_palette_commands(&self, cx: &App) -> Vec<&'static PaletteCommand> {
        let q = self.palette_input.read(cx).text().trim().to_string();
        if q.is_empty() {
            let mut ordered: Vec<&'static PaletteCommand> = Vec::new();
            for recent_title in &self.history.recent_commands {
                if let Some(cmd) = PALETTE_COMMANDS.iter().find(|c| c.title == recent_title) {
                    ordered.push(cmd);
                }
            }
            for cmd in PALETTE_COMMANDS {
                if !ordered.iter().any(|c| c.title == cmd.title) {
                    ordered.push(cmd);
                }
            }
            ordered
        } else {
            PALETTE_COMMANDS
                .iter()
                .filter(|c| fuzzy_match(c.title, &q) || fuzzy_match(c.category, &q))
                .collect()
        }
    }

    fn filtered_palette_files(&self, cx: &App) -> Vec<PathBuf> {
        let q = self.palette_input.read(cx).text().trim().to_string();
        let hide = global_settings(cx).hide_dotfiles;
        let files = collect_all_workspace_files(&self.roots, hide);
        files
            .into_iter()
            .filter(|p| fuzzy_match(&p.to_string_lossy(), &q))
            .take(100)
            .collect()
    }

    fn confirm_palette_at(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.palette_mode else {
            return;
        };
        match mode {
            PaletteMode::GoToLine => {
                let q = self.palette_input.read(cx).text().trim().to_string();
                if let Ok(line) = q.parse::<usize>() {
                    if let Some(ed) = self.active_code_editor() {
                        ed.update(cx, |e, cx| e.jump_to(line, 1, cx));
                        let fh = ed.read(cx).focus_handle.clone();
                        window.focus(&fh, cx);
                    }
                }
                self.palette_mode = None;
            }
            PaletteMode::GoToFile => {
                let files = self.filtered_palette_files(cx);
                if let Some(found) = files.get(idx).cloned() {
                    self.palette_mode = None;
                    self.open_file_at(&found, None, None, Some(window), cx);
                } else {
                    self.palette_mode = None;
                }
            }
            PaletteMode::Commands => {
                let cmds = self.filtered_palette_commands(cx);
                if let Some(cmd) = cmds.get(idx).copied() {
                    self.history.push_command(cmd.title);
                    self.palette_mode = None;
                    (cmd.action)(self, window, cx);
                } else {
                    self.palette_mode = None;
                }
            }
        }
        cx.notify();
    }

    fn on_mouse_move_shell(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((target, start_pos, start_val)) = self.resizing else {
            return;
        };
        let mx: f32 = event.position.x.into();
        let my: f32 = event.position.y.into();
        match target {
            ResizeTarget::Sidebar => {
                self.sidebar_width = (start_val + (mx - start_pos)).clamp(190.0, 500.0);
            }
            ResizeTarget::AiPanel => {
                self.ai_width = (start_val - (mx - start_pos)).clamp(240.0, 520.0);
            }
            ResizeTarget::BottomPanel => {
                self.bottom_height = (start_val - (my - start_pos)).clamp(120.0, 460.0);
                let rows = ((self.bottom_height - 70.0) / 17.0).max(4.0) as u16;
                if let Some(term) = self.terminals.get(self.active_terminal).cloned() {
                    term.update(cx, |t, _| t.resize_pty(rows, 100));
                }
            }
            ResizeTarget::SplitRatio => {
                let win_w: f32 = window.bounds().size.width.into();
                let usable = (win_w - self.sidebar_width).max(300.0);
                self.split_ratio = (start_val + (mx - start_pos) / usable).clamp(0.2, 0.8);
            }
        }
        cx.notify();
    }

    fn render_titlebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let root_name = self
            .roots
            .first()
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Open folder".into());
        let has_active_file = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.path.as_ref())
            .is_some();
        let is_max = window.is_maximized();

        div()
            .h(px(TITLEBAR_HEIGHT))
            .w_full()
            .pl(px(SHELL_GAP))
            .pr(px(4.0))
            .flex()
            .flex_row()
            .items_center()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        icon_button(
                            "tb-explorer",
                            "folder-open",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Explorer,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar_mode(SidebarMode::Explorer, cx);
                        })),
                    )
                    .child(
                        icon_button(
                            "tb-search",
                            "search",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Search,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar_mode(SidebarMode::Search, cx);
                        })),
                    )
                    .child(
                        icon_button(
                            "tb-outline",
                            "list",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Outline,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar_mode(SidebarMode::Outline, cx);
                        })),
                    )
                    .child(
                        icon_button(
                            "tb-scm",
                            "git-branch",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Scm,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_scm();
                            this.toggle_sidebar_mode(SidebarMode::Scm, cx);
                        })),
                    )
                    .child(
                        icon_button(
                            "tb-debug",
                            "player-play",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Debug,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar_mode(SidebarMode::Debug, cx);
                        })),
                    )
                    .child(
                        icon_button(
                            "tb-ext",
                            "blocks",
                            self.sidebar_open && self.sidebar_mode == SidebarMode::Extensions,
                            15.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_sidebar_mode(SidebarMode::Extensions, cx);
                        })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .id("tb-project-pill")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .max_w(px(240.0))
                    .px(px(12.0))
                    .py(px(5.0))
                    .rounded(px(999.0))
                    .bg(rgba(t.bg_island))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t.bg_island_elevated)))
                    .on_click(cx.listener(|this, _, _, cx| this.prompt_open_folder(cx)))
                    .child(icon("folder", 14.0, rgba(t.fg).into()))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(t.fg))
                            .overflow_hidden()
                            .child(root_name),
                    )
                    .child(icon("plus", 13.0, rgba(t.fg_muted).into())),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        icon_button("tb-run", "player-play", false, 15.0).on_click(cx.listener(
                            move |this, _, _, cx| {
                                if has_active_file {
                                    this.run_active_file(cx);
                                }
                            },
                        )),
                    )
                    .child(
                        icon_button("tb-term", "terminal", self.bottom_open, 15.0).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.bottom_open = !this.bottom_open;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        icon_button("tb-ai", "sparkle", self.ai_open, 15.0).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.ai_open = !this.ai_open;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        icon_button("tb-settings", "settings", false, 15.0)
                            .on_click(|_, _, cx| open_settings_window(cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .ml(px(6.0))
                            .child(
                                div()
                                    .id("win-min")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                    .on_click(|_, window, _| window.minimize_window())
                                    .child(icon("window-minimize", 13.0, rgba(t.fg).into())),
                            )
                            .child(
                                div()
                                    .id("win-max")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                    .on_click(|_, window, _| window.zoom_window())
                                    .child(icon(
                                        if is_max {
                                            "window-restore"
                                        } else {
                                            "window-maximize"
                                        },
                                        12.0,
                                        rgba(t.fg).into(),
                                    )),
                            )
                            .child(
                                div()
                                    .id("win-close")
                                    .w(px(36.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(0xe81123ff)))
                                    .on_click(|_, _, cx| cx.quit())
                                    .child(icon("window-close", 13.0, rgba(t.fg).into())),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn toggle_sidebar_mode(&mut self, mode: SidebarMode, cx: &mut Context<Self>) {
        if self.sidebar_open && self.sidebar_mode == mode {
            self.sidebar_open = false;
        } else {
            self.sidebar_open = true;
            self.sidebar_mode = mode;
        }
        cx.notify();
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let translucent = global_settings(cx).backdrop != BackdropMode::Off;
        let body: AnyElement = match self.sidebar_mode {
            SidebarMode::Explorer => self.render_explorer(cx),
            SidebarMode::Search => self.render_search_panel(cx),
            SidebarMode::Scm => self.render_scm_panel(cx),
            SidebarMode::Debug => self.render_debug_panel(cx),
            SidebarMode::Extensions => self.render_extensions_panel(cx),
            SidebarMode::Outline => self.render_outline_panel(cx),
        };

        let sb = island()
            .w(px(self.sidebar_width))
            .h_full()
            .flex_shrink_0()
            .child(body);
        if translucent {
            let glass_bg = (t.bg_island & 0xffffff00) | 0xb0;
            sb.bg(rgba(glass_bg)).into_any_element()
        } else {
            sb.into_any_element()
        }
    }

    fn render_explorer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        self.rebuild_tree_with_cx(cx);
        let row_count = self.tree_rows.len();

        let empty_msg = if self.roots.is_empty() {
            Some(
                div()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("exp-open-btn")
                            .px(px(14.0))
                            .py(px(7.0))
                            .rounded(px(999.0))
                            .bg(rgba(t.bg_island_elevated))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .text_color(rgba(t.fg))
                            .text_size(px(12.5))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(|this, _, _, cx| this.prompt_open_folder(cx)))
                            .child(icon("folder-open", 14.0, rgba(t.accent).into()))
                            .child("Open Folder"),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .px(px(8.0))
                    .pt(px(8.0))
                    .pb(px(6.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_input))
                            .child(icon("search", 13.0, rgba(t.fg_dim).into()))
                            .child(div().flex_1().child(self.explorer_filter_input.clone())),
                    )
                    .child(
                        icon_button("exp-new-file", "plus", false, 14.0).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.new_entry_prompt = Some(false);
                                this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        icon_button("exp-new-dir", "folder", false, 14.0).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.new_entry_prompt = Some(true);
                                this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        icon_button("exp-refresh", "refresh", false, 14.0).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.rebuild_tree_with_cx(cx);
                                this.refresh_scm();
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        icon_button("exp-collapse", "minus", false, 14.0).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.expanded_dirs.clear();
                                if let Some(r) = this.roots.first().cloned() {
                                    this.expanded_dirs.insert(r);
                                }
                                this.rebuild_tree_with_cx(cx);
                                cx.notify();
                            },
                        )),
                    ),
            )
            .children(self.new_entry_prompt.map(|is_dir| {
                div()
                    .mx(px(8.0))
                    .mb(px(4.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgba(t.bg_input))
                    .border_1()
                    .border_color(rgba(t.accent))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(icon(
                        if is_dir { "folder" } else { "code" },
                        13.0,
                        rgba(t.accent).into(),
                    ))
                    .child(div().flex_1().child(self.new_entry_input.clone()))
                    .into_any_element()
            }))
            .children(self.rename_target.as_ref().map(|_| {
                div()
                    .mx(px(8.0))
                    .mb(px(4.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgba(t.bg_input))
                    .border_1()
                    .border_color(rgba(t.accent))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(icon("pencil", 13.0, rgba(t.accent).into()))
                    .child(div().flex_1().child(self.rename_input.clone()))
                    .into_any_element()
            }))
            .children(empty_msg)
            .child(
                div().flex_1().min_h_0().px(px(4.0)).child(
                    uniform_list(
                        "explorer-tree",
                        row_count,
                        cx.processor(|this, range: Range<usize>, _window, cx| {
                            let t = theme();
                            let start = range.start;
                            range
                                .filter_map(|idx| this.tree_rows.get(idx).cloned())
                                .enumerate()
                                .map(|(offset, row)| {
                                    let idx = start + offset;
                                    let path = row.path.clone();
                                    let path_right = row.path.clone();
                                    let path_del = row.path.clone();
                                    let path_ren = row.path.clone();
                                    let is_dir = row.is_dir;
                                    let expanded = row.expanded;
                                    let active = this
                                        .tabs
                                        .get(this.active_tab)
                                        .and_then(|tb| tb.path.as_ref())
                                        == Some(&path);
                                    let selected = this.selected_tree_path.as_ref() == Some(&path);
                                    let (badge, badge_color) = file_icon_badge(&path);
                                    let git_badge = this.scm_status_map.get(&path).cloned();
                                    let name_for_ren = row.name.clone();

                                    let indent_guides: Vec<AnyElement> = (0..row.depth)
                                        .map(|_| {
                                            div()
                                                .w(px(14.0))
                                                .h_full()
                                                .flex()
                                                .justify_center()
                                                .child(
                                                    div()
                                                        .w(px(1.0))
                                                        .h_full()
                                                        .bg(rgba(t.border_subtle)),
                                                )
                                                .into_any_element()
                                        })
                                        .collect();

                                    let leading: AnyElement = if is_dir {
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(icon(
                                                if expanded {
                                                    "chevron-down"
                                                } else {
                                                    "chevron-right"
                                                },
                                                12.0,
                                                rgba(t.fg_dim).into(),
                                            ))
                                            .child(icon(
                                                if expanded { "folder-open" } else { "folder" },
                                                14.0,
                                                rgba(t.accent).into(),
                                            ))
                                            .into_any_element()
                                    } else {
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(div().w(px(12.0)))
                                            .child(
                                                div()
                                                    .w(px(18.0))
                                                    .h(px(15.0))
                                                    .rounded(px(3.0))
                                                    .bg(rgba((badge_color & 0xffffff00) | 0x26))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(9.0))
                                                    .text_color(rgba(badge_color))
                                                    .child(badge),
                                            )
                                            .into_any_element()
                                    };

                                    div()
                                        .id(idx)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .h(px(25.0))
                                        .pl(px(6.0))
                                        .pr(px(6.0))
                                        .rounded(px(6.0))
                                        .bg(if active || selected {
                                            rgba(t.bg_active)
                                        } else {
                                            rgba(0x00000000)
                                        })
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(t.bg_hover)))
                                        .on_mouse_down(
                                            MouseButton::Right,
                                            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                                                this.selected_tree_path = Some(path_right.clone());
                                                this.tree_menu = Some(TreeContextMenu {
                                                    pos: e.position,
                                                    path: path_right.clone(),
                                                    is_dir,
                                                });
                                                cx.notify();
                                            }),
                                        )
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.tree_menu = None;
                                            this.selected_tree_path = Some(path.clone());
                                            if is_dir {
                                                if this.expanded_dirs.contains(&path) {
                                                    this.expanded_dirs.remove(&path);
                                                } else {
                                                    this.expanded_dirs.insert(path.clone());
                                                }
                                                this.rebuild_tree_with_cx(cx);
                                                cx.notify();
                                            } else {
                                                this.open_file_at(&path, None, None, Some(window), cx);
                                            }
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .h_full()
                                                .min_w_0()
                                                .flex_1()
                                                .children(indent_guides)
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .min_w_0()
                                                        .flex_1()
                                                        .child(leading)
                                                        .child(
                                                            div()
                                                                .text_size(px(12.5))
                                                                .text_color(if active {
                                                                    rgba(t.fg)
                                                                } else if git_badge.is_some() {
                                                                    rgba(t.warn_fg)
                                                                } else {
                                                                    rgba(t.fg_muted)
                                                                })
                                                                .overflow_hidden()
                                                                .child(row.name),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(2.0))
                                                .children(git_badge.map(|st| {
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(rgba(t.warn_fg))
                                                        .px(px(3.0))
                                                        .child(st)
                                                }))
                                                .children(if selected && row.depth > 0 {
                                                    Some(
                                                        div()
                                                            .flex()
                                                            .flex_row()
                                                            .gap(px(2.0))
                                                            .child(
                                                                div()
                                                                    .id(SharedString::from(format!(
                                                                        "ren-{idx}"
                                                                    )))
                                                                    .p(px(2.0))
                                                                    .rounded(px(4.0))
                                                                    .hover(|s| {
                                                                        s.bg(rgba(t.bg_island_elevated))
                                                                    })
                                                                    .on_click(cx.listener(
                                                                        move |this, _, window, cx| {
                                                                            this.rename_target =
                                                                                Some(path_ren.clone());
                                                                            this.rename_input.update(
                                                                                cx,
                                                                                |ti, cx| {
                                                                                    ti.set_text(
                                                                                        name_for_ren.clone(),
                                                                                        true,
                                                                                        cx,
                                                                                    );
                                                                                },
                                                                            );
                                                                            this.rename_input
                                                                                .read(cx)
                                                                                .focus_handle(cx)
                                                                                .focus(window, cx);
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(icon(
                                                                        "pencil",
                                                                        11.0,
                                                                        rgba(t.fg_dim).into(),
                                                                    )),
                                                            )
                                                            .child(
                                                                div()
                                                                    .id(SharedString::from(format!(
                                                                        "del-{idx}"
                                                                    )))
                                                                    .p(px(2.0))
                                                                    .rounded(px(4.0))
                                                                    .hover(|s| s.bg(rgba(t.danger_bg)))
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.delete_tree_entry(
                                                                                &path_del, cx,
                                                                            );
                                                                        },
                                                                    ))
                                                                    .child(icon(
                                                                        "trash",
                                                                        11.0,
                                                                        rgba(t.danger_fg).into(),
                                                                    )),
                                                            )
                                                            .into_any_element(),
                                                    )
                                                } else {
                                                    None
                                                }),
                                        )
                                })
                                .collect()
                        }),
                    )
                    .h_full(),
                ),
            )
            .into_any_element()
    }

    fn render_search_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let hit_count = self.search_hits.len();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex_1()
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(CONTROL_RADIUS))
                                    .bg(rgba(t.bg_input))
                                    .child(self.search_input.clone()),
                            )
                            .child(
                                icon_button("srch-case", "list-filter", self.search_match_case, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_match_case = !this.search_match_case;
                                        this.run_workspace_search(cx);
                                    })),
                            )
                            .child(
                                icon_button("srch-regex", "zap", self.search_regex, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_regex = !this.search_regex;
                                        this.run_workspace_search(cx);
                                    })),
                            )
                            .child(
                                icon_button("srch-go", "search", false, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| this.run_workspace_search(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex_1()
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(CONTROL_RADIUS))
                                    .bg(rgba(t.bg_input))
                                    .child(self.search_replace_input.clone()),
                            )
                            .child(
                                icon_button("srch-rep", "check", false, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| this.run_workspace_replace(cx))),
                            ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().px(px(4.0)).child(
                    uniform_list(
                        "search-hits",
                        hit_count,
                        cx.processor(|this, range: Range<usize>, _window, cx| {
                            let t = theme();
                            let start = range.start;
                            range
                                .filter_map(|idx| this.search_hits.get(idx).cloned())
                                .enumerate()
                                .map(|(offset, hit)| {
                                    let idx = start + offset;
                                    let path = hit.path.clone();
                                    let line = hit.line;
                                    let col = hit.column;
                                    div()
                                        .id(idx)
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .h(px(40.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(t.bg_hover)))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_file_at(
                                                &path,
                                                Some(line),
                                                Some(col),
                                                Some(window),
                                                cx,
                                            );
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(rgba(t.accent))
                                                .child(format!("{}:{}", hit.rel_path, hit.line)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(rgba(t.fg_muted))
                                                .overflow_hidden()
                                                .child(hit.preview),
                                        )
                                })
                                .collect()
                        }),
                    )
                    .h_full(),
                ),
            )
            .into_any_element()
    }

    fn render_scm_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let count = self.scm_entries.len();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_input))
                            .child(self.scm_commit_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(2.0))
                                    .child(
                                        icon_button("scm-commit", "check", true, 14.0).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                let msg = this
                                                    .scm_commit_input
                                                    .read(cx)
                                                    .text()
                                                    .trim()
                                                    .to_string();
                                                if !msg.is_empty() {
                                                    this.run_git(&["commit", "-m", &msg], cx);
                                                    this.scm_commit_input.update(cx, |ti, cx| {
                                                        ti.set_text("", false, cx);
                                                    });
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        icon_button("scm-stage-all", "plus", false, 14.0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_git(&["add", "-A"], cx);
                                            })),
                                    )
                                    .child(
                                        icon_button("scm-unstage-all", "minus", false, 14.0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_git(&["reset", "HEAD"], cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(2.0))
                                    .child(
                                        icon_button("scm-pull", "arrow-left", false, 14.0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_git(&["pull", "--ff-only"], cx);
                                            })),
                                    )
                                    .child(
                                        icon_button("scm-push", "arrow-up", false, 14.0).on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.run_git(&["push"], cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        icon_button("scm-refresh", "refresh", false, 14.0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.refresh_scm();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
            )
            .child(
                div().flex_1().min_h_0().px(px(4.0)).child(
                    uniform_list(
                        "scm-list",
                        count,
                        cx.processor(|this, range: Range<usize>, _window, cx| {
                            let t = theme();
                            let start = range.start;
                            range
                                .filter_map(|idx| this.scm_entries.get(idx).cloned())
                                .enumerate()
                                .map(|(offset, e)| {
                                    let idx = start + offset;
                                    let rel = e.path.clone();
                                    let rel_discard = e.path.clone();
                                    let rel_diff = e.path.clone();
                                    let staged = e.staged;
                                    div()
                                        .id(idx)
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .h(px(26.0))
                                        .px(px(8.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(t.bg_hover)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_git_diff(&rel_diff, staged, cx);
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(6.0))
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(if staged {
                                                            rgba(t.success_fg)
                                                        } else {
                                                            rgba(t.warn_fg)
                                                        })
                                                        .child(e.status),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .text_color(rgba(t.fg))
                                                        .overflow_hidden()
                                                        .child(e.path),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .gap(px(2.0))
                                                .children(if !staged {
                                                    Some(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "scm-disc-{idx}"
                                                            )))
                                                            .p(px(3.0))
                                                            .rounded(px(4.0))
                                                            .hover(|s| s.bg(rgba(t.danger_bg)))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.run_git(
                                                                        &[
                                                                            "checkout",
                                                                            "--",
                                                                            &rel_discard,
                                                                        ],
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(icon(
                                                                "rotate-ccw",
                                                                11.0,
                                                                rgba(t.fg_muted).into(),
                                                            )),
                                                    )
                                                } else {
                                                    None
                                                })
                                                .child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "scm-act-{idx}"
                                                        )))
                                                        .p(px(3.0))
                                                        .rounded(px(4.0))
                                                        .hover(|s| {
                                                            s.bg(rgba(t.bg_island_elevated))
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                if staged {
                                                                    this.run_git(
                                                                        &[
                                                                            "reset", "HEAD",
                                                                            "--", &rel,
                                                                        ],
                                                                        cx,
                                                                    );
                                                                } else {
                                                                    this.run_git(
                                                                        &["add", "--", &rel],
                                                                        cx,
                                                                    );
                                                                }
                                                            },
                                                        ))
                                                        .child(icon(
                                                            if staged { "minus" } else { "plus" },
                                                            11.0,
                                                            rgba(t.fg_muted).into(),
                                                        )),
                                                ),
                                        )
                                })
                                .collect()
                        }),
                    )
                    .h_full(),
                ),
            )
            .into_any_element()
    }

    fn render_debug_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p(px(10.0))
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg))
                            .child(self.debug.config.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("dbg-start", "player-play", self.debug.active, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.debug.active = !this.debug.active;
                                        this.debug.paused = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_button("dbg-pause", "player-pause", self.debug.paused, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.debug.active {
                                            this.debug.paused = !this.debug.paused;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(self.debug.call_stack.iter().map(|s| {
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_muted))
                            .child(s.clone())
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(self.debug.locals.iter().map(|(k, v)| {
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .child(div().text_color(rgba(t.accent)).child(format!("{k}:")))
                            .child(div().text_color(rgba(t.fg)).child(v.clone()))
                    })),
            )
            .into_any_element()
    }

    fn render_extensions_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let items: Vec<AnyElement> = self
            .extensions
            .iter()
            .enumerate()
            .map(|(idx, ext)| {
                div()
                    .id(SharedString::from(format!("ext-{idx}")))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .p(px(10.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgba(t.bg_island_elevated))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgba(t.fg))
                                    .child(ext.name.clone()),
                            )
                            .child(
                                icon_button(
                                    SharedString::from(format!("ext-tog-{idx}")),
                                    "check",
                                    ext.enabled,
                                    13.0,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(e) = this.extensions.get_mut(idx) {
                                        e.enabled = !e.enabled;
                                    }
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(t.fg_muted))
                            .child(ext.description.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .id("ext-scroll")
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(8.0))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(items)
            .into_any_element()
    }

    fn render_outline_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let symbols = if let Some(tab) = self.tabs.get(self.active_tab) {
            if let Some(ed) = &tab.code_editor {
                let e = ed.read(cx);
                scan_outline(&e.lines, &e.language)
            } else {
                scan_outline(&tab.lines, &tab.language)
            }
        } else {
            Vec::new()
        };

        let count = symbols.len();
        div()
            .flex_1()
            .min_h_0()
            .p(px(4.0))
            .child(
                uniform_list(
                    "outline-list",
                    count,
                    cx.processor(move |_this, range: Range<usize>, _window, cx| {
                        let t = theme();
                        range
                            .filter_map(|i| symbols.get(i).cloned().map(|s| (i, s)))
                            .map(|(i, sym)| {
                                let line = sym.line;
                                div()
                                    .id(i)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .h(px(26.0))
                                    .px(px(8.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgba(t.bg_hover)))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if let Some(ed) = this.active_code_editor() {
                                            ed.update(cx, |e, cx| e.jump_to(line, 1, cx));
                                            let fh = ed.read(cx).focus_handle.clone();
                                            window.focus(&fh, cx);
                                        }
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(rgba(t.accent))
                                                    .child(sym.kind),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5))
                                                    .text_color(rgba(t.fg))
                                                    .child(sym.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(rgba(t.fg_dim))
                                            .child(format!("{line}")),
                                    )
                            })
                            .collect()
                    }),
                )
                .h_full(),
            )
            .into_any_element()
    }

    fn render_editor_island(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let tab_items: Vec<AnyElement> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(idx, tab)| {
                let active = idx == self.active_tab;
                let dirty = tab
                    .code_editor
                    .as_ref()
                    .map(|ed| ed.read(cx).dirty)
                    .unwrap_or(tab.dirty);
                let (badge, badge_color) = tab
                    .path
                    .as_deref()
                    .map(file_icon_badge)
                    .unwrap_or(("TX", t.fg_muted));
                div()
                    .id(SharedString::from(format!("tab-{}", tab.id)))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(9.0))
                    .py(px(5.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(if active {
                        rgba(t.bg_active)
                    } else {
                        rgba(0x00000000)
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t.bg_hover)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.active_tab = idx;
                        if let Some(ed) = this.tabs.get(idx).and_then(|t| t.code_editor.clone()) {
                            let fh = ed.read(cx).focus_handle.clone();
                            window.focus(&fh, cx);
                        }
                        cx.notify();
                    }))
                    .children(if tab.kind != TabKind::Welcome {
                        Some(
                            div()
                                .text_size(px(9.5))
                                .text_color(rgba(badge_color))
                                .child(badge),
                        )
                    } else {
                        None
                    })
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if active { rgba(t.fg) } else { rgba(t.fg_muted) })
                            .child(tab.title.clone()),
                    )
                    .children(if dirty {
                        Some(div().size(px(6.0)).rounded(px(999.0)).bg(rgba(t.accent)))
                    } else {
                        None
                    })
                    .children(if tab.pinned {
                        Some(icon("pin", 11.0, rgba(t.accent).into()))
                    } else {
                        None
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("tab-close-{}", tab.id)))
                            .p(px(2.0))
                            .rounded(px(4.0))
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_tab_at(idx, cx);
                            }))
                            .child(icon("x", 11.0, rgba(t.fg_dim).into())),
                    )
                    .into_any_element()
            })
            .collect();

        let active_tab = self.tabs.get(self.active_tab);
        let breadcrumb = active_tab
            .and_then(|tab| tab.path.as_ref())
            .map(|p| {
                let rel = self
                    .roots
                    .first()
                    .and_then(|r| p.strip_prefix(r).ok())
                    .map(|rp| rp.to_string_lossy().to_string())
                    .unwrap_or_else(|| p.to_string_lossy().to_string());
                rel.replace(['/', '\\'], " › ")
            })
            .unwrap_or_default();
        let active_symbol = active_tab
            .and_then(|t| t.code_editor.as_ref())
            .and_then(|ed| ed.read(cx).active_enclosing_symbol());
        let is_md = active_tab.map(|t| t.language == "markdown").unwrap_or(false);
        let is_pinned = active_tab.map(|t| t.pinned).unwrap_or(false);

        let find_q = if self.find_open {
            self.find_input.read(cx).text().to_string()
        } else {
            String::new()
        };
        let match_count = self
            .active_code_editor()
            .map(|ed| ed.read(cx).find_matches(&find_q).len())
            .unwrap_or(0);

        let primary_body = self.render_tab_body(self.active_tab, cx);
        let split_body = if self.split_open && self.tabs.len() > 1 {
            let sec_idx = if self.secondary_tab == self.active_tab {
                (self.active_tab + 1) % self.tabs.len()
            } else {
                self.secondary_tab
            };
            Some(self.render_tab_body(sec_idx, cx))
        } else {
            None
        };

        island()
            .flex_1()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .overflow_hidden()
                            .children(tab_items)
                            .child(
                                icon_button("tabs-new", "plus", false, 14.0).on_click(
                                    cx.listener(|this, _, window, cx| this.new_untitled(window, cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                icon_button("tab-pin", "pin", is_pinned, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_pin_active(cx))),
                            )
                            .children(if is_md {
                                Some(
                                    icon_button("tab-md-prev", "book", false, 14.0).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.toggle_markdown_preview(cx);
                                        }),
                                    ),
                                )
                            } else {
                                None
                            })
                            .child(
                                icon_button("tab-find", "search", self.find_open, 14.0).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.find_open = !this.find_open;
                                        if this.find_open {
                                            this.find_input.read(cx).focus_handle(cx).focus(window, cx);
                                        }
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("tab-split", "layout-columns", self.split_open, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.split_open = !this.split_open;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(if !breadcrumb.is_empty() {
                Some(
                    div()
                        .px(px(12.0))
                        .pb(px(5.0))
                        .border_b_1()
                        .border_color(rgba(t.border_subtle))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(11.5))
                        .text_color(rgba(t.fg_muted))
                        .child(breadcrumb)
                        .children(active_symbol.map(|(name, kind, _)| {
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .child(div().text_color(rgba(t.fg_dim)).child("›"))
                                .child(div().text_color(rgba(t.accent)).child(kind))
                                .child(div().text_color(rgba(t.fg)).child(name))
                        }))
                        .into_any_element(),
                )
            } else {
                None
            })
            .children(if self.find_open {
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(10.0))
                        .py(px(6.0))
                        .bg(rgba(t.bg_island_elevated))
                        .border_b_1()
                        .border_color(rgba(t.border_subtle))
                        .child(
                            div()
                                .w(px(170.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgba(t.bg_input))
                                .child(self.find_input.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgba(t.fg_dim))
                                .child(format!("{match_count}")),
                        )
                        .child(
                            icon_button("find-prev", "chevron-left", false, 13.0).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let q = this.find_input.read(cx).text().to_string();
                                    if let Some(ed) = this.active_code_editor() {
                                        ed.update(cx, |e, cx| e.jump_prev_match(&q, cx));
                                    }
                                }),
                            ),
                        )
                        .child(
                            icon_button("find-next", "chevron-right", false, 13.0).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let q = this.find_input.read(cx).text().to_string();
                                    if let Some(ed) = this.active_code_editor() {
                                        ed.update(cx, |e, cx| e.jump_next_match(&q, cx));
                                    }
                                }),
                            ),
                        )
                        .child(
                            div()
                                .w(px(150.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgba(t.bg_input))
                                .child(self.replace_input.clone()),
                        )
                        .child(
                            icon_button("find-rep-all", "check", false, 13.0).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let f = this.find_input.read(cx).text().to_string();
                                    let r = this.replace_input.read(cx).text().to_string();
                                    if let Some(ed) = this.active_code_editor() {
                                        ed.update(cx, |e, cx| {
                                            e.replace_all(&f, &r, cx);
                                        });
                                    }
                                }),
                            ),
                        )
                        .child(
                            icon_button("find-close", "x", false, 13.0).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.find_open = false;
                                    cx.notify();
                                },
                            )),
                        )
                        .into_any_element(),
                )
            } else {
                None
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(primary_body)
                    .children(split_body.map(|sb| {
                        div()
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(
                                div()
                                    .id("split-resize")
                                    .w(px(4.0))
                                    .h_full()
                                    .bg(rgba(t.border_subtle))
                                    .cursor_ew_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                                            let x: f32 = e.position.x.into();
                                            this.resizing = Some((
                                                ResizeTarget::SplitRatio,
                                                x,
                                                this.split_ratio,
                                            ));
                                        }),
                                    ),
                            )
                            .child(sb)
                            .into_any_element()
                    })),
            )
            .into_any_element()
    }

    fn render_tab_body(&mut self, idx: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(kind) = self.tabs.get(idx).map(|t| t.kind) else {
            return div().flex_1().into_any_element();
        };
        match kind {
            TabKind::Welcome => render_welcome_view(
                &self.history,
                cx,
                |this, cx| this.prompt_open_folder(cx),
                |this, cx| {
                    let id = this.alloc_id();
                    let mut tab = EditorTab::untitled(id, this.tabs.len() + 1);
                    tab.ensure_code_editor(cx);
                    this.tabs.push(tab);
                    this.active_tab = this.tabs.len() - 1;
                    cx.notify();
                },
                |this, cx| {
                    this.palette_mode = Some(PaletteMode::Commands);
                    cx.notify();
                },
                |this, path, cx| this.open_folder_at(path, cx),
                |this, path, cx| this.open_file_at(&path, None, None, None, cx),
            ),
            TabKind::Text => {
                let ed = self.tabs[idx].ensure_code_editor(cx);
                div().flex().flex_1().min_w_0().min_h_0().child(ed).into_any_element()
            }
            TabKind::MarkdownPreview => render_markdown_preview(&self.tabs[idx]),
            TabKind::Hex => render_hex_view(&self.tabs[idx]),
            TabKind::Csv => render_csv_view(&self.tabs[idx]),
            TabKind::Diff => render_diff_view(&self.tabs[idx]),
            TabKind::Image => render_image_view(&self.tabs[idx]),
        }
    }

    fn render_bottom_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let body: AnyElement = match self.bottom_tab {
            BottomTab::Terminal => {
                let term_tabs: Vec<AnyElement> = self
                    .terminals
                    .iter()
                    .enumerate()
                    .map(|(idx, term)| {
                        let active = idx == self.active_terminal;
                        let title = term.read(cx).title.clone();
                        let tid = term.read(cx).id;
                        div()
                            .id(SharedString::from(format!("ttab-{tid}")))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .bg(if active {
                                rgba(t.bg_active)
                            } else {
                                rgba(0x00000000)
                            })
                            .text_size(px(11.5))
                            .text_color(if active { rgba(t.fg) } else { rgba(t.fg_muted) })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.active_terminal = idx;
                                if let Some(tm) = this.terminals.get(idx) {
                                    let fh = tm.read(cx).focus_handle.clone();
                                    window.focus(&fh, cx);
                                }
                                cx.notify();
                            }))
                            .child(title)
                            .children(if self.terminals.len() > 1 {
                                Some(
                                    div()
                                        .id(SharedString::from(format!("tclose-{tid}")))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.terminals.len() > 1 {
                                                let removed = this.terminals.remove(idx);
                                                removed.update(cx, |tm, _| tm.kill());
                                                this.active_terminal = this
                                                    .active_terminal
                                                    .min(this.terminals.len() - 1);
                                                cx.notify();
                                            }
                                        }))
                                        .child(icon("x", 10.0, rgba(t.fg_dim).into())),
                                )
                            } else {
                                None
                            })
                            .into_any_element()
                    })
                    .collect();

                let active_term = self
                    .terminals
                    .get(self.active_terminal)
                    .cloned()
                    .map(|tm| tm.into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element());

                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(10.0))
                            .py(px(4.0))
                            .border_b_1()
                            .border_color(rgba(t.border_subtle))
                            .children(term_tabs),
                    )
                    .child(active_term)
                    .into_any_element()
            }
            BottomTab::Problems => {
                let p_count = self.problems.len();
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(6.0))
                    .child(
                        uniform_list(
                            "prob-list",
                            p_count,
                            cx.processor(|this, range: Range<usize>, _window, cx| {
                                let t = theme();
                                let start = range.start;
                                range
                                    .filter_map(|i| this.problems.get(i).cloned())
                                    .enumerate()
                                    .map(|(offset, p)| {
                                        let i = start + offset;
                                        let path = p.path.clone();
                                        let line = p.line;
                                        let col = p.column;
                                        div()
                                            .id(i)
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(8.0))
                                            .h(px(24.0))
                                            .px(px(8.0))
                                            .rounded(px(5.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(t.bg_hover)))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.open_file_at(
                                                    &path,
                                                    Some(line),
                                                    Some(col),
                                                    Some(window),
                                                    cx,
                                                );
                                            }))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(match p.severity {
                                                        ProblemSeverity::Error => rgba(t.danger_fg),
                                                        ProblemSeverity::Warning => rgba(t.warn_fg),
                                                    })
                                                    .child(format!(
                                                        "{}:{}",
                                                        p.file_name, p.line
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.0))
                                                    .text_color(rgba(t.fg))
                                                    .child(p.message),
                                            )
                                    })
                                    .collect()
                            }),
                        )
                        .h_full(),
                    )
                    .into_any_element()
            }
            BottomTab::Logs => {
                let l_count = self.logs.len();
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(6.0))
                    .child(
                        uniform_list(
                            "logs-list",
                            l_count,
                            cx.processor(|this, range: Range<usize>, _window, _cx| {
                                let t = theme();
                                range
                                    .filter_map(|i| this.logs.get(i).cloned())
                                    .map(|l| {
                                        div()
                                            .flex()
                                            .flex_row()
                                            .gap(px(8.0))
                                            .h(px(20.0))
                                            .px(px(8.0))
                                            .text_size(px(12.0))
                                            .child(
                                                div().text_color(rgba(t.fg_dim)).child(l.timestamp),
                                            )
                                            .child(
                                                div()
                                                    .text_color(rgba(t.accent))
                                                    .child(format!("[{}]", l.source)),
                                            )
                                            .child(div().text_color(rgba(t.fg)).child(l.message))
                                    })
                                    .collect()
                            }),
                        )
                        .h_full(),
                    )
                    .into_any_element()
            }
        };

        island()
            .h(px(self.bottom_height))
            .w_full()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(4.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button(
                                    "btab-term",
                                    "terminal",
                                    self.bottom_tab == BottomTab::Terminal,
                                    14.0,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom_tab = BottomTab::Terminal;
                                    cx.notify();
                                })),
                            )
                            .child(
                                icon_button(
                                    "btab-prob",
                                    "alert-triangle",
                                    self.bottom_tab == BottomTab::Problems,
                                    14.0,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom_tab = BottomTab::Problems;
                                    cx.notify();
                                })),
                            )
                            .child(
                                icon_button(
                                    "btab-logs",
                                    "list",
                                    self.bottom_tab == BottomTab::Logs,
                                    14.0,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom_tab = BottomTab::Logs;
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("bot-new-ps", "plus", false, 14.0).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        let id = this.alloc_id();
                                        let cwd = this
                                            .roots
                                            .first()
                                            .cloned()
                                            .unwrap_or_else(|| PathBuf::from("."));
                                        let tm = cx.new(|cx| PtyTerminal::new(id, "powershell", cwd, cx));
                                        let fh = tm.read(cx).focus_handle.clone();
                                        this.terminals.push(tm);
                                        this.active_terminal = this.terminals.len() - 1;
                                        this.bottom_tab = BottomTab::Terminal;
                                        window.focus(&fh, cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("bot-restart", "rotate-ccw", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(term) =
                                            this.terminals.get(this.active_terminal).cloned()
                                        {
                                            term.update(cx, |t, cx| t.restart(cx));
                                        }
                                    }),
                                ),
                            )
                            .child(
                                icon_button("bot-clear", "trash", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        match this.bottom_tab {
                                            BottomTab::Terminal => {
                                                if let Some(term) =
                                                    this.terminals.get(this.active_terminal).cloned()
                                                {
                                                    term.update(cx, |t, cx| t.clear(cx));
                                                }
                                            }
                                            BottomTab::Logs => this.logs.clear(),
                                            BottomTab::Problems => this.problems.clear(),
                                        }
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("bot-close", "x", false, 14.0).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.bottom_open = false;
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(body)
            .into_any_element()
    }

    fn render_ai_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let msgs: Vec<AnyElement> = self
            .ai_messages
            .iter()
            .enumerate()
            .map(|(idx, m)| {
                let is_user = m.role == AiRole::User;
                let copy_text = m.content.clone();
                div()
                    .p(px(10.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(if is_user {
                        rgba(t.accent_soft)
                    } else {
                        rgba(t.bg_island_elevated)
                    })
                    .border_1()
                    .border_color(rgba(t.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(if is_user {
                                        rgba(t.accent)
                                    } else {
                                        rgba(t.fg_muted)
                                    })
                                    .child(if is_user { "You" } else { "AI" }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(m.attachment.as_ref().map(|a| {
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgba(t.fg_dim))
                                            .child(format!("@{a}"))
                                    }))
                                    .children(if !is_user {
                                        Some(
                                            div()
                                                .id(SharedString::from(format!("ai-cp-{idx}")))
                                                .p(px(2.0))
                                                .rounded(px(4.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .on_click(move |_, _, cx| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(copy_text.clone()),
                                                    );
                                                })
                                                .child(icon("copy", 11.0, rgba(t.fg_dim).into())),
                                        )
                                    } else {
                                        None
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(t.fg))
                            .child(m.content.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        island()
            .w(px(self.ai_width))
            .h_full()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(6.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon("sparkle", 14.0, rgba(t.accent).into()))
                            .children(if self.ai_busy {
                                Some(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgba(t.fg_muted))
                                        .child("..."),
                                )
                            } else {
                                None
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("ai-attach", "pin", self.ai_attach_active, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai_attach_active = !this.ai_attach_active;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_button("ai-regen", "rotate-ccw", false, 13.0).on_click(
                                    cx.listener(|this, _, _, cx| this.regenerate_last_ai(cx)),
                                ),
                            )
                            .child(
                                icon_button("ai-clear", "trash", false, 13.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.ai_messages.clear();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("ai-close", "x", false, 13.0).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.ai_open = false;
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                div()
                    .id("ai-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(10.0))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(msgs),
            )
            .child(
                div()
                    .p(px(8.0))
                    .border_t_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_input))
                            .child(div().flex_1().child(self.ai_input.clone()))
                            .child(
                                icon_button("ai-send", "arrow-up", true, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| this.submit_ai_prompt(cx)),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_statusbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let active_ed = self.active_code_editor();
        let (ln, col) = active_ed
            .as_ref()
            .map(|ed| {
                let e = ed.read(cx);
                (e.cursor_line + 1, e.cursor_col + 1)
            })
            .unwrap_or((1, 1));
        let errors = self
            .problems
            .iter()
            .filter(|p| p.severity == ProblemSeverity::Error)
            .count();
        let warns = self
            .problems
            .iter()
            .filter(|p| p.severity == ProblemSeverity::Warning)
            .count();
        let unread = self.notifications.iter().filter(|n| n.unread).count();

        div()
            .h(px(STATUSBAR_HEIGHT))
            .w_full()
            .px(px(SHELL_GAP))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .text_size(px(11.5))
            .text_color(rgba(t.fg_muted))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("sb-git")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)).text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_scm();
                                this.toggle_sidebar_mode(SidebarMode::Scm, cx);
                            }))
                            .child(icon("git-branch", 12.0, rgba(t.fg_muted).into()))
                            .child(
                                self.git_branch
                                    .clone()
                                    .unwrap_or_else(|| "git".into()),
                            )
                            .children(if self.git_ahead > 0 || self.git_behind > 0 {
                                Some(format!(" ↑{} ↓{}", self.git_ahead, self.git_behind))
                            } else {
                                None
                            }),
                    )
                    .child(
                        div()
                            .id("sb-problems")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)).text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.bottom_open = true;
                                this.bottom_tab = BottomTab::Problems;
                                cx.notify();
                            }))
                            .child(icon("alert-triangle", 12.0, rgba(t.warn_fg).into()))
                            .child(format!("{errors} / {warns}")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .id("sb-pos")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_palette(PaletteMode::GoToLine, window, cx);
                            }))
                            .child(format!("{ln}:{col}")),
                    )
                    .child(
                        div()
                            .id("sb-bell")
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.notifications_open = !this.notifications_open;
                                for n in &mut this.notifications {
                                    n.unread = false;
                                }
                                cx.notify();
                            }))
                            .child(icon("bell", 12.0, rgba(t.fg_muted).into()))
                            .children(if unread > 0 {
                                Some(format!("{unread}"))
                            } else {
                                None
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_palette_modal(&self, mode: PaletteMode, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let item_count = match mode {
            PaletteMode::Commands => self.filtered_palette_commands(cx).len(),
            PaletteMode::GoToFile => self.filtered_palette_files(cx).len(),
            PaletteMode::GoToLine => 1,
        };
        let selected = self.palette_index.min(item_count.saturating_sub(1));

        let kbd_pills = |shortcut: &str| -> AnyElement {
            let parts: Vec<&str> = shortcut.split('+').collect();
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(3.0))
                .children(parts.into_iter().map(|k| {
                    div()
                        .px(px(5.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .bg(rgba(t.bg_hover))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .text_size(px(10.5))
                        .text_color(rgba(t.fg_muted))
                        .child(k.to_string())
                }))
                .into_any_element()
        };

        let list_body: AnyElement = if item_count == 0 {
            div()
                .h(px(120.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.5))
                .text_color(rgba(t.fg_dim))
                .child(match mode {
                    PaletteMode::Commands => "No matching commands",
                    PaletteMode::GoToFile => "No matching files",
                    PaletteMode::GoToLine => "Enter line number",
                })
                .into_any_element()
        } else {
            div()
                .h(px((item_count as f32 * 34.0).min(340.0)))
                .p(px(6.0))
                .child(
                    uniform_list(
                        "pal-list",
                        item_count,
                        cx.processor(move |this, range: Range<usize>, _window, cx| {
                            let t = theme();
                            match mode {
                                PaletteMode::Commands => {
                                    let cmds = this.filtered_palette_commands(cx);
                                    range
                                        .filter_map(|i| cmds.get(i).copied().map(|c| (i, c)))
                                        .map(|(i, cmd)| {
                                            let active = i == selected;
                                            div()
                                                .id(i)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .h(px(34.0))
                                                .px(px(10.0))
                                                .rounded(px(CONTROL_RADIUS))
                                                .bg(if active {
                                                    rgba(t.bg_active)
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.confirm_palette_at(i, window, cx);
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_baseline()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .text_size(px(11.5))
                                                                .text_color(rgba(t.fg_dim))
                                                                .child(cmd.category),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .text_color(rgba(t.fg))
                                                                .child(cmd.title),
                                                        ),
                                                )
                                                .children(if !cmd.shortcut.is_empty() {
                                                    Some(kbd_pills(cmd.shortcut))
                                                } else {
                                                    None
                                                })
                                        })
                                        .collect()
                                }
                                PaletteMode::GoToFile => {
                                    let files = this.filtered_palette_files(cx);
                                    range
                                        .filter_map(|i| files.get(i).cloned().map(|p| (i, p)))
                                        .map(|(i, p)| {
                                            let active = i == selected;
                                            let name = p
                                                .file_name()
                                                .map(|n| n.to_string_lossy().to_string())
                                                .unwrap_or_default();
                                            let rel = this
                                                .roots
                                                .iter()
                                                .find_map(|r| p.strip_prefix(r).ok())
                                                .map(|rp| rp.to_string_lossy().to_string())
                                                .unwrap_or_else(|| {
                                                    p.to_string_lossy().to_string()
                                                });
                                            let (badge, badge_color) = file_icon_badge(&p);
                                            div()
                                                .id(i)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .h(px(34.0))
                                                .px(px(10.0))
                                                .rounded(px(CONTROL_RADIUS))
                                                .bg(if active {
                                                    rgba(t.bg_active)
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(t.bg_hover)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.confirm_palette_at(i, window, cx);
                                                }))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(8.0))
                                                        .child(
                                                            div()
                                                                .w(px(18.0))
                                                                .h(px(15.0))
                                                                .rounded(px(3.0))
                                                                .bg(rgba(
                                                                    (badge_color & 0xffffff00)
                                                                        | 0x26,
                                                                ))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .text_size(px(9.0))
                                                                .text_color(rgba(badge_color))
                                                                .child(badge),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(13.0))
                                                                .text_color(rgba(t.fg))
                                                                .child(name),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.5))
                                                        .text_color(rgba(t.fg_dim))
                                                        .child(rel),
                                                )
                                        })
                                        .collect()
                                }
                                PaletteMode::GoToLine => vec![div()
                                    .id(0)
                                    .h(px(34.0))
                                    .px(px(10.0))
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.5))
                                    .text_color(rgba(t.fg_muted))
                                    .child("Type a line number and press Enter to jump")],
                            }
                        }),
                    )
                    .track_scroll(&self.palette_scroll)
                    .h_full(),
                )
                .into_any_element()
        };

        div()
            .id("palette-overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000070))
            .flex()
            .justify_center()
            .pt(px(88.0))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let count = match mode {
                    PaletteMode::Commands => this.filtered_palette_commands(cx).len(),
                    PaletteMode::GoToFile => this.filtered_palette_files(cx).len(),
                    PaletteMode::GoToLine => 1,
                };
                match event.keystroke.key.as_str() {
                    "down" => {
                        if count > 0 {
                            this.palette_index = (this.palette_index + 1).min(count - 1);
                            this.palette_scroll
                                .scroll_to_item(this.palette_index, ScrollStrategy::Nearest);
                            cx.notify();
                        }
                    }
                    "up" => {
                        this.palette_index = this.palette_index.saturating_sub(1);
                        this.palette_scroll
                            .scroll_to_item(this.palette_index, ScrollStrategy::Nearest);
                        cx.notify();
                    }
                    "enter" => {
                        let idx = this.palette_index.min(count.saturating_sub(1));
                        this.confirm_palette_at(idx, window, cx);
                    }
                    "escape" => {
                        this.palette_mode = None;
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.palette_mode = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-card")
                    .w(px(600.0))
                    .rounded(px(12.0))
                    .bg(rgba(t.bg_island))
                    .border_1()
                    .border_color(rgba(t.border))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, _| {})
                    .child(
                        div()
                            .h(px(46.0))
                            .px(px(14.0))
                            .border_b_1()
                            .border_color(rgba(t.border_subtle))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(icon("search", 15.0, rgba(t.fg_dim).into()))
                            .child(div().flex_1().child(self.palette_input.clone())),
                    )
                    .child(list_body)
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(14.0))
                            .border_t_1()
                            .border_color(rgba(t.border_subtle))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(14.0))
                            .text_size(px(11.0))
                            .text_color(rgba(t.fg_dim))
                            .child("↑↓ navigate")
                            .child("↵ run")
                            .child("Esc close"),
                    ),
            )
            .into_any_element()
    }

    fn render_shortcuts_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let rows: Vec<AnyElement> = PALETTE_COMMANDS
            .iter()
            .filter(|c| !c.shortcut.is_empty())
            .map(|c| {
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .bg(rgba(t.bg_island_elevated))
                    .child(div().text_size(px(12.5)).text_color(rgba(t.fg)).child(c.title))
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(rgba(t.bg_hover))
                            .text_size(px(11.5))
                            .text_color(rgba(t.accent))
                            .child(c.shortcut),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .id("shortcuts-overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000080))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.shortcuts_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("shortcuts-card")
                    .w(px(500.0))
                    .max_h(px(460.0))
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .bg(rgba(t.bg_island))
                    .border_1()
                    .border_color(rgba(t.border))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .on_click(|_, _, _| {})
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(rgba(t.fg))
                                    .child("Shortcuts"),
                            )
                            .child(
                                icon_button("sc-close", "x", false, 14.0).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.shortcuts_open = false;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .id("sc-list")
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .overflow_y_scroll()
                            .children(rows),
                    ),
            )
            .into_any_element()
    }

    fn render_tree_context_menu(&self, menu: &TreeContextMenu, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let path = menu.path.clone();
        let is_dir = menu.is_dir;
        let is_extra_root = is_dir
            && self.roots.len() > 1
            && self.roots.iter().skip(1).any(|r| r == &path);
        let name_for_ren = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let item = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(6.0))
                .text_size(px(12.5))
                .text_color(rgba(t.fg))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .child(label)
        };

        let p_open = path.clone();
        let p_split = path.clone();
        let p_new_f = path.clone();
        let p_new_d = path.clone();
        let p_ren = path.clone();
        let p_del = path.clone();
        let p_cp = path.clone();
        let p_cpr = path.clone();
        let p_rev = path.clone();
        let p_add = path.clone();
        let p_rem = path.clone();

        div()
            .id("tree-menu-backdrop")
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.tree_menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    this.tree_menu = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("tree-menu-card")
                    .absolute()
                    .left(menu.pos.x)
                    .top(menu.pos.y)
                    .w(px(200.0))
                    .p(px(4.0))
                    .rounded(px(8.0))
                    .bg(rgba(t.bg_island_elevated))
                    .border_1()
                    .border_color(rgba(t.border))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                    .children(if !is_dir {
                        Some(
                            item("tm-open", "Open").on_click(cx.listener(move |this, _, window, cx| {
                                this.tree_menu = None;
                                this.open_file_at(&p_open, None, None, Some(window), cx);
                            })),
                        )
                    } else {
                        None
                    })
                    .children(if !is_dir {
                        Some(
                            item("tm-split", "Open to the Side").on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.tree_menu = None;
                                    this.open_file_at(&p_split, None, None, Some(window), cx);
                                    this.split_open = true;
                                    cx.notify();
                                },
                            )),
                        )
                    } else {
                        None
                    })
                    .child(item("tm-new-file", "New File").on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.tree_menu = None;
                            this.selected_tree_path = Some(p_new_f.clone());
                            this.new_entry_prompt = Some(false);
                            this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                            cx.notify();
                        },
                    )))
                    .child(item("tm-new-dir", "New Folder").on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.tree_menu = None;
                            this.selected_tree_path = Some(p_new_d.clone());
                            this.new_entry_prompt = Some(true);
                            this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                            cx.notify();
                        },
                    )))
                    .child(item("tm-rename", "Rename").on_click(cx.listener(
                        move |this, _, window, cx| {
                            this.tree_menu = None;
                            this.rename_target = Some(p_ren.clone());
                            this.rename_input
                                .update(cx, |ti, cx| ti.set_text(name_for_ren.clone(), true, cx));
                            this.rename_input.read(cx).focus_handle(cx).focus(window, cx);
                            cx.notify();
                        },
                    )))
                    .child(item("tm-delete", "Delete").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.tree_menu = None;
                            this.delete_tree_entry(&p_del, cx);
                        },
                    )))
                    .child(div().h(px(1.0)).my(px(3.0)).bg(rgba(t.border_subtle)))
                    .child(item("tm-copy-path", "Copy Path").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.tree_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                p_cp.to_string_lossy().to_string(),
                            ));
                            cx.notify();
                        },
                    )))
                    .child(item("tm-copy-rel", "Copy Relative Path").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.tree_menu = None;
                            let rel = this
                                .roots
                                .iter()
                                .find_map(|r| p_cpr.strip_prefix(r).ok())
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| p_cpr.to_string_lossy().to_string());
                            cx.write_to_clipboard(ClipboardItem::new_string(rel));
                            cx.notify();
                        },
                    )))
                    .child(item("tm-reveal", "Reveal in Explorer").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.tree_menu = None;
                            this.reveal_in_os(&p_rev);
                            cx.notify();
                        },
                    )))
                    .children(if is_dir {
                        Some(item("tm-add-root", "Add Folder to Workspace").on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.tree_menu = None;
                                this.add_folder_root(p_add.clone(), cx);
                            },
                        )))
                    } else {
                        None
                    })
                    .children(if is_extra_root {
                        Some(item("tm-rem-root", "Remove from Workspace").on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.tree_menu = None;
                                this.remove_folder_root(&p_rem, cx);
                            },
                        )))
                    } else {
                        None
                    }),
            )
            .into_any_element()
    }

    fn render_notifications_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        div()
            .id("notif-popover")
            .absolute()
            .right(px(12.0))
            .bottom(px(34.0))
            .w(px(300.0))
            .p(px(10.0))
            .rounded(px(12.0))
            .bg(rgba(t.bg_island))
            .border_1()
            .border_color(rgba(t.border))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_muted))
                            .child("Notifications"),
                    )
                    .child(
                        icon_button("notif-clear", "trash", false, 13.0).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.notifications.clear();
                                cx.notify();
                            },
                        )),
                    ),
            )
            .children(self.notifications.iter().take(6).map(|n| {
                let nid = n.id;
                div()
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .bg(rgba(t.bg_island_elevated))
                    .flex()
                    .flex_row()
                    .items_start()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(12.5)).text_color(rgba(t.fg)).child(n.title.clone()))
                            .child(div().text_size(px(11.5)).text_color(rgba(t.fg_muted)).child(n.detail.clone())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("notif-dis-{nid}")))
                            .p(px(2.0))
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.notifications.retain(|item| item.id != nid);
                                cx.notify();
                            }))
                            .child(icon("x", 11.0, rgba(t.fg_dim).into())),
                    )
            }))
            .into_any_element()
    }
}

impl Render for MorselApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let backdrop = global_settings(cx).backdrop;
        if backdrop != self.applied_backdrop {
            self.applied_backdrop = backdrop;
            window.set_background_appearance(WindowBackgroundAppearance::Opaque);
            window.set_background_appearance(backdrop.to_gpui());
        }

        let root_bg = if backdrop == BackdropMode::Off {
            t.bg_root
        } else if current_theme() == ThemeKind::Light {
            0xffffff48
        } else {
            0x00000048
        };

        let titlebar = self.render_titlebar(window, cx);
        let sidebar = if self.sidebar_open {
            Some(self.render_sidebar(cx))
        } else {
            None
        };
        let editor_island = self.render_editor_island(cx);
        let bottom = if self.bottom_open {
            Some(self.render_bottom_panel(cx))
        } else {
            None
        };
        let ai = if self.ai_open {
            Some(self.render_ai_panel(cx))
        } else {
            None
        };
        let statusbar = self.render_statusbar(cx);

        div()
            .id("morsel-shell")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(rgba(root_bg))
            .text_color(rgba(t.fg))
            .flex()
            .flex_col()
            .on_mouse_move(cx.listener(Self::on_mouse_move_shell))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.resizing.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &OpenFolder, _, cx| this.prompt_open_folder(cx)))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| this.new_untitled(window, cx)))
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.save_active(cx)))
            .on_action(cx.listener(|this, _: &SaveAll, _, cx| this.save_all(cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_active_tab(cx)))
            .on_action(cx.listener(|this, _: &CloseOtherTabs, _, cx| this.close_other_tabs(cx)))
            .on_action(cx.listener(|this, _: &CloseAllTabs, _, cx| this.close_all_tabs(cx)))
            .on_action(cx.listener(|this, _: &PinTab, _, cx| this.toggle_pin_active(cx)))
            .on_action(cx.listener(|this, _: &ReopenClosedTab, window, cx| this.reopen_closed(window, cx)))
            .on_action(cx.listener(|this, _: &SplitEditor, _, cx| {
                this.split_open = !this.split_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                this.sidebar_open = !this.sidebar_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleBottomPanel, _, cx| {
                this.bottom_open = !this.bottom_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleAiPanel, _, cx| {
                this.ai_open = !this.ai_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| {
                this.open_palette(PaletteMode::Commands, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToFile, window, cx| {
                this.open_palette(PaletteMode::GoToFile, window, cx);
            }))
            .on_action(cx.listener(|this, _: &GoToLine, window, cx| {
                this.open_palette(PaletteMode::GoToLine, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FindInFile, window, cx| {
                this.find_open = true;
                this.find_input.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ReplaceInFile, window, cx| {
                this.find_open = true;
                this.find_input.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &FindInWorkspace, window, cx| {
                this.sidebar_open = true;
                this.sidebar_mode = SidebarMode::Search;
                this.search_input.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &OpenSettings, _, cx| open_settings_window(cx)))
            .on_action(cx.listener(|this, _: &ShowKeyboardShortcuts, _, cx| {
                this.shortcuts_open = !this.shortcuts_open;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowExplorer, _, cx| {
                this.sidebar_open = true;
                this.sidebar_mode = SidebarMode::Explorer;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowScm, _, cx| {
                this.sidebar_open = true;
                this.sidebar_mode = SidebarMode::Scm;
                this.refresh_scm();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowDebug, _, cx| {
                this.sidebar_open = true;
                this.sidebar_mode = SidebarMode::Debug;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowExtensions, _, cx| {
                this.sidebar_open = true;
                this.sidebar_mode = SidebarMode::Extensions;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ShowTerminal, _, cx| {
                this.bottom_open = true;
                this.bottom_tab = BottomTab::Terminal;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &RunActiveFile, _, cx| this.run_active_file(cx)))
            .on_action(cx.listener(|this, _: &ToggleComment, _, cx| this.toggle_comment_active(cx)))
            .on_action(cx.listener(|this, _: &FormatDocument, _, cx| this.format_active(cx)))
            .on_action(cx.listener(|this, _: &MoveLineUp, _, cx| {
                if let Some(ed) = this.active_code_editor() {
                    ed.update(cx, |e, cx| e.move_line_up(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &MoveLineDown, _, cx| {
                if let Some(ed) = this.active_code_editor() {
                    ed.update(cx, |e, cx| e.move_line_down(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CopyLineDown, _, cx| {
                if let Some(ed) = this.active_code_editor() {
                    ed.update(cx, |e, cx| e.copy_line_down(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &FindNext, _, cx| {
                let q = this.find_input.read(cx).text().to_string();
                if let Some(ed) = this.active_code_editor() {
                    ed.update(cx, |e, cx| e.jump_next_match(&q, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &FindPrev, _, cx| {
                let q = this.find_input.read(cx).text().to_string();
                if let Some(ed) = this.active_code_editor() {
                    ed.update(cx, |e, cx| e.jump_prev_match(&q, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &EscapeAction, _, cx| {
                this.palette_mode = None;
                this.shortcuts_open = false;
                this.notifications_open = false;
                this.new_entry_prompt = None;
                this.rename_target = None;
                this.tree_menu = None;
                cx.notify();
            }))
            .child(titlebar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .px(px(SHELL_GAP))
                    .children(sidebar.map(|sb| {
                        div()
                            .flex()
                            .flex_row()
                            .h_full()
                            .child(sb)
                            .child(
                                div()
                                    .id("sidebar-resize")
                                    .w(px(SHELL_GAP))
                                    .h_full()
                                    .cursor_ew_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                                            let x: f32 = e.position.x.into();
                                            this.resizing = Some((
                                                ResizeTarget::Sidebar,
                                                x,
                                                this.sidebar_width,
                                            ));
                                        }),
                                    ),
                            )
                            .into_any_element()
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .child(editor_island)
                            .children(bottom.map(|bp| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .w_full()
                                    .child(
                                        div()
                                            .id("bottom-resize")
                                            .h(px(SHELL_GAP))
                                            .w_full()
                                            .cursor_ns_resize()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, e: &MouseDownEvent, _, _| {
                                                    let y: f32 = e.position.y.into();
                                                    this.resizing = Some((
                                                        ResizeTarget::BottomPanel,
                                                        y,
                                                        this.bottom_height,
                                                    ));
                                                }),
                                            ),
                                    )
                                    .child(bp)
                                    .into_any_element()
                            })),
                    )
                    .children(ai.map(|ap| {
                        div()
                            .flex()
                            .flex_row()
                            .h_full()
                            .child(
                                div()
                                    .id("ai-resize")
                                    .w(px(SHELL_GAP))
                                    .h_full()
                                    .cursor_ew_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                                            let x: f32 = e.position.x.into();
                                            this.resizing =
                                                Some((ResizeTarget::AiPanel, x, this.ai_width));
                                        }),
                                    ),
                            )
                            .child(ap)
                            .into_any_element()
                    })),
            )
            .child(statusbar)
            .children(self.palette_mode.map(|m| self.render_palette_modal(m, cx)))
            .children(if self.shortcuts_open {
                Some(self.render_shortcuts_modal(cx))
            } else {
                None
            })
            .children(if self.notifications_open {
                Some(self.render_notifications_popover(cx))
            } else {
                None
            })
            .children(
                self.tree_menu
                    .as_ref()
                    .map(|menu| self.render_tree_context_menu(menu, cx)),
            )
    }
}
