//! Core workspace, settings, file tree, and application state for Morsel.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use gpui::{App, Entity, Global, WindowBackgroundAppearance};
use serde::{Deserialize, Serialize};

use crate::style::{set_theme, ThemeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackdropMode {
    Acrylic,
    Mica,
    MicaAlt,
    Off,
}

impl Default for BackdropMode {
    fn default() -> Self {
        Self::Acrylic
    }
}

impl BackdropMode {
    pub const ALL: [BackdropMode; 4] = [
        BackdropMode::Acrylic,
        BackdropMode::Mica,
        BackdropMode::MicaAlt,
        BackdropMode::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Acrylic => "Acrylic",
            Self::Mica => "Mica",
            Self::MicaAlt => "Mica Alt",
            Self::Off => "Off",
        }
    }

    pub fn to_gpui(self) -> WindowBackgroundAppearance {
        match self {
            Self::Acrylic => WindowBackgroundAppearance::Blurred,
            Self::Mica => WindowBackgroundAppearance::MicaBackdrop,
            Self::MicaAlt => WindowBackgroundAppearance::MicaAltBackdrop,
            Self::Off => WindowBackgroundAppearance::Opaque,
        }
    }
}

pub struct SettingsStore {
    pub settings: AppSettings,
}

impl SettingsStore {
    pub fn load() -> Self {
        let settings = AppSettings::load();
        set_theme(settings.theme);
        Self { settings }
    }

    pub fn update(&mut self, f: impl FnOnce(&mut AppSettings)) {
        f(&mut self.settings);
        set_theme(self.settings.theme);
        self.settings.save();
    }
}

#[derive(Clone)]
pub struct GlobalSettings(pub Entity<SettingsStore>);

impl Global for GlobalSettings {}

pub fn global_settings(cx: &App) -> AppSettings {
    cx.global::<GlobalSettings>().0.read(cx).settings.clone()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarMode {
    Explorer,
    Search,
    Scm,
    Debug,
    Extensions,
    Outline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomTab {
    Terminal,
    Problems,
    Logs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCategory {
    Appearance,
    Editor,
    Ai,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteMode {
    Commands,
    GoToFile,
    GoToLine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeTarget {
    Sidebar,
    AiPanel,
    BottomPanel,
    SplitRatio,
}

pub const PICKABLE_LANGUAGES: &[&str] = &[
    "plaintext",
    "rust",
    "typescript",
    "typescriptreact",
    "javascript",
    "javascriptreact",
    "python",
    "json",
    "toml",
    "markdown",
    "css",
    "html",
    "csv",
    "tsv",
    "shell",
    "yaml",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemeKind,
    pub backdrop: BackdropMode,
    pub font_size: f32,
    pub tab_size: usize,
    pub word_wrap: bool,
    pub relative_line_numbers: bool,
    pub minimap: bool,
    pub auto_save: bool,
    pub hide_dotfiles: bool,
    pub ai_model: String,
    pub ai_base_url: String,
    pub ai_api_key: String,
    pub ai_system_prompt: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            backdrop: BackdropMode::Acrylic,
            font_size: 13.5,
            tab_size: 4,
            word_wrap: false,
            relative_line_numbers: false,
            minimap: true,
            auto_save: false,
            hide_dotfiles: false,
            ai_model: "claude-sonnet-4".to_string(),
            ai_base_url: "https://api.openai.com/v1".to_string(),
            ai_api_key: String::new(),
            ai_system_prompt: "You are Morsel AI, a concise coding assistant.".to_string(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".morsel-gpui")
}

impl AppSettings {
    pub fn load() -> Self {
        let path = config_dir().join("settings.json");
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<Self>(&raw) {
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(dir.join("settings.json"), json);
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentHistory {
    pub folders: Vec<String>,
    pub files: Vec<String>,
    pub recent_commands: Vec<String>,
}

impl RecentHistory {
    pub fn load() -> Self {
        let path = config_dir().join("history.json");
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(parsed) = serde_json::from_str::<Self>(&raw) {
                return parsed;
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(dir.join("history.json"), json);
        }
    }

    pub fn push_folder(&mut self, path: &Path) {
        let s = path.to_string_lossy().to_string();
        self.folders.retain(|p| p != &s);
        self.folders.insert(0, s);
        self.folders.truncate(10);
        self.save();
    }

    pub fn push_file(&mut self, path: &Path) {
        let s = path.to_string_lossy().to_string();
        self.files.retain(|p| p != &s);
        self.files.insert(0, s);
        self.files.truncate(15);
        self.save();
    }

    pub fn push_command(&mut self, title: &str) {
        let s = title.to_string();
        self.recent_commands.retain(|c| c != &s);
        self.recent_commands.insert(0, s);
        self.recent_commands.truncate(8);
        self.save();
    }
}

pub fn fuzzy_match(text: &str, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let t = text.to_lowercase();
    if t.contains(&q) {
        return true;
    }
    let mut t_chars = t.chars();
    for qc in q.chars().filter(|c| !c.is_whitespace()) {
        if !t_chars.any(|tc| tc == qc) {
            return false;
        }
    }
    true
}

#[derive(Clone, Debug)]
pub struct TreeRow {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub path: PathBuf,
    pub rel_path: String,
    pub line: usize,
    pub column: usize,
    pub preview: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProblemSeverity {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct ProblemItem {
    pub path: PathBuf,
    pub file_name: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
    pub severity: ProblemSeverity,
}

#[derive(Clone, Debug)]
pub struct NotificationItem {
    pub id: u64,
    pub title: String,
    pub detail: String,
    pub unread: bool,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub timestamp: String,
    pub source: String,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct ScmEntry {
    pub path: String,
    pub status: String,
    pub staged: bool,
}

#[derive(Clone, Debug)]
pub struct ExtensionEntry {
    pub name: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
}

pub fn default_extensions() -> Vec<ExtensionEntry> {
    vec![
        ExtensionEntry {
            name: "Rust Essentials".into(),
            version: "1.0.0".into(),
            description: "Syntax tokens, outline symbols, and Cargo problem scanning.".into(),
            enabled: true,
        },
        ExtensionEntry {
            name: "TypeScript & TSX".into(),
            version: "1.2.0".into(),
            description: "Token highlighting and symbol outline for TS/JS/JSX/TSX.".into(),
            enabled: true,
        },
        ExtensionEntry {
            name: "Gruvbox & Catppuccin".into(),
            version: "2.0.0".into(),
            description: "Built-in palette themes for Morsel island chrome.".into(),
            enabled: true,
        },
        ExtensionEntry {
            name: "Data & Binary Viewers".into(),
            version: "1.1.0".into(),
            description: "Tabular CSV/TSV viewer and interactive Hex inspector.".into(),
            enabled: true,
        },
    ]
}

const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".next",
    "vendor",
    "__pycache__",
];

pub fn build_tree_rows(
    roots: &[PathBuf],
    expanded: &HashSet<PathBuf>,
    filter: &str,
    hide_dotfiles: bool,
) -> Vec<TreeRow> {
    let mut rows = Vec::new();
    let q = filter.trim().to_lowercase();
    for root in roots {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| root.to_string_lossy().to_string());
        let is_exp = expanded.contains(root) || !q.is_empty();
        rows.push(TreeRow {
            path: root.clone(),
            name,
            is_dir: true,
            depth: 0,
            expanded: is_exp,
        });
        if is_exp {
            collect_dir(root, 1, expanded, &q, hide_dotfiles, &mut rows, 0);
        }
    }
    rows
}

fn collect_dir(
    dir: &Path,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    filter: &str,
    hide_dotfiles: bool,
    out: &mut Vec<TreeRow>,
    count_guard: usize,
) {
    if depth > 8 || out.len() > 2500 || count_guard > 2500 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if hide_dotfiles && name.starts_with('.') {
            continue;
        }
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            if IGNORED_DIRS.contains(&name.as_str()) {
                continue;
            }
            dirs.push((name, path));
        } else {
            files.push((name, path));
        }
    }
    dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    for (name, path) in dirs {
        let is_exp = expanded.contains(&path) || !filter.is_empty();
        if filter.is_empty() || name.to_lowercase().contains(filter) {
            out.push(TreeRow {
                path: path.clone(),
                name,
                is_dir: true,
                depth,
                expanded: is_exp,
            });
            if is_exp {
                collect_dir(&path, depth + 1, expanded, filter, hide_dotfiles, out, out.len());
            }
        } else if !filter.is_empty() {
            let before = out.len();
            collect_dir(&path, depth + 1, expanded, filter, hide_dotfiles, out, out.len());
            if out.len() > before {
                out.insert(
                    before,
                    TreeRow {
                        path: path.clone(),
                        name,
                        is_dir: true,
                        depth,
                        expanded: true,
                    },
                );
            }
        }
    }

    for (name, path) in files {
        if filter.is_empty() || name.to_lowercase().contains(filter) {
            out.push(TreeRow {
                path,
                name,
                is_dir: false,
                depth,
                expanded: false,
            });
        }
    }
}

pub fn collect_all_workspace_files(roots: &[PathBuf], hide_dotfiles: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        collect_files_rec(root, 0, hide_dotfiles, &mut out);
    }
    out
}

fn collect_files_rec(dir: &Path, depth: usize, hide_dotfiles: bool, out: &mut Vec<PathBuf>) {
    if depth > 8 || out.len() >= 3000 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if hide_dotfiles && name.starts_with('.') {
            continue;
        }
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            if !IGNORED_DIRS.contains(&name.as_str()) {
                collect_files_rec(&path, depth + 1, hide_dotfiles, out);
            }
        } else {
            out.push(path);
        }
    }
}

pub fn search_workspace(
    roots: &[PathBuf],
    query: &str,
    match_case: bool,
    use_regex: bool,
    hide_dotfiles: bool,
) -> Vec<SearchHit> {
    if query.is_empty() {
        return Vec::new();
    }
    let compiled_regex = if use_regex {
        let pattern = if match_case {
            query.to_string()
        } else {
            format!("(?i){query}")
        };
        regex::Regex::new(&pattern).ok()
    } else {
        None
    };
    if use_regex && compiled_regex.is_none() {
        return Vec::new();
    }

    let needle_lower = query.to_lowercase();
    let files = collect_all_workspace_files(roots, hide_dotfiles);
    let mut hits = Vec::new();

    for path in files {
        if hits.len() >= 300 {
            break;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.len() > 512 * 1024 {
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        let rel_path = roots
            .iter()
            .find_map(|r| path.strip_prefix(r).ok())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        for (idx, line) in content.lines().enumerate() {
            let matched_col = if let Some(re) = &compiled_regex {
                re.find(line).map(|m| m.start() + 1)
            } else if match_case {
                line.find(query).map(|i| i + 1)
            } else {
                line.to_lowercase().find(&needle_lower).map(|i| i + 1)
            };
            if let Some(col) = matched_col {
                hits.push(SearchHit {
                    path: path.clone(),
                    rel_path: rel_path.clone(),
                    line: idx + 1,
                    column: col,
                    preview: line.trim().chars().take(120).collect(),
                });
                if hits.len() >= 300 {
                    break;
                }
            }
        }
    }
    hits
}

pub fn git_branch_and_status(root: &Path) -> (Option<String>, i32, i32, Vec<ScmEntry>) {
    let mut cmd = std::process::Command::new("git");
    cmd.args(["status", "--porcelain=v1", "-b"]).current_dir(root);
    let Ok(output) = cmd.output() else {
        return (None, 0, 0, Vec::new());
    };
    if !output.status.success() {
        return (None, 0, 0, Vec::new());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut branch = None;
    let mut ahead = 0;
    let mut behind = 0;
    let mut entries = Vec::new();

    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let b_part = rest.split("...").next().unwrap_or(rest);
            let b_clean = b_part.split(" [").next().unwrap_or(b_part).trim();
            if !b_clean.is_empty() && b_clean != "HEAD (no branch)" {
                branch = Some(b_clean.to_string());
            } else {
                branch = Some("HEAD".to_string());
            }
            if let Some(bracket) = rest.split('[').nth(1) {
                for tok in bracket.trim_end_matches(']').split(',') {
                    let tok = tok.trim();
                    if let Some(n) = tok.strip_prefix("ahead ") {
                        ahead = n.trim().parse().unwrap_or(0);
                    } else if let Some(n) = tok.strip_prefix("behind ") {
                        behind = n.trim().parse().unwrap_or(0);
                    }
                }
            }
        } else if line.len() >= 4 {
            let x = line.chars().next().unwrap_or(' ');
            let y = line.chars().nth(1).unwrap_or(' ');
            let path = line[3..].trim().trim_matches('"').to_string();
            if x != ' ' && x != '?' {
                entries.push(ScmEntry {
                    path: path.clone(),
                    status: x.to_string(),
                    staged: true,
                });
            }
            if y != ' ' || x == '?' {
                entries.push(ScmEntry {
                    path,
                    status: if x == '?' { "U".into() } else { y.to_string() },
                    staged: false,
                });
            }
        }
    }
    (branch, ahead, behind, entries)
}

pub fn now_hms() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    format!("{h:02}:{m:02}:{s:02}")
}

pub fn language_from_path(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "typescriptreact",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascriptreact",
        "py" => "python",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        "md" | "mdx" => "markdown",
        "css" | "scss" => "css",
        "html" | "htm" => "html",
        "csv" => "csv",
        "tsv" => "tsv",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => "image",
        "sh" | "bash" | "zsh" | "ps1" => "shell",
        "yml" | "yaml" => "yaml",
        _ => "plaintext",
    }
}

pub fn file_icon_badge(path: &Path) -> (&'static str, u32) {
    match language_from_path(path) {
        "rust" => ("RS", 0xf97316ff),
        "typescript" | "typescriptreact" => ("TS", 0x3b82f6ff),
        "javascript" | "javascriptreact" => ("JS", 0xeab308ff),
        "python" => ("PY", 0x22c55eff),
        "json" => ("{}", 0xa855f7ff),
        "toml" | "yaml" => ("CF", 0xec4899ff),
        "markdown" => ("MD", 0x38bdf8ff),
        "css" => ("CS", 0x60a5faff),
        "html" => ("HT", 0xf43f5eff),
        "csv" | "tsv" => ("TB", 0x10b981ff),
        "image" => ("IM", 0xc084fcff),
        _ => ("TX", 0x8a8a8aff),
    }
}

#[derive(Clone, Debug)]
pub struct OutlineSymbol {
    pub name: String,
    pub kind: &'static str,
    pub line: usize,
}

pub fn scan_outline(lines: &[String], lang: &str) -> Vec<OutlineSymbol> {
    let mut syms = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if lang == "markdown" {
            if let Some(rest) = trimmed.strip_prefix("# ") {
                syms.push(OutlineSymbol { name: rest.trim().to_string(), kind: "H1", line: idx + 1 });
            } else if let Some(rest) = trimmed.strip_prefix("## ") {
                syms.push(OutlineSymbol { name: rest.trim().to_string(), kind: "H2", line: idx + 1 });
            } else if let Some(rest) = trimmed.strip_prefix("### ") {
                syms.push(OutlineSymbol { name: rest.trim().to_string(), kind: "H3", line: idx + 1 });
            }
            continue;
        }
        for (prefix, kind) in [
            ("pub fn ", "fn"),
            ("fn ", "fn"),
            ("pub async fn ", "fn"),
            ("async fn ", "fn"),
            ("pub struct ", "struct"),
            ("struct ", "struct"),
            ("pub enum ", "enum"),
            ("enum ", "enum"),
            ("impl ", "impl"),
            ("export function ", "fn"),
            ("export async function ", "fn"),
            ("function ", "fn"),
            ("export class ", "class"),
            ("class ", "class"),
            ("export interface ", "iface"),
            ("interface ", "iface"),
            ("export type ", "type"),
            ("def ", "fn"),
        ] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':')
                    .collect();
                if !name.is_empty() {
                    syms.push(OutlineSymbol { name, kind, line: idx + 1 });
                }
                break;
            }
        }
    }
    syms
}

pub fn scan_problems_for_file(path: &Path, lines: &[String]) -> Vec<ProblemItem> {
    let mut items = Vec::new();
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    for (idx, line) in lines.iter().enumerate() {
        let upper = line.to_uppercase();
        if let Some(col) = upper.find("FIXME") {
            items.push(ProblemItem {
                path: path.to_path_buf(),
                file_name: file_name.clone(),
                line: idx + 1,
                column: col + 1,
                message: line.trim().chars().take(100).collect(),
                severity: ProblemSeverity::Error,
            });
        } else if let Some(col) = upper.find("TODO") {
            items.push(ProblemItem {
                path: path.to_path_buf(),
                file_name: file_name.clone(),
                line: idx + 1,
                column: col + 1,
                message: line.trim().chars().take(100).collect(),
                severity: ProblemSeverity::Warning,
            });
        }
    }
    items
}

pub fn git_status_map(root: &Path, entries: &[ScmEntry]) -> HashMap<PathBuf, String> {
    let mut map = HashMap::new();
    for e in entries {
        map.insert(root.join(&e.path), e.status.clone());
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_and_problems_scan() {
        let lines = vec![
            "pub fn alpha() {".to_string(),
            "    // TODO: clean up".to_string(),
            "    // FIXME: edge case".to_string(),
            "}".to_string(),
        ];
        let syms = scan_outline(&lines, "rust");
        assert_eq!(syms.len(), 1);
        assert_eq!(syms[0].name, "alpha");

        let probs = scan_problems_for_file(Path::new("src/main.rs"), &lines);
        assert_eq!(probs.len(), 2);
        assert_eq!(probs[0].severity, ProblemSeverity::Warning);
        assert_eq!(probs[1].severity, ProblemSeverity::Error);
    }

    #[test]
    fn language_detection() {
        assert_eq!(language_from_path(Path::new("a.rs")), "rust");
        assert_eq!(language_from_path(Path::new("b.tsx")), "typescriptreact");
        assert_eq!(language_from_path(Path::new("c.csv")), "csv");
        assert_eq!(language_from_path(Path::new("d.png")), "image");
    }
}
