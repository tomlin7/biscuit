//! Morsel GPUI main application shell: Island chrome, TitleBar with window controls,
//! Resizable Sidebar/Bottom/AI/Split panels, Editor, Terminal tabs, AI Assistant, StatusBar,
//! Command Palette, Settings, and Keyboard Shortcuts.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use gpui::{
    div, prelude::*, px, rgba, AnyElement, App, ClipboardItem, Context, Entity, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    SharedString, Subscription, Window, WindowControlArea,
};

use crate::actions::*;
use crate::editor::{
    active_enclosing_symbol, render_csv_view, render_diff_view, render_hex_view, render_image_view,
    render_markdown_preview, render_text_editor, render_welcome_view, EditorTab, Eol, TabKind,
};
use crate::panels::{query_ai, run_shell_command, AiMessage, AiRole, DebugState, TerminalSession};
use crate::state::{
    build_tree_rows, collect_all_workspace_files, default_extensions, file_icon_badge,
    git_branch_and_status, git_status_map, now_hms, scan_outline, scan_problems_for_file,
    search_workspace, AppSettings, BottomTab, ExtensionEntry, LogEntry, NotificationItem,
    PaletteMode, ProblemItem, ProblemSeverity, RecentHistory, ResizeTarget, ScmEntry, SearchHit,
    SettingsCategory, SidebarMode, TreeRow, PICKABLE_LANGUAGES,
};
use crate::style::{
    icon, icon_button, island, set_theme, theme, ThemeKind, CONTROL_RADIUS, SHELL_GAP,
    STATUSBAR_HEIGHT, TITLEBAR_HEIGHT,
};
use crate::text_input::{Changed as InputChanged, Enter as InputEnter, TextInput};

#[derive(Clone)]
struct PaletteCommand {
    title: &'static str,
    category: &'static str,
    shortcut: &'static str,
    action: fn(&mut MorselApp, &mut Window, &mut Context<MorselApp>),
}

const PALETTE_COMMANDS: &[PaletteCommand] = &[
    PaletteCommand { title: "Open Folder...", category: "File", shortcut: "Ctrl+O", action: |this, _w, cx| this.prompt_open_folder(cx) },
    PaletteCommand { title: "New File", category: "File", shortcut: "Ctrl+N", action: |this, _w, cx| this.new_untitled(cx) },
    PaletteCommand { title: "Save File", category: "File", shortcut: "Ctrl+S", action: |this, _w, cx| this.save_active(cx) },
    PaletteCommand { title: "Save All", category: "File", shortcut: "", action: |this, _w, cx| this.save_all(cx) },
    PaletteCommand { title: "Close Tab", category: "View", shortcut: "Ctrl+W", action: |this, _w, cx| this.close_active_tab(cx) },
    PaletteCommand { title: "Close Other Editors", category: "View", shortcut: "", action: |this, _w, cx| this.close_other_tabs(cx) },
    PaletteCommand { title: "Close All Tabs", category: "View", shortcut: "", action: |this, _w, cx| this.close_all_tabs(cx) },
    PaletteCommand { title: "Pin / Unpin Tab", category: "View", shortcut: "", action: |this, _w, cx| this.toggle_pin_active(cx) },
    PaletteCommand { title: "Reopen Closed Editor", category: "View", shortcut: "Ctrl+Shift+T", action: |this, _w, cx| this.reopen_closed(cx) },
    PaletteCommand { title: "Split Editor", category: "View", shortcut: "Ctrl+\\", action: |this, _w, cx| { this.split_open = !this.split_open; cx.notify(); } },
    PaletteCommand { title: "Toggle Sidebar", category: "View", shortcut: "Ctrl+B", action: |this, _w, cx| { this.sidebar_open = !this.sidebar_open; cx.notify(); } },
    PaletteCommand { title: "Toggle Bottom Panel", category: "View", shortcut: "Ctrl+J", action: |this, _w, cx| { this.bottom_open = !this.bottom_open; cx.notify(); } },
    PaletteCommand { title: "Toggle AI Assistant", category: "View", shortcut: "Ctrl+Shift+I", action: |this, _w, cx| { this.ai_open = !this.ai_open; cx.notify(); } },
    PaletteCommand { title: "Show Explorer", category: "View", shortcut: "Ctrl+Shift+E", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Explorer; cx.notify(); } },
    PaletteCommand { title: "Find in Workspace", category: "Search", shortcut: "Ctrl+Shift+F", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Search; cx.notify(); } },
    PaletteCommand { title: "Show Source Control", category: "Git", shortcut: "Ctrl+Shift+G", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Scm; this.refresh_scm(); cx.notify(); } },
    PaletteCommand { title: "Show Debug", category: "Debug", shortcut: "Ctrl+Shift+D", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Debug; cx.notify(); } },
    PaletteCommand { title: "Show Extensions", category: "View", shortcut: "Ctrl+Shift+X", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Extensions; cx.notify(); } },
    PaletteCommand { title: "Show Outline", category: "View", shortcut: "", action: |this, _w, cx| { this.sidebar_open = true; this.sidebar_mode = SidebarMode::Outline; cx.notify(); } },
    PaletteCommand { title: "Toggle Terminal", category: "Terminal", shortcut: "Ctrl+`", action: |this, _w, cx| { this.bottom_open = true; this.bottom_tab = BottomTab::Terminal; cx.notify(); } },
    PaletteCommand { title: "Run Active File in Terminal", category: "Terminal", shortcut: "F5", action: |this, _w, cx| this.run_active_file(cx) },
    PaletteCommand { title: "Show Problems", category: "View", shortcut: "", action: |this, _w, cx| { this.bottom_open = true; this.bottom_tab = BottomTab::Problems; cx.notify(); } },
    PaletteCommand { title: "Show Logs", category: "View", shortcut: "", action: |this, _w, cx| { this.bottom_open = true; this.bottom_tab = BottomTab::Logs; cx.notify(); } },
    PaletteCommand { title: "Cycle Theme (Dark / Light / Gruvbox / Catppuccin)", category: "Preferences", shortcut: "", action: |this, _w, cx| this.cycle_theme(cx) },
    PaletteCommand { title: "Open Settings", category: "Preferences", shortcut: "Ctrl+,", action: |this, _w, cx| { this.settings_open = true; cx.notify(); } },
    PaletteCommand { title: "Keyboard Shortcuts", category: "Preferences", shortcut: "Ctrl+K Ctrl+S", action: |this, _w, cx| { this.shortcuts_open = true; cx.notify(); } },
    PaletteCommand { title: "Toggle Word Wrap", category: "Editor", shortcut: "Alt+Z", action: |this, _w, cx| { this.settings.word_wrap = !this.settings.word_wrap; this.settings.save(); cx.notify(); } },
    PaletteCommand { title: "Toggle Minimap", category: "Editor", shortcut: "", action: |this, _w, cx| { this.settings.minimap = !this.settings.minimap; this.settings.save(); cx.notify(); } },
    PaletteCommand { title: "Toggle Relative Line Numbers", category: "Editor", shortcut: "", action: |this, _w, cx| { this.settings.relative_line_numbers = !this.settings.relative_line_numbers; this.settings.save(); cx.notify(); } },
    PaletteCommand { title: "Format Document", category: "Editor", shortcut: "", action: |this, _w, cx| this.format_active(cx) },
    PaletteCommand { title: "Toggle Line Comment", category: "Editor", shortcut: "Ctrl+/", action: |this, _w, cx| this.toggle_comment_active(cx) },
    PaletteCommand { title: "Reopen with Hex Editor", category: "View", shortcut: "", action: |this, _w, cx| this.reopen_active_as(TabKind::Hex, cx) },
    PaletteCommand { title: "Reopen with Text Editor", category: "View", shortcut: "", action: |this, _w, cx| this.reopen_active_as(TabKind::Text, cx) },
    PaletteCommand { title: "Toggle Markdown Preview", category: "View", shortcut: "", action: |this, _w, cx| this.toggle_markdown_preview(cx) },
];

pub struct MorselApp {
    focus_handle: FocusHandle,
    pub settings: AppSettings,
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
    pub terminals: Vec<TerminalSession>,
    pub active_terminal: usize,
    pub terminal_input: Entity<TextInput>,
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
    pub settings_open: bool,
    pub settings_tab: SettingsCategory,
    pub shortcuts_open: bool,
    pub ai_key_input: Entity<TextInput>,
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
        let settings = AppSettings::load();
        set_theme(settings.theme);
        let history = RecentHistory::load();

        let explorer_filter_input = cx.new(|cx| TextInput::new("Filter", cx));
        let new_entry_input = cx.new(|cx| TextInput::new("Name...", cx));
        let rename_input = cx.new(|cx| TextInput::new("New name...", cx));
        let find_input = cx.new(|cx| TextInput::new("Find in file...", cx));
        let replace_input = cx.new(|cx| TextInput::new("Replace with...", cx));
        let search_input = cx.new(|cx| TextInput::new("Search workspace...", cx));
        let search_replace_input = cx.new(|cx| TextInput::new("Replace...", cx));
        let scm_commit_input = cx.new(|cx| TextInput::new("Commit message...", cx));
        let terminal_input = cx.new(|cx| TextInput::new("Run command (or # prompt for AI)...", cx));
        let ai_input = cx.new(|cx| TextInput::new("Ask Morsel AI...", cx));
        let palette_input = cx.new(|cx| TextInput::new("Type a command or file name...", cx));
        let ai_key_input = cx.new(|cx| {
            let mut ti = TextInput::new("sk-...", cx).masked();
            ti.set_text(&settings.ai_api_key, false, cx);
            ti
        });

        let mut subs = Vec::new();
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
        subs.push(cx.subscribe(&find_input, |this, _, _: &InputEnter, cx| {
            let q = this.find_input.read(cx).text().to_string();
            if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                tab.jump_next_match(&q);
            }
            cx.notify();
        }));
        subs.push(cx.subscribe(&search_input, |this, _, _: &InputEnter, cx| {
            this.run_workspace_search(cx);
        }));
        subs.push(cx.subscribe(&terminal_input, |this, _, _: &InputEnter, cx| {
            this.submit_terminal_command(cx);
        }));
        subs.push(cx.subscribe(&ai_input, |this, _, _: &InputEnter, cx| {
            this.submit_ai_prompt(cx);
        }));
        subs.push(cx.subscribe(&palette_input, |this, _, _: &InputEnter, cx| {
            this.confirm_palette_first(cx);
        }));
        subs.push(cx.subscribe(&ai_key_input, |this, input, _: &InputChanged, cx| {
            this.settings.ai_api_key = input.read(cx).text().to_string();
            this.settings.save();
        }));

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let term = TerminalSession::new(1, "powershell", cwd);

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            settings,
            history,
            sidebar_open: true,
            sidebar_width: 280.0,
            sidebar_mode: SidebarMode::Explorer,
            bottom_open: false,
            bottom_height: 220.0,
            bottom_tab: BottomTab::Terminal,
            ai_open: false,
            ai_width: 360.0,
            split_open: false,
            split_ratio: 0.5,
            resizing: None,
            roots: Vec::new(),
            expanded_dirs: HashSet::new(),
            selected_tree_path: None,
            tree_rows: Vec::new(),
            explorer_filter_input,
            new_entry_prompt: None,
            new_entry_input,
            rename_target: None,
            rename_input,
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
            terminal_input,
            problems: Vec::new(),
            logs: vec![LogEntry {
                timestamp: now_hms(),
                source: "app".into(),
                message: "Morsel GPUI started.".into(),
            }],
            ai_messages: vec![AiMessage {
                role: AiRole::Assistant,
                content: "Ready. Ask about your workspace or attach the active buffer.".into(),
                attachment: None,
            }],
            ai_attach_active: true,
            ai_busy: false,
            ai_input,
            debug: DebugState::default(),
            extensions: default_extensions(),
            palette_mode: None,
            palette_input,
            settings_open: false,
            settings_tab: SettingsCategory::Appearance,
            shortcuts_open: false,
            ai_key_input,
            notifications_open: false,
            notifications: vec![NotificationItem {
                id: 1,
                title: "Welcome to Morsel".into(),
                detail: "Island chrome and native GPUI rendering active.".into(),
                unread: true,
            }],
            _subs: subs,
        };

        if let Some(first_arg) = std::env::args().nth(1) {
            let p = PathBuf::from(first_arg);
            if p.is_dir() {
                app.open_folder_at(p, cx);
            } else if p.is_file() {
                app.open_file_at(&p, None, None, cx);
            }
        }
        app
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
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
        if !self.roots.contains(&path) {
            self.roots = vec![path.clone()];
        }
        self.expanded_dirs.insert(path.clone());
        self.selected_tree_path = Some(path.clone());
        self.history.push_folder(&path);
        self.rebuild_tree_with_cx(cx);
        self.refresh_scm();
        if let Some(t) = self.terminals.get_mut(self.active_terminal) {
            t.cwd = path.clone();
        }
        self.push_log("workspace", format!("Opened folder {}", path.display()));
        cx.notify();
    }

    fn rebuild_tree_with_cx(&mut self, cx: &App) {
        let filter = self.explorer_filter_input.read(cx).text().to_string();
        self.tree_rows = build_tree_rows(
            &self.roots,
            &self.expanded_dirs,
            &filter,
            self.settings.hide_dotfiles,
        );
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

    pub fn new_untitled(&mut self, cx: &mut Context<Self>) {
        let id = self.alloc_id();
        let tab = EditorTab::untitled(id, self.tabs.len() + 1);
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        cx.notify();
    }

    pub fn open_file_at(
        &mut self,
        path: &Path,
        line: Option<usize>,
        col: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if let Some(idx) = self
            .tabs
            .iter()
            .position(|t| t.path.as_deref() == Some(path))
        {
            self.active_tab = idx;
            if let Some(l) = line {
                self.tabs[idx].jump_to(l, col.unwrap_or(1));
            }
            cx.notify();
            return;
        }

        let id = self.alloc_id();
        match EditorTab::from_file(id, path) {
            Ok(mut tab) => {
                if let Some(l) = line {
                    tab.jump_to(l, col.unwrap_or(1));
                }
                self.history.push_file(path);
                self.tabs.push(tab);
                self.active_tab = self.tabs.len() - 1;
                self.recompute_problems();
                self.push_log("editor", format!("Opened {}", path.display()));
            }
            Err(err) => {
                self.push_log("editor", format!("Failed to open {}: {err}", path.display()));
                self.push_notification("Open failed", err);
            }
        }
        cx.notify();
    }

    fn recompute_problems(&mut self) {
        let mut all = Vec::new();
        for tab in &self.tabs {
            if let Some(p) = &tab.path {
                all.extend(scan_problems_for_file(p, &tab.lines));
            }
        }
        self.problems = all;
    }

    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            match tab.save() {
                Ok(()) => {
                    let name = tab.title.clone();
                    self.push_log("fs", format!("Saved {name}"));
                    self.recompute_problems();
                    self.refresh_scm();
                }
                Err(err) => {
                    self.push_log("fs", format!("Save error: {err}"));
                }
            }
        }
        cx.notify();
    }

    pub fn save_all(&mut self, cx: &mut Context<Self>) {
        for tab in &mut self.tabs {
            if tab.dirty && tab.path.is_some() {
                let _ = tab.save();
            }
        }
        self.recompute_problems();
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
        self.recompute_problems();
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
            self.recompute_problems();
            cx.notify();
        }
    }

    pub fn close_all_tabs(&mut self, cx: &mut Context<Self>) {
        self.tabs.clear();
        let id = self.alloc_id();
        self.tabs.push(EditorTab::welcome(id));
        self.active_tab = 0;
        self.secondary_tab = 0;
        self.recompute_problems();
        cx.notify();
    }

    pub fn toggle_pin_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.pinned = !tab.pinned;
        }
        cx.notify();
    }

    pub fn reopen_closed(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.closed_paths.pop() {
            self.open_file_at(&path, None, None, cx);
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
                tab.kind = TabKind::MarkdownPreview;
            }
        }
        cx.notify();
    }

    pub fn format_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.format_document();
        }
        cx.notify();
    }

    pub fn toggle_comment_active(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.toggle_comment();
        }
        cx.notify();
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

    pub fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        let next = self.settings.theme.next();
        self.set_theme_kind(next, cx);
    }

    pub fn set_theme_kind(&mut self, kind: ThemeKind, cx: &mut Context<Self>) {
        self.settings.theme = kind;
        set_theme(kind);
        self.settings.save();
        cx.notify();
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
                        self.open_file_at(&target, None, None, cx);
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
        self.search_hits = search_workspace(
            &self.roots,
            &q,
            self.search_match_case,
            self.search_regex,
            self.settings.hide_dotfiles,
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
                let updated = content.replace(&find, &replace);
                let _ = fs::write(&path, updated);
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
                    vec!["(No diff — file may be untracked)".into()]
                } else {
                    text.lines().map(|l| l.to_string()).collect()
                }
            }
            Err(e) => vec![format!("Failed to run git diff: {e}")],
        };
        let id = self.alloc_id();
        self.tabs
            .push(EditorTab::diff(id, format!("Diff: {rel_path}"), diff_lines));
        self.active_tab = self.tabs.len() - 1;
        cx.notify();
    }

    fn submit_terminal_command(&mut self, cx: &mut Context<Self>) {
        let cmd = self.terminal_input.read(cx).text().to_string();
        self.terminal_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        if cmd.trim().is_empty() {
            return;
        }
        if let Some(prompt) = cmd.trim().strip_prefix('#') {
            self.ai_open = true;
            let p = prompt.trim().to_string();
            self.run_ai_with_prompt(p, cx);
            return;
        }
        self.execute_in_active_terminal(cmd, cx);
    }

    fn execute_in_active_terminal(&mut self, cmd: String, cx: &mut Context<Self>) {
        let term_idx = self.active_terminal;
        let Some(term) = self.terminals.get_mut(term_idx) else {
            return;
        };
        term.lines.push(format!("$ {}", cmd.trim()));
        term.busy = true;
        let shell = term.shell.clone();
        let cwd = term.cwd.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (out_lines, new_cwd, clear) = run_shell_command(&shell, &cwd, &cmd);
            let _ = this.update(cx, |app, cx| {
                if let Some(t) = app.terminals.get_mut(term_idx) {
                    if clear {
                        t.lines.clear();
                    } else {
                        t.lines.extend(out_lines);
                        if let Some(nc) = new_cwd {
                            t.cwd = nc;
                        }
                        if t.lines.len() > 600 {
                            let drain = t.lines.len() - 600;
                            t.lines.drain(0..drain);
                        }
                    }
                    t.busy = false;
                }
                cx.notify();
            });
        })
        .detach();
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
                if tab.kind == TabKind::Text {
                    (Some(tab.title.clone()), Some(tab.text_value()))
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

        let settings = self.settings.clone();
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
        self.palette_input.update(cx, |ti, cx| ti.set_text("", false, cx));
        self.palette_input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn confirm_palette_first(&mut self, cx: &mut Context<Self>) {
        let Some(mode) = self.palette_mode else {
            return;
        };
        let q = self.palette_input.read(cx).text().trim().to_string();
        match mode {
            PaletteMode::GoToLine => {
                if let Ok(line) = q.parse::<usize>() {
                    if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                        tab.jump_to(line, 1);
                    }
                }
                self.palette_mode = None;
            }
            PaletteMode::GoToFile => {
                let files = collect_all_workspace_files(&self.roots, self.settings.hide_dotfiles);
                let q_low = q.to_lowercase();
                if let Some(found) = files
                    .into_iter()
                    .find(|p| p.to_string_lossy().to_lowercase().contains(&q_low))
                {
                    self.open_file_at(&found, None, None, cx);
                }
                self.palette_mode = None;
            }
            PaletteMode::Commands => {
                self.palette_mode = None;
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
                self.sidebar_width = (start_val + (mx - start_pos)).clamp(190.0, 520.0);
            }
            ResizeTarget::AiPanel => {
                self.ai_width = (start_val - (mx - start_pos)).clamp(240.0, 560.0);
            }
            ResizeTarget::BottomPanel => {
                self.bottom_height = (start_val - (my - start_pos)).clamp(120.0, 480.0);
            }
            ResizeTarget::SplitRatio => {
                let win_w: f32 = window.bounds().size.width.into();
                let usable = (win_w - self.sidebar_width).max(300.0);
                self.split_ratio = (start_val + (mx - start_pos) / usable).clamp(0.2, 0.8);
            }
        }
        cx.notify();
    }

    fn on_editor_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette_mode.is_some() || self.settings_open || self.shortcuts_open {
            return;
        }
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        if tab.kind != TabKind::Text {
            return;
        }
        let ks = &event.keystroke;
        if ks.modifiers.alt {
            return;
        }
        let shift = ks.modifiers.shift;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        if ctrl {
            match ks.key.as_str() {
                "left" => {
                    tab.word_left(shift);
                    cx.notify();
                }
                "right" => {
                    tab.word_right(shift);
                    cx.notify();
                }
                _ => {}
            }
            return;
        }

        match ks.key.as_str() {
            "backspace" => {
                tab.backspace();
                cx.notify();
            }
            "delete" => {
                tab.delete();
                cx.notify();
            }
            "enter" => {
                tab.newline();
                cx.notify();
            }
            "tab" => {
                let spaces = " ".repeat(self.settings.tab_size);
                tab.insert_str(&spaces);
                cx.notify();
            }
            "left" => {
                tab.move_left(shift);
                cx.notify();
            }
            "right" => {
                tab.move_right(shift);
                cx.notify();
            }
            "up" => {
                tab.move_up(shift);
                cx.notify();
            }
            "down" => {
                tab.move_down(shift);
                cx.notify();
            }
            "home" => {
                tab.move_home(shift);
                cx.notify();
            }
            "end" => {
                tab.move_end(shift);
                cx.notify();
            }
            "pageup" => {
                tab.page_up(shift);
                cx.notify();
            }
            "pagedown" => {
                tab.page_down(shift);
                cx.notify();
            }
            _ => {
                if let Some(ch) = &ks.key_char {
                    tab.insert_str(ch);
                    cx.notify();
                }
            }
        }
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
            .justify_between()
            .window_control_area(WindowControlArea::Drag)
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
                    .id("tb-project-pill")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .max_w(px(260.0))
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
                            .text_size(px(13.0))
                            .text_color(rgba(t.fg))
                            .overflow_hidden()
                            .child(root_name),
                    )
                    .child(icon("plus", 13.0, rgba(t.fg_muted).into())),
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
                        icon_button("tb-settings", "settings", self.settings_open, 15.0).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.settings_open = !this.settings_open;
                                cx.notify();
                            }),
                        ),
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
        let body: AnyElement = match self.sidebar_mode {
            SidebarMode::Explorer => self.render_explorer(cx),
            SidebarMode::Search => self.render_search_panel(cx),
            SidebarMode::Scm => self.render_scm_panel(cx),
            SidebarMode::Debug => self.render_debug_panel(cx),
            SidebarMode::Extensions => self.render_extensions_panel(cx),
            SidebarMode::Outline => self.render_outline_panel(cx),
        };

        island()
            .w(px(self.sidebar_width))
            .h_full()
            .flex_shrink_0()
            .child(body)
            .into_any_element()
    }

    fn render_explorer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        self.rebuild_tree_with_cx(cx);

        let mut rows_ui = Vec::new();
        for row in &self.tree_rows {
            let path = row.path.clone();
            let path_del = row.path.clone();
            let path_ren = row.path.clone();
            let is_dir = row.is_dir;
            let expanded = row.expanded;
            let active = self
                .tabs
                .get(self.active_tab)
                .and_then(|t| t.path.as_ref())
                == Some(&path);
            let selected = self.selected_tree_path.as_ref() == Some(&path);
            let indent = (row.depth as f32) * 14.0 + 8.0;
            let (badge, badge_color) = file_icon_badge(&path);
            let git_badge = self.scm_status_map.get(&path).cloned();
            let name_for_ren = row.name.clone();

            let leading: AnyElement = if is_dir {
                icon(
                    if expanded { "chevron-down" } else { "chevron-right" },
                    13.0,
                    rgba(t.fg_muted).into(),
                )
                .into_any_element()
            } else {
                div()
                    .text_size(px(9.5))
                    .text_color(rgba(badge_color))
                    .w(px(16.0))
                    .child(badge)
                    .into_any_element()
            };

            rows_ui.push(
                div()
                    .id(SharedString::from(format!("tree-{}", path.display())))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pl(px(indent))
                    .pr(px(6.0))
                    .py(px(3.5))
                    .rounded(px(6.0))
                    .bg(if active || selected {
                        rgba(t.bg_active)
                    } else {
                        rgba(0x00000000)
                    })
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t.bg_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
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
                            this.open_file_at(&path, None, None, cx);
                        }
                    }))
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
                                    .child(row.name.clone()),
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
                                    .text_size(px(10.5))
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
                                                    "ren-{}",
                                                    path_ren.display()
                                                )))
                                                .p(px(2.0))
                                                .rounded(px(4.0))
                                                .hover(|s| s.bg(rgba(t.bg_island_elevated)))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.rename_target = Some(path_ren.clone());
                                                    this.rename_input.update(cx, |ti, cx| {
                                                        ti.set_text(name_for_ren.clone(), true, cx);
                                                    });
                                                    this.rename_input
                                                        .read(cx)
                                                        .focus_handle(cx)
                                                        .focus(window, cx);
                                                    cx.notify();
                                                }))
                                                .child(icon("pencil", 11.0, rgba(t.fg_dim).into())),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "del-{}",
                                                    path_del.display()
                                                )))
                                                .p(px(2.0))
                                                .rounded(px(4.0))
                                                .hover(|s| s.bg(rgba(t.danger_bg)))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_tree_entry(&path_del, cx);
                                                }))
                                                .child(icon("trash", 11.0, rgba(t.danger_fg).into())),
                                        )
                                        .into_any_element(),
                                )
                            } else {
                                None
                            }),
                    )
                    .into_any_element(),
            );
        }

        let empty_msg = if self.roots.is_empty() {
            Some(
                div()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(t.fg_muted))
                            .child("No folder opened."),
                    )
                    .child(
                        div()
                            .id("exp-open-btn")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(999.0))
                            .bg(rgba(t.bg_island_elevated))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .text_color(rgba(t.fg))
                            .text_size(px(12.5))
                            .text_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(|this, _, _, cx| this.prompt_open_folder(cx)))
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
                    .px(px(10.0))
                    .pt(px(10.0))
                    .pb(px(6.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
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
                        icon_button("exp-dotfiles", "eye-off", self.settings.hide_dotfiles, 14.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.hide_dotfiles = !this.settings.hide_dotfiles;
                                this.settings.save();
                                this.rebuild_tree_with_cx(cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(4.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(t.fg_muted))
                            .child("EXPLORER"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("exp-new-file", "plus", false, 13.0).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.new_entry_prompt = Some(false);
                                        this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("exp-new-dir", "folder", false, 13.0).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.new_entry_prompt = Some(true);
                                        this.new_entry_input.read(cx).focus_handle(cx).focus(window, cx);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("exp-refresh", "refresh", false, 13.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.rebuild_tree_with_cx(cx);
                                        this.refresh_scm();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("exp-collapse", "minus", false, 13.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.expanded_dirs.clear();
                                        if let Some(r) = this.roots.first().cloned() {
                                            this.expanded_dirs.insert(r);
                                        }
                                        this.rebuild_tree_with_cx(cx);
                                        cx.notify();
                                    }),
                                ),
                            ),
                    ),
            )
            .children(self.new_entry_prompt.map(|is_dir| {
                div()
                    .mx(px(8.0))
                    .my(px(4.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgba(t.bg_input))
                    .border_1()
                    .border_color(rgba(t.accent))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(t.accent))
                            .child(if is_dir { "New Folder (Enter):" } else { "New File (Enter):" }),
                    )
                    .child(self.new_entry_input.clone())
                    .into_any_element()
            }))
            .children(self.rename_target.as_ref().map(|_| {
                div()
                    .mx(px(8.0))
                    .my(px(4.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgba(t.bg_input))
                    .border_1()
                    .border_color(rgba(t.accent))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(t.accent))
                            .child("Rename (Enter):"),
                    )
                    .child(self.rename_input.clone())
                    .into_any_element()
            }))
            .child(
                div()
                    .id("explorer-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(4.0))
                    .py(px(4.0))
                    .overflow_y_scroll()
                    .children(empty_msg)
                    .children(rows_ui),
            )
            .into_any_element()
    }

    fn render_search_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let hits: Vec<AnyElement> = self
            .search_hits
            .iter()
            .enumerate()
            .map(|(idx, hit)| {
                let path = hit.path.clone();
                let line = hit.line;
                let col = hit.column;
                div()
                    .id(SharedString::from(format!("shit-{idx}")))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t.bg_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_file_at(&path, Some(line), Some(col), cx);
                    }))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(t.accent))
                            .child(format!("{}:{}:{}", hit.rel_path, hit.line, hit.column)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_muted))
                            .overflow_hidden()
                            .child(hit.preview.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .text_size(px(11.0))
                    .text_color(rgba(t.fg_muted))
                    .child("SEARCH"),
            )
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
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .child(self.search_input.clone()),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_input))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .child(self.search_replace_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("srch-case")
                                    .px(px(7.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(if self.search_match_case {
                                        rgba(t.accent_soft)
                                    } else {
                                        rgba(t.bg_input)
                                    })
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_match_case = !this.search_match_case;
                                        this.run_workspace_search(cx);
                                    }))
                                    .child("Aa"),
                            )
                            .child(
                                div()
                                    .id("srch-regex")
                                    .px(px(7.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .bg(if self.search_regex {
                                        rgba(t.accent_soft)
                                    } else {
                                        rgba(t.bg_input)
                                    })
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_regex = !this.search_regex;
                                        this.run_workspace_search(cx);
                                    }))
                                    .child(".*"),
                            )
                            .child(
                                div()
                                    .id("srch-go")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(rgba(t.accent))
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg_inverse))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_workspace_search(cx);
                                    }))
                                    .child("Find"),
                            )
                            .child(
                                div()
                                    .id("srch-rep")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(rgba(t.bg_island_elevated))
                                    .border_1()
                                    .border_color(rgba(t.border))
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_workspace_replace(cx);
                                    }))
                                    .child("Replace"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgba(t.fg_dim))
                            .child(format!("{} results", self.search_hits.len())),
                    ),
            )
            .child(
                div()
                    .id("search-hits-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(4.0))
                    .overflow_y_scroll()
                    .children(hits),
            )
            .into_any_element()
    }

    fn render_scm_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let rows: Vec<AnyElement> = self
            .scm_entries
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let rel = e.path.clone();
                let rel_diff = e.path.clone();
                let staged = e.staged;
                div()
                    .id(SharedString::from(format!("scm-{idx}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(4.0))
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
                                    .child(e.status.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgba(t.fg))
                                    .overflow_hidden()
                                    .child(e.path.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("scm-act-{idx}")))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(rgba(t.bg_island_elevated))
                            .text_size(px(11.0))
                            .text_color(rgba(t.fg_muted))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if staged {
                                    this.run_git(&["reset", "HEAD", "--", &rel], cx);
                                } else {
                                    this.run_git(&["add", "--", &rel], cx);
                                }
                            }))
                            .child(if staged { "-" } else { "+" }),
                    )
                    .into_any_element()
            })
            .collect();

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
                    .justify_between()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(t.fg_muted))
                            .child("SOURCE CONTROL"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("scm-refresh", "refresh", false, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_scm();
                                        cx.notify();
                                    })),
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
                    ),
            )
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
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .child(self.scm_commit_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("scm-commit")
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(CONTROL_RADIUS))
                                    .bg(rgba(t.accent))
                                    .text_color(rgba(t.fg_inverse))
                                    .text_size(px(12.0))
                                    .text_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let msg = this.scm_commit_input.read(cx).text().trim().to_string();
                                        if !msg.is_empty() {
                                            this.run_git(&["commit", "-m", &msg], cx);
                                            this.scm_commit_input.update(cx, |ti, cx| ti.set_text("", false, cx));
                                        }
                                    }))
                                    .child("Commit"),
                            )
                            .child(
                                div()
                                    .id("scm-pull")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(CONTROL_RADIUS))
                                    .bg(rgba(t.bg_island_elevated))
                                    .border_1()
                                    .border_color(rgba(t.border))
                                    .text_color(rgba(t.fg))
                                    .text_size(px(12.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_git(&["pull", "--ff-only"], cx);
                                    }))
                                    .child("Pull"),
                            )
                            .child(
                                div()
                                    .id("scm-push")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(CONTROL_RADIUS))
                                    .bg(rgba(t.bg_island_elevated))
                                    .border_1()
                                    .border_color(rgba(t.border))
                                    .text_color(rgba(t.fg))
                                    .text_size(px(12.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_git(&["push"], cx);
                                    }))
                                    .child("Push"),
                            ),
                    ),
            )
            .child(
                div()
                    .id("scm-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(4.0))
                    .overflow_y_scroll()
                    .children(if rows.is_empty() {
                        vec![div()
                            .p(px(12.0))
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_dim))
                            .child("Working tree clean.")
                            .into_any_element()]
                    } else {
                        rows
                    }),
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
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(rgba(t.fg_muted))
                            .child("RUN & DEBUG"),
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
                                        this.push_log(
                                            "debug",
                                            if this.debug.active {
                                                "Debug session started."
                                            } else {
                                                "Debug session stopped."
                                            },
                                        );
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
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .p(px(8.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_island_elevated))
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg))
                            .child(format!("Config: {}", self.debug.config)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(t.fg_muted))
                                    .child(format!("BREAKPOINTS ({})", self.debug.breakpoints.len())),
                            )
                            .children(if self.debug.breakpoints.is_empty() {
                                vec![div()
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg_dim))
                                    .child("None set")
                                    .into_any_element()]
                            } else {
                                self.debug
                                    .breakpoints
                                    .iter()
                                    .map(|(p, l)| {
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(rgba(t.fg))
                                            .child(format!("{}:{}", p.display(), l))
                                            .into_any_element()
                                    })
                                    .collect()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(t.fg_muted))
                                    .child("CALL STACK"),
                            )
                            .children(self.debug.call_stack.iter().map(|s| {
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgba(t.fg))
                                    .child(s.clone())
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(rgba(t.fg_muted))
                                    .child("LOCALS"),
                            )
                            .children(self.debug.locals.iter().map(|(k, v)| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .text_size(px(12.0))
                                    .child(div().text_color(rgba(t.accent)).child(format!("{k}:")))
                                    .child(div().text_color(rgba(t.fg)).child(v.clone()))
                            })),
                    ),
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
                    .border_1()
                    .border_color(rgba(t.border_subtle))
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
                                    .items_baseline()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(rgba(t.fg))
                                            .child(ext.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(rgba(t.fg_dim))
                                            .child(format!("v{}", ext.version)),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("ext-tog-{idx}")))
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(if ext.enabled {
                                        rgba(t.accent_soft)
                                    } else {
                                        rgba(t.bg_hover)
                                    })
                                    .text_size(px(11.0))
                                    .text_color(if ext.enabled {
                                        rgba(t.accent)
                                    } else {
                                        rgba(t.fg_muted)
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(e) = this.extensions.get_mut(idx) {
                                            e.enabled = !e.enabled;
                                        }
                                        cx.notify();
                                    }))
                                    .child(if ext.enabled { "Enabled" } else { "Disabled" }),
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
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .text_size(px(11.0))
                    .text_color(rgba(t.fg_muted))
                    .child("EXTENSIONS"),
            )
            .child(
                div()
                    .id("ext-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(8.0))
                    .overflow_y_scroll()
                    .children(items),
            )
            .into_any_element()
    }

    fn render_outline_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let symbols = if let Some(tab) = self.tabs.get(self.active_tab) {
            scan_outline(&tab.lines, &tab.language)
        } else {
            Vec::new()
        };

        let rows: Vec<AnyElement> = symbols
            .into_iter()
            .enumerate()
            .map(|(i, sym)| {
                let line = sym.line;
                div()
                    .id(SharedString::from(format!("sym-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(t.bg_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                            tab.jump_to(line, 1);
                        }
                        cx.notify();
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
                            .child(format!("L{line}")),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .text_size(px(11.0))
                    .text_color(rgba(t.fg_muted))
                    .child("OUTLINE"),
            )
            .child(
                div()
                    .id("outline-scroll")
                    .flex()
                    .flex_col()
                    .p(px(4.0))
                    .overflow_y_scroll()
                    .children(if rows.is_empty() {
                        vec![div()
                            .p(px(12.0))
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_dim))
                            .child("No symbols found in active buffer.")
                            .into_any_element()]
                    } else {
                        rows
                    }),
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
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_tab = idx;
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
                    .children(if tab.dirty {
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
            .unwrap_or_else(|| {
                active_tab
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| "Welcome".into())
            });
        let active_symbol = active_tab.and_then(active_enclosing_symbol);

        let is_md = active_tab.map(|t| t.language == "markdown").unwrap_or(false);
        let find_q = if self.find_open {
            self.find_input.read(cx).text().to_string()
        } else {
            String::new()
        };
        let match_count = active_tab
            .map(|t| t.find_matches(&find_q).len())
            .unwrap_or(0);

        let primary_body = self.render_tab_body(self.active_tab, &find_q, cx);
        let split_body = if self.split_open && self.tabs.len() > 1 {
            let sec_idx = if self.secondary_tab == self.active_tab {
                (self.active_tab + 1) % self.tabs.len()
            } else {
                self.secondary_tab
            };
            Some(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(5.0))
                            .border_b_1()
                            .border_color(rgba(t.border_subtle))
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_muted))
                            .child(format!("Split: {}", self.tabs[sec_idx].title)),
                    )
                    .child(self.render_tab_body(sec_idx, "", cx))
                    .into_any_element(),
            )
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
                                icon_button("tabs-new", "plus", false, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| this.new_untitled(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                icon_button(
                                    "tab-pin",
                                    "pin",
                                    active_tab.map(|t| t.pinned).unwrap_or(false),
                                    14.0,
                                )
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
            .child(
                div()
                    .px(px(12.0))
                    .pb(px(6.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg_muted))
                            .child(breadcrumb)
                            .children(active_symbol.map(|(name, kind, _)| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(div().text_color(rgba(t.fg_dim)).child("›"))
                                    .child(
                                        div()
                                            .px(px(4.0))
                                            .py(px(1.0))
                                            .rounded(px(3.0))
                                            .bg(rgba(t.accent_soft))
                                            .text_size(px(10.0))
                                            .text_color(rgba(t.accent))
                                            .child(kind),
                                    )
                                    .child(div().text_color(rgba(t.fg)).child(name))
                            })),
                    ),
            )
            .children(if self.find_open {
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(12.0))
                        .py(px(6.0))
                        .bg(rgba(t.bg_island_elevated))
                        .border_b_1()
                        .border_color(rgba(t.border_subtle))
                        .child(
                            div()
                                .w(px(180.0))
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
                                .child(format!("{match_count} matches")),
                        )
                        .child(
                            icon_button("find-prev", "chevron-left", false, 13.0).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let q = this.find_input.read(cx).text().to_string();
                                    if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                                        tab.jump_prev_match(&q);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            icon_button("find-next", "chevron-right", false, 13.0).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let q = this.find_input.read(cx).text().to_string();
                                    if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                                        tab.jump_next_match(&q);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            div()
                                .w(px(160.0))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgba(t.bg_input))
                                .child(self.replace_input.clone()),
                        )
                        .child(
                            div()
                                .id("find-rep-all")
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgba(t.accent))
                                .text_size(px(12.0))
                                .text_color(rgba(t.fg_inverse))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let f = this.find_input.read(cx).text().to_string();
                                    let r = this.replace_input.read(cx).text().to_string();
                                    if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                                        tab.replace_all(&f, &r);
                                    }
                                    cx.notify();
                                }))
                                .child("Replace All"),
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
                                    .w(px(5.0))
                                    .h_full()
                                    .bg(rgba(t.border_subtle))
                                    .cursor_ew_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, e: &MouseDownEvent, _, _| {
                                            let x: f32 = e.position.x.into();
                                            this.resizing =
                                                Some((ResizeTarget::SplitRatio, x, this.split_ratio));
                                        }),
                                    ),
                            )
                            .child(sb)
                            .into_any_element()
                    })),
            )
            .into_any_element()
    }

    fn render_tab_body(&self, idx: usize, find_q: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(tab) = self.tabs.get(idx) else {
            return div().flex_1().into_any_element();
        };
        match tab.kind {
            TabKind::Welcome => render_welcome_view(
                &self.history,
                cx,
                |this, cx| this.prompt_open_folder(cx),
                |this, cx| this.new_untitled(cx),
                |this, cx| {
                    this.palette_mode = Some(PaletteMode::Commands);
                    cx.notify();
                },
                |this, path, cx| this.open_folder_at(path, cx),
                |this, path, cx| this.open_file_at(&path, None, None, cx),
            ),
            TabKind::Text => render_text_editor(
                tab,
                &self.settings,
                find_q,
                cx,
                move |this, line_idx, cx| {
                    if let Some(t) = this.tabs.get_mut(idx) {
                        t.jump_to(line_idx + 1, 1);
                    }
                    cx.notify();
                },
                move |this, delta, cx| {
                    if let Some(t) = this.tabs.get_mut(idx) {
                        t.scroll_by(delta);
                    }
                    cx.notify();
                },
            ),
            TabKind::MarkdownPreview => render_markdown_preview(tab),
            TabKind::Hex => render_hex_view(tab),
            TabKind::Csv => render_csv_view(tab),
            TabKind::Diff => render_diff_view(tab),
            TabKind::Image => render_image_view(tab),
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
                        div()
                            .id(SharedString::from(format!("ttab-{}", term.id)))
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_terminal = idx;
                                cx.notify();
                            }))
                            .child(term.title.clone())
                            .children(if self.terminals.len() > 1 {
                                Some(
                                    div()
                                        .id(SharedString::from(format!("tclose-{}", term.id)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.terminals.len() > 1 {
                                                this.terminals.remove(idx);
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

                let term_lines: Vec<AnyElement> = self
                    .terminals
                    .get(self.active_terminal)
                    .map(|term| {
                        term.lines
                            .iter()
                            .map(|l| {
                                div()
                                    .text_size(px(12.5))
                                    .text_color(if l.starts_with("$ ") {
                                        rgba(t.accent)
                                    } else if l.starts_with("[err]") {
                                        rgba(t.danger_fg)
                                    } else {
                                        rgba(t.fg)
                                    })
                                    .child(l.clone())
                                    .into_any_element()
                            })
                            .collect()
                    })
                    .unwrap_or_default();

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
                    .child(
                        div()
                            .id("term-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .p(px(10.0))
                            .gap(px(2.0))
                            .overflow_y_scroll()
                            .children(term_lines),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(6.0))
                            .border_t_1()
                            .border_color(rgba(t.border_subtle))
                            .child(div().text_size(px(12.5)).text_color(rgba(t.accent)).child("$"))
                            .child(div().flex_1().child(self.terminal_input.clone())),
                    )
                    .into_any_element()
            }
            BottomTab::Problems => {
                let items: Vec<AnyElement> = self
                    .problems
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let path = p.path.clone();
                        let line = p.line;
                        let col = p.column;
                        div()
                            .id(SharedString::from(format!("prob-{i}")))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(4.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_file_at(&path, Some(line), Some(col), cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(match p.severity {
                                        ProblemSeverity::Error => rgba(t.danger_fg),
                                        ProblemSeverity::Warning => rgba(t.warn_fg),
                                    })
                                    .child(format!("{}:{}:{}", p.file_name, p.line, p.column)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(rgba(t.fg))
                                    .child(p.message.clone()),
                            )
                            .into_any_element()
                    })
                    .collect();

                div()
                    .id("prob-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .py(px(6.0))
                    .overflow_y_scroll()
                    .children(if items.is_empty() {
                        vec![div()
                            .p(px(12.0))
                            .text_size(px(12.5))
                            .text_color(rgba(t.fg_dim))
                            .child("No problems detected in open buffers.")
                            .into_any_element()]
                    } else {
                        items
                    })
                    .into_any_element()
            }
            BottomTab::Logs => {
                let items: Vec<AnyElement> = self
                    .logs
                    .iter()
                    .map(|l| {
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(8.0))
                            .px(px(10.0))
                            .py(px(2.0))
                            .text_size(px(12.0))
                            .child(div().text_color(rgba(t.fg_dim)).child(l.timestamp.clone()))
                            .child(div().text_color(rgba(t.accent)).child(format!("[{}]", l.source)))
                            .child(div().text_color(rgba(t.fg)).child(l.message.clone()))
                            .into_any_element()
                    })
                    .collect();

                div()
                    .id("logs-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .py(px(6.0))
                    .overflow_y_scroll()
                    .children(items)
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
                    .px(px(10.0))
                    .py(px(5.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(self.bottom_tab_btn("Terminal", BottomTab::Terminal, cx))
                            .child(self.bottom_tab_btn(
                                &format!("Problems ({})", self.problems.len()),
                                BottomTab::Problems,
                                cx,
                            ))
                            .child(self.bottom_tab_btn("Logs", BottomTab::Logs, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("bot-new-ps", "plus", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        let id = this.alloc_id();
                                        let cwd = this
                                            .roots
                                            .first()
                                            .cloned()
                                            .unwrap_or_else(|| PathBuf::from("."));
                                        this.terminals.push(TerminalSession::new(
                                            id,
                                            "powershell",
                                            cwd,
                                        ));
                                        this.active_terminal = this.terminals.len() - 1;
                                        this.bottom_tab = BottomTab::Terminal;
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("bot-clear", "trash", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        match this.bottom_tab {
                                            BottomTab::Terminal => {
                                                if let Some(term) =
                                                    this.terminals.get_mut(this.active_terminal)
                                                {
                                                    term.lines.clear();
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

    fn bottom_tab_btn(&self, label: &str, tab: BottomTab, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let active = self.bottom_tab == tab;
        div()
            .id(SharedString::from(format!("btab-{label}")))
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(if active {
                rgba(t.bg_active)
            } else {
                rgba(0x00000000)
            })
            .text_size(px(12.0))
            .text_color(if active { rgba(t.fg) } else { rgba(t.fg_muted) })
            .cursor_pointer()
            .hover(|s| s.bg(rgba(t.bg_hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.bottom_tab = tab;
                cx.notify();
            }))
            .child(label.to_string())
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
                                    .child(if is_user { "You" } else { "Morsel AI" }),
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
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon("sparkle", 14.0, rgba(t.accent).into()))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgba(t.fg_muted))
                                    .child(if self.ai_busy {
                                        "AI ASSISTANT (thinking...)"
                                    } else {
                                        "AI ASSISTANT"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                icon_button("ai-regen", "rotate-ccw", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| this.regenerate_last_ai(cx)),
                                ),
                            )
                            .child(
                                icon_button("ai-clear", "trash", false, 14.0).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.ai_messages.clear();
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                icon_button("ai-close", "x", false, 14.0).on_click(cx.listener(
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
                    .overflow_y_scroll()
                    .children(msgs),
            )
            .child(
                div()
                    .p(px(10.0))
                    .border_t_1()
                    .border_color(rgba(t.border_subtle))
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
                                    .id("ai-attach")
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(if self.ai_attach_active {
                                        rgba(t.accent_soft)
                                    } else {
                                        rgba(t.bg_input)
                                    })
                                    .text_size(px(11.0))
                                    .text_color(rgba(t.fg))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ai_attach_active = !this.ai_attach_active;
                                        cx.notify();
                                    }))
                                    .child(if self.ai_attach_active {
                                        "@ Active Buffer"
                                    } else {
                                        "No Attachment"
                                    }),
                            )
                            .child(
                                div()
                                    .id("ai-model-cycle")
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(rgba(t.bg_input))
                                    .text_size(px(11.0))
                                    .text_color(rgba(t.fg_muted))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.ai_model = match this.settings.ai_model.as_str() {
                                            "claude-sonnet-4" => "gpt-4o".into(),
                                            "gpt-4o" => "gemini-2.5-pro".into(),
                                            _ => "claude-sonnet-4".into(),
                                        };
                                        this.settings.save();
                                        cx.notify();
                                    }))
                                    .child(self.settings.ai_model.clone()),
                            ),
                    )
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
                            .border_1()
                            .border_color(rgba(t.border_subtle))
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
        let active = self.tabs.get(self.active_tab);
        let ln = active.map(|t| t.cursor_line + 1).unwrap_or(1);
        let col = active.map(|t| t.cursor_col + 1).unwrap_or(1);
        let sel_chars = active
            .and_then(|t| t.selected_text())
            .map(|s| s.chars().count())
            .unwrap_or(0);
        let eol = active.map(|t| t.eol.label()).unwrap_or("LF");
        let lang = active.map(|t| t.language.as_str()).unwrap_or("plaintext");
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
                                    .unwrap_or_else(|| "no-git".into()),
                            )
                            .children(if self.git_ahead > 0 || self.git_behind > 0 {
                                Some(format!(" ↑{} ↓{}", self.git_ahead, self.git_behind))
                            } else {
                                None
                            })
                            .children(if !self.scm_entries.is_empty() {
                                Some(format!(" ({})", self.scm_entries.len()))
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
                            .child(format!("{errors} err, {warns} warn")),
                    )
                    .child(
                        div()
                            .id("sb-term")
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
                                this.bottom_open = !this.bottom_open;
                                this.bottom_tab = BottomTab::Terminal;
                                cx.notify();
                            }))
                            .child(icon("terminal", 12.0, rgba(t.fg_muted).into()))
                            .child("Terminal"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .children(if sel_chars > 0 {
                        Some(format!("({sel_chars} chars)"))
                    } else {
                        None
                    })
                    .child(
                        div()
                            .id("sb-pos")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_palette(PaletteMode::GoToLine, window, cx);
                            }))
                            .child(format!("Ln {ln}, Col {col}")),
                    )
                    .child(
                        div()
                            .id("sb-tabsize")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.tab_size = if this.settings.tab_size == 4 { 2 } else { 4 };
                                this.settings.save();
                                cx.notify();
                            }))
                            .child(format!("Spaces: {}", self.settings.tab_size)),
                    )
                    .child("UTF-8")
                    .child(
                        div()
                            .id("sb-eol")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                                    tab.eol = if tab.eol == Eol::Lf { Eol::Crlf } else { Eol::Lf };
                                    tab.dirty = true;
                                }
                                cx.notify();
                            }))
                            .child(eol),
                    )
                    .child(
                        div()
                            .id("sb-lang")
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                                    let idx = PICKABLE_LANGUAGES
                                        .iter()
                                        .position(|&l| l == tab.language)
                                        .unwrap_or(0);
                                    let next = PICKABLE_LANGUAGES[(idx + 1) % PICKABLE_LANGUAGES.len()];
                                    tab.language = next.to_string();
                                }
                                cx.notify();
                            }))
                            .child(lang.to_string()),
                    )
                    .child(
                        div()
                            .id("sb-theme")
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(rgba(t.bg_island))
                            .cursor_pointer()
                            .hover(|s| s.text_color(rgba(t.fg)))
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_theme(cx)))
                            .child(self.settings.theme.label()),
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
        let q = self.palette_input.read(cx).text().to_lowercase();

        let items: Vec<AnyElement> = match mode {
            PaletteMode::Commands => PALETTE_COMMANDS
                .iter()
                .filter(|c| {
                    q.is_empty()
                        || c.title.to_lowercase().contains(&q)
                        || c.category.to_lowercase().contains(&q)
                })
                .take(14)
                .enumerate()
                .map(|(i, cmd)| {
                    let act = cmd.action;
                    div()
                        .id(SharedString::from(format!("pal-cmd-{i}")))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(7.0))
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgba(t.bg_hover)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.palette_mode = None;
                            act(this, window, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgba(t.accent))
                                        .child(cmd.category),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(rgba(t.fg))
                                        .child(cmd.title),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(rgba(t.fg_dim))
                                .child(cmd.shortcut),
                        )
                        .into_any_element()
                })
                .collect(),
            PaletteMode::GoToFile => {
                let files = collect_all_workspace_files(&self.roots, self.settings.hide_dotfiles);
                files
                    .into_iter()
                    .filter(|p| q.is_empty() || p.to_string_lossy().to_lowercase().contains(&q))
                    .take(15)
                    .enumerate()
                    .map(|(i, p)| {
                        let p_click = p.clone();
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        let full = p.to_string_lossy().to_string();
                        div()
                            .id(SharedString::from(format!("pal-file-{i}")))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(rgba(t.bg_hover)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.palette_mode = None;
                                this.open_file_at(&p_click, None, None, cx);
                            }))
                            .child(div().text_size(px(13.0)).text_color(rgba(t.fg)).child(name))
                            .child(div().text_size(px(11.5)).text_color(rgba(t.fg_dim)).child(full))
                            .into_any_element()
                    })
                    .collect()
            }
            PaletteMode::GoToLine => vec![div()
                .px(px(12.0))
                .py(px(8.0))
                .text_size(px(12.5))
                .text_color(rgba(t.fg_muted))
                .child("Enter a line number and press Enter to jump.")
                .into_any_element()],
        };

        div()
            .id("palette-overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000080))
            .flex()
            .justify_center()
            .pt(px(64.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.palette_mode = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("palette-card")
                    .w(px(560.0))
                    .max_h(px(420.0))
                    .p(px(10.0))
                    .rounded(px(12.0))
                    .bg(rgba(t.bg_island))
                    .border_1()
                    .border_color(rgba(t.border))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .on_click(|_, _, _| {})
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(CONTROL_RADIUS))
                            .bg(rgba(t.bg_input))
                            .border_1()
                            .border_color(rgba(t.accent))
                            .child(self.palette_input.clone()),
                    )
                    .child(
                        div()
                            .id("pal-list")
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .children(items),
                    ),
            )
            .into_any_element()
    }

    fn render_settings_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        let tab_btn = |label: &'static str, cat: SettingsCategory, cx: &mut Context<Self>| {
            let active = self.settings_tab == cat;
            div()
                .id(SharedString::from(format!("set-tab-{label}")))
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(if active { rgba(t.bg_active) } else { rgba(0x00000000) })
                .text_size(px(12.5))
                .text_color(if active { rgba(t.fg) } else { rgba(t.fg_muted) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_tab = cat;
                    cx.notify();
                }))
                .child(label)
        };

        let body: AnyElement = match self.settings_tab {
            SettingsCategory::Appearance => div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgba(t.fg))
                        .child("Color Theme"),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .children(ThemeKind::ALL.into_iter().map(|kind| {
                            let active = self.settings.theme == kind;
                            div()
                                .id(SharedString::from(format!("thm-{}", kind.label())))
                                .px(px(14.0))
                                .py(px(8.0))
                                .rounded(px(CONTROL_RADIUS))
                                .bg(if active {
                                    rgba(t.accent)
                                } else {
                                    rgba(t.bg_island_elevated)
                                })
                                .border_1()
                                .border_color(rgba(t.border))
                                .text_size(px(12.5))
                                .text_color(if active {
                                    rgba(t.fg_inverse)
                                } else {
                                    rgba(t.fg)
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_theme_kind(kind, cx);
                                }))
                                .child(kind.label())
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .p(px(10.0))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgba(t.bg_island_elevated))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgba(t.fg))
                                .child(format!("Editor Font Size: {:.1}px", self.settings.font_size)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(
                                    icon_button("font-dec", "minus", false, 13.0).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.font_size =
                                                (this.settings.font_size - 1.0).max(10.0);
                                            this.settings.save();
                                            cx.notify();
                                        }),
                                    ),
                                )
                                .child(
                                    icon_button("font-inc", "plus", false, 13.0).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.font_size =
                                                (this.settings.font_size + 1.0).min(24.0);
                                            this.settings.save();
                                            cx.notify();
                                        }),
                                    ),
                                ),
                        ),
                )
                .into_any_element(),
            SettingsCategory::Editor => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(self.setting_toggle_row("Word Wrap", self.settings.word_wrap, cx, |this| {
                    this.settings.word_wrap = !this.settings.word_wrap;
                }))
                .child(self.setting_toggle_row("Minimap", self.settings.minimap, cx, |this| {
                    this.settings.minimap = !this.settings.minimap;
                }))
                .child(self.setting_toggle_row(
                    "Relative Line Numbers",
                    self.settings.relative_line_numbers,
                    cx,
                    |this| {
                        this.settings.relative_line_numbers = !this.settings.relative_line_numbers;
                    },
                ))
                .child(self.setting_toggle_row("Auto Save", self.settings.auto_save, cx, |this| {
                    this.settings.auto_save = !this.settings.auto_save;
                }))
                .into_any_element(),
            SettingsCategory::Ai => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(rgba(t.fg_muted))
                        .child("OpenAI-compatible API Key (optional — local mode works without one)"),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgba(t.bg_input))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .child(self.ai_key_input.clone()),
                )
                .into_any_element(),
        };

        div()
            .id("settings-overlay")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000080))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.settings_open = false;
                cx.notify();
            }))
            .child(
                div()
                    .id("settings-card")
                    .w(px(580.0))
                    .p(px(16.0))
                    .rounded(px(12.0))
                    .bg(rgba(t.bg_island))
                    .border_1()
                    .border_color(rgba(t.border))
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_click(|_, _, _| {})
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
                                    .gap(px(6.0))
                                    .child(tab_btn("Appearance", SettingsCategory::Appearance, cx))
                                    .child(tab_btn("Editor", SettingsCategory::Editor, cx))
                                    .child(tab_btn("AI", SettingsCategory::Ai, cx)),
                            )
                            .child(
                                icon_button("set-close", "x", false, 14.0).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.settings_open = false;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(body),
            )
            .into_any_element()
    }

    fn setting_toggle_row(
        &self,
        label: &'static str,
        value: bool,
        cx: &mut Context<Self>,
        toggle: fn(&mut Self),
    ) -> AnyElement {
        let t = theme();
        div()
            .id(SharedString::from(format!("set-row-{label}")))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .p(px(10.0))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgba(t.bg_island_elevated))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                toggle(this);
                this.settings.save();
                cx.notify();
            }))
            .child(div().text_size(px(13.0)).text_color(rgba(t.fg)).child(label))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .bg(if value { rgba(t.accent) } else { rgba(t.bg_hover) })
                    .text_size(px(11.5))
                    .text_color(if value { rgba(t.fg_inverse) } else { rgba(t.fg_muted) })
                    .child(if value { "On" } else { "Off" }),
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
                    .w(px(520.0))
                    .max_h(px(480.0))
                    .p(px(16.0))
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
                                    .text_size(px(14.0))
                                    .text_color(rgba(t.fg))
                                    .child("Keyboard Shortcuts"),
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

    fn render_notifications_popover(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = theme();
        div()
            .id("notif-popover")
            .absolute()
            .right(px(12.0))
            .bottom(px(34.0))
            .w(px(320.0))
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
                        div()
                            .id("notif-clear")
                            .text_size(px(11.5))
                            .text_color(rgba(t.accent))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.notifications.clear();
                                cx.notify();
                            }))
                            .child("Clear All"),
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
            .bg(rgba(t.bg_root))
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
            .on_key_down(cx.listener(Self::on_editor_key_down))
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .on_action(cx.listener(|this, _: &OpenFolder, _, cx| this.prompt_open_folder(cx)))
            .on_action(cx.listener(|this, _: &NewFile, _, cx| this.new_untitled(cx)))
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.save_active(cx)))
            .on_action(cx.listener(|this, _: &SaveAll, _, cx| this.save_all(cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_active_tab(cx)))
            .on_action(cx.listener(|this, _: &CloseOtherTabs, _, cx| this.close_other_tabs(cx)))
            .on_action(cx.listener(|this, _: &CloseAllTabs, _, cx| this.close_all_tabs(cx)))
            .on_action(cx.listener(|this, _: &PinTab, _, cx| this.toggle_pin_active(cx)))
            .on_action(cx.listener(|this, _: &ReopenClosedTab, _, cx| this.reopen_closed(cx)))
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
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.settings_open = !this.settings_open;
                cx.notify();
            }))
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
            .on_action(cx.listener(|this, _: &CycleTheme, _, cx| this.cycle_theme(cx)))
            .on_action(cx.listener(|this, _: &ToggleWordWrap, _, cx| {
                this.settings.word_wrap = !this.settings.word_wrap;
                this.settings.save();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleComment, _, cx| this.toggle_comment_active(cx)))
            .on_action(cx.listener(|this, _: &FormatDocument, _, cx| this.format_active(cx)))
            .on_action(cx.listener(|this, _: &MoveLineUp, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.move_line_up();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &MoveLineDown, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.move_line_down();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &CopyLineDown, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.copy_line_down();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &FindNext, _, cx| {
                let q = this.find_input.read(cx).text().to_string();
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.jump_next_match(&q);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &FindPrev, _, cx| {
                let q = this.find_input.read(cx).text().to_string();
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.jump_prev_match(&q);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Undo, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.undo();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Redo, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.redo();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    tab.select_all();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| {
                if let Some(tab) = this.tabs.get(this.active_tab) {
                    let text = tab.selected_text().unwrap_or_else(|| tab.text_value());
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                    if let Some(text) = tab.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        tab.delete_selection();
                    }
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| {
                if let Some(item) = cx.read_from_clipboard() {
                    if let Some(text) = item.text() {
                        if let Some(tab) = this.tabs.get_mut(this.active_tab) {
                            tab.insert_str(&text);
                        }
                    }
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &EscapeAction, _, cx| {
                this.palette_mode = None;
                this.settings_open = false;
                this.shortcuts_open = false;
                this.notifications_open = false;
                this.new_entry_prompt = None;
                this.rename_target = None;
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
            .children(if self.settings_open {
                Some(self.render_settings_modal(cx))
            } else {
                None
            })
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
    }
}
