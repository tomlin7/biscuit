//! Editor buffer, syntax highlighting, and specialized viewers (Welcome, Markdown, Hex, CSV, Diff, Image).

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{
    div, img, prelude::*, px, rgba, AnyElement, App, Entity, IntoElement, ScrollWheelEvent,
    SharedString,
};

use crate::code_editor::CodeEditor;
use crate::state::{language_from_path, scan_outline, AppSettings, RecentHistory};
use crate::style::{icon, theme, CONTROL_RADIUS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabKind {
    Welcome,
    Text,
    MarkdownPreview,
    Hex,
    Csv,
    Image,
    Diff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eol {
    Lf,
    Crlf,
}

impl Eol {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::Crlf => "CRLF",
        }
    }

    pub fn sep(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::Crlf => "\r\n",
        }
    }
}

#[derive(Clone, Debug)]
pub struct EditorTab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub kind: TabKind,
    pub language: String,
    pub lines: Vec<String>,
    pub raw_bytes: Vec<u8>,
    pub diff_lines: Vec<String>,
    pub dirty: bool,
    pub pinned: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub selection_anchor: Option<(usize, usize)>,
    pub scroll_line: usize,
    pub eol: Eol,
    pub undo_stack: Vec<(Vec<String>, usize, usize)>,
    pub redo_stack: Vec<(Vec<String>, usize, usize)>,
    pub code_editor: Option<Entity<CodeEditor>>,
}

impl EditorTab {
    pub fn welcome(id: u64) -> Self {
        Self {
            id,
            path: None,
            title: "Welcome".into(),
            kind: TabKind::Welcome,
            language: "plaintext".into(),
            lines: Vec::new(),
            raw_bytes: Vec::new(),
            diff_lines: Vec::new(),
            dirty: false,
            pinned: false,
            cursor_line: 0,
            cursor_col: 0,
            selection_anchor: None,
            scroll_line: 0,
            eol: Eol::Lf,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            code_editor: None,
        }
    }

    pub fn untitled(id: u64, index: usize) -> Self {
        Self {
            id,
            path: None,
            title: format!("Untitled-{index}"),
            kind: TabKind::Text,
            language: "plaintext".into(),
            lines: vec![String::new()],
            raw_bytes: Vec::new(),
            diff_lines: Vec::new(),
            dirty: false,
            pinned: false,
            cursor_line: 0,
            cursor_col: 0,
            selection_anchor: None,
            scroll_line: 0,
            eol: Eol::Lf,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            code_editor: None,
        }
    }

    pub fn from_file(id: u64, path: &Path) -> Result<Self, String> {
        let lang = language_from_path(path).to_string();
        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        if lang == "image" {
            let bytes = fs::read(path).map_err(|e| e.to_string())?;
            return Ok(Self {
                id,
                path: Some(path.to_path_buf()),
                title,
                kind: TabKind::Image,
                language: lang,
                lines: Vec::new(),
                raw_bytes: bytes,
                diff_lines: Vec::new(),
                dirty: false,
                pinned: false,
                cursor_line: 0,
                cursor_col: 0,
                selection_anchor: None,
                scroll_line: 0,
                eol: Eol::Lf,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
                code_editor: None,
            });
        }

        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let text_res = String::from_utf8(bytes.clone());
        let Ok(text) = text_res else {
            // Binary file -> open in Hex viewer
            return Ok(Self {
                id,
                path: Some(path.to_path_buf()),
                title,
                kind: TabKind::Hex,
                language: "hex".into(),
                lines: Vec::new(),
                raw_bytes: bytes,
                diff_lines: Vec::new(),
                dirty: false,
                pinned: false,
                cursor_line: 0,
                cursor_col: 0,
                selection_anchor: None,
                scroll_line: 0,
                eol: Eol::Lf,
                undo_stack: Vec::new(),
                redo_stack: Vec::new(),
                code_editor: None,
            });
        };

        let eol = if text.contains("\r\n") {
            Eol::Crlf
        } else {
            Eol::Lf
        };
        let mut lines: Vec<String> = text
            .replace("\r\n", "\n")
            .split('\n')
            .map(|s| s.to_string())
            .collect();
        if lines.is_empty() {
            lines.push(String::new());
        }

        let kind = if lang == "csv" || lang == "tsv" {
            TabKind::Csv
        } else {
            TabKind::Text
        };

        Ok(Self {
            id,
            path: Some(path.to_path_buf()),
            title,
            kind,
            language: lang,
            lines,
            raw_bytes: bytes,
            diff_lines: Vec::new(),
            dirty: false,
            pinned: false,
            cursor_line: 0,
            cursor_col: 0,
            selection_anchor: None,
            scroll_line: 0,
            eol,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            code_editor: None,
        })
    }

    pub fn diff(id: u64, title: String, diff_lines: Vec<String>) -> Self {
        Self {
            id,
            path: None,
            title,
            kind: TabKind::Diff,
            language: "diff".into(),
            lines: Vec::new(),
            raw_bytes: Vec::new(),
            diff_lines,
            dirty: false,
            pinned: false,
            cursor_line: 0,
            cursor_col: 0,
            selection_anchor: None,
            scroll_line: 0,
            eol: Eol::Lf,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            code_editor: None,
        }
    }

    pub fn ensure_code_editor(&mut self, cx: &mut App) -> Entity<CodeEditor> {
        if let Some(ed) = &self.code_editor {
            return ed.clone();
        }
        let path = self.path.clone();
        let lang = self.language.clone();
        let eol = self.eol;
        let lines = self.lines.clone();
        let ed = cx.new(|cx| CodeEditor::new(path, lang, eol, lines, cx));
        self.code_editor = Some(ed.clone());
        ed
    }

    pub fn text_value(&self) -> String {
        self.lines.join(self.eol.sep())
    }

    fn push_undo(&mut self) {
        self.undo_stack
            .push((self.lines.clone(), self.cursor_line, self.cursor_col));
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn selection_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let anchor = self.selection_anchor?;
        let cursor = (self.cursor_line, self.cursor_col);
        if anchor == cursor {
            None
        } else if anchor < cursor {
            Some((anchor, cursor))
        } else {
            Some((cursor, anchor))
        }
    }

    pub fn select_all(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        self.selection_anchor = Some((0, 0));
        self.cursor_line = self.lines.len() - 1;
        self.cursor_col = self.current_line_len();
    }

    pub fn selected_text(&self) -> Option<String> {
        let ((sl, sc), (el, ec)) = self.selection_range()?;
        if sl == el {
            let line = self.lines.get(sl)?;
            let start = Self::byte_idx_at_char(line, sc);
            let end = Self::byte_idx_at_char(line, ec);
            return Some(line[start..end].to_string());
        }
        let mut out = Vec::new();
        for l in sl..=el {
            let Some(line) = self.lines.get(l) else {
                continue;
            };
            if l == sl {
                let start = Self::byte_idx_at_char(line, sc);
                out.push(line[start..].to_string());
            } else if l == el {
                let end = Self::byte_idx_at_char(line, ec);
                out.push(line[..end].to_string());
            } else {
                out.push(line.clone());
            }
        }
        Some(out.join("\n"))
    }

    pub fn delete_selection(&mut self) -> bool {
        let Some(((sl, sc), (el, ec))) = self.selection_range() else {
            return false;
        };
        if sl == el {
            if let Some(line) = self.lines.get_mut(sl) {
                let start = Self::byte_idx_at_char(line, sc);
                let end = Self::byte_idx_at_char(line, ec);
                line.replace_range(start..end, "");
            }
        } else {
            let head = self
                .lines
                .get(sl)
                .map(|l| l[..Self::byte_idx_at_char(l, sc)].to_string())
                .unwrap_or_default();
            let tail = self
                .lines
                .get(el)
                .map(|l| l[Self::byte_idx_at_char(l, ec)..].to_string())
                .unwrap_or_default();
            self.lines.drain(sl..=el);
            self.lines.insert(sl, format!("{head}{tail}"));
        }
        self.cursor_line = sl;
        self.cursor_col = sc;
        self.selection_anchor = None;
        self.dirty = true;
        true
    }

    pub fn undo(&mut self) {
        if let Some((lines, line, col)) = self.undo_stack.pop() {
            self.redo_stack
                .push((self.lines.clone(), self.cursor_line, self.cursor_col));
            self.lines = lines;
            self.cursor_line = line.min(self.lines.len().saturating_sub(1));
            self.cursor_col = col.min(self.current_line_len());
            self.dirty = true;
            self.selection_anchor = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some((lines, line, col)) = self.redo_stack.pop() {
            self.undo_stack
                .push((self.lines.clone(), self.cursor_line, self.cursor_col));
            self.lines = lines;
            self.cursor_line = line.min(self.lines.len().saturating_sub(1));
            self.cursor_col = col.min(self.current_line_len());
            self.dirty = true;
            self.selection_anchor = None;
        }
    }

    pub fn current_line_len(&self) -> usize {
        self.lines
            .get(self.cursor_line)
            .map(|l| l.chars().count())
            .unwrap_or(0)
    }

    fn byte_idx_at_char(s: &str, char_col: usize) -> usize {
        s.char_indices()
            .nth(char_col)
            .map(|(i, _)| i)
            .unwrap_or(s.len())
    }

    pub fn insert_str(&mut self, s: &str) {
        if self.kind != TabKind::Text {
            return;
        }
        self.push_undo();
        self.delete_selection();
        for ch in s.chars() {
            if ch == '\n' {
                self.newline_inner();
            } else if ch != '\r' {
                if let Some(line) = self.lines.get_mut(self.cursor_line) {
                    let idx = Self::byte_idx_at_char(line, self.cursor_col);
                    line.insert(idx, ch);
                    self.cursor_col += 1;
                }
            }
        }
        self.dirty = true;
    }

    pub fn newline(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        self.push_undo();
        self.delete_selection();
        self.newline_inner();
        self.dirty = true;
    }

    fn newline_inner(&mut self) {
        let Some(line) = self.lines.get_mut(self.cursor_line) else {
            return;
        };
        let idx = Self::byte_idx_at_char(line, self.cursor_col);
        let tail = line[idx..].to_string();
        line.truncate(idx);
        let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let indent_len = indent.chars().count();
        self.lines
            .insert(self.cursor_line + 1, format!("{indent}{tail}"));
        self.cursor_line += 1;
        self.cursor_col = indent_len;
        self.ensure_cursor_visible(28);
    }

    pub fn backspace(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        self.push_undo();
        if self.delete_selection() {
            return;
        }
        if self.cursor_col > 0 {
            if let Some(line) = self.lines.get_mut(self.cursor_line) {
                let end = Self::byte_idx_at_char(line, self.cursor_col);
                let start = Self::byte_idx_at_char(line, self.cursor_col - 1);
                line.replace_range(start..end, "");
                self.cursor_col -= 1;
            }
        } else if self.cursor_line > 0 {
            let tail = self.lines.remove(self.cursor_line);
            self.cursor_line -= 1;
            let prev_len = self.current_line_len();
            if let Some(prev) = self.lines.get_mut(self.cursor_line) {
                prev.push_str(&tail);
            }
            self.cursor_col = prev_len;
        }
        self.dirty = true;
        self.ensure_cursor_visible(28);
    }

    pub fn delete(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        self.push_undo();
        if self.delete_selection() {
            return;
        }
        let line_len = self.current_line_len();
        if self.cursor_col < line_len {
            if let Some(line) = self.lines.get_mut(self.cursor_line) {
                let start = Self::byte_idx_at_char(line, self.cursor_col);
                let end = Self::byte_idx_at_char(line, self.cursor_col + 1);
                line.replace_range(start..end, "");
            }
        } else if self.cursor_line + 1 < self.lines.len() {
            let next = self.lines.remove(self.cursor_line + 1);
            if let Some(line) = self.lines.get_mut(self.cursor_line) {
                line.push_str(&next);
            }
        }
        self.dirty = true;
    }

    fn update_selection(&mut self, extend: bool) {
        if extend {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some((self.cursor_line, self.cursor_col));
            }
        } else {
            self.selection_anchor = None;
        }
    }

    pub fn move_left(&mut self, extend: bool) {
        self.update_selection(extend);
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_col = self.current_line_len();
        }
        self.ensure_cursor_visible(28);
    }

    pub fn move_right(&mut self, extend: bool) {
        self.update_selection(extend);
        let len = self.current_line_len();
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_col = 0;
        }
        self.ensure_cursor_visible(28);
    }

    pub fn move_up(&mut self, extend: bool) {
        self.update_selection(extend);
        if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_col = self.cursor_col.min(self.current_line_len());
        }
        self.ensure_cursor_visible(28);
    }

    pub fn move_down(&mut self, extend: bool) {
        self.update_selection(extend);
        if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_col = self.cursor_col.min(self.current_line_len());
        }
        self.ensure_cursor_visible(28);
    }

    pub fn move_home(&mut self, extend: bool) {
        self.update_selection(extend);
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self, extend: bool) {
        self.update_selection(extend);
        self.cursor_col = self.current_line_len();
    }

    pub fn word_left(&mut self, extend: bool) {
        self.update_selection(extend);
        if self.cursor_col == 0 {
            if self.cursor_line > 0 {
                self.cursor_line -= 1;
                self.cursor_col = self.current_line_len();
            }
            return;
        }
        if let Some(line) = self.lines.get(self.cursor_line) {
            let chars: Vec<char> = line.chars().collect();
            let mut c = self.cursor_col.min(chars.len());
            while c > 0 && !chars[c - 1].is_alphanumeric() && chars[c - 1] != '_' {
                c -= 1;
            }
            while c > 0 && (chars[c - 1].is_alphanumeric() || chars[c - 1] == '_') {
                c -= 1;
            }
            self.cursor_col = c;
        }
    }

    pub fn word_right(&mut self, extend: bool) {
        self.update_selection(extend);
        let len = self.current_line_len();
        if self.cursor_col >= len {
            if self.cursor_line + 1 < self.lines.len() {
                self.cursor_line += 1;
                self.cursor_col = 0;
            }
            return;
        }
        if let Some(line) = self.lines.get(self.cursor_line) {
            let chars: Vec<char> = line.chars().collect();
            let mut c = self.cursor_col;
            while c < chars.len() && (chars[c].is_alphanumeric() || chars[c] == '_') {
                c += 1;
            }
            while c < chars.len() && !chars[c].is_alphanumeric() && chars[c] != '_' {
                c += 1;
            }
            self.cursor_col = c;
        }
    }

    pub fn page_up(&mut self, extend: bool) {
        self.update_selection(extend);
        self.cursor_line = self.cursor_line.saturating_sub(24);
        self.cursor_col = self.cursor_col.min(self.current_line_len());
        self.ensure_cursor_visible(28);
    }

    pub fn page_down(&mut self, extend: bool) {
        self.update_selection(extend);
        self.cursor_line = (self.cursor_line + 24).min(self.lines.len().saturating_sub(1));
        self.cursor_col = self.cursor_col.min(self.current_line_len());
        self.ensure_cursor_visible(28);
    }

    pub fn move_line_up(&mut self) {
        if self.kind != TabKind::Text || self.cursor_line == 0 {
            return;
        }
        self.push_undo();
        self.lines.swap(self.cursor_line, self.cursor_line - 1);
        self.cursor_line -= 1;
        self.dirty = true;
    }

    pub fn move_line_down(&mut self) {
        if self.kind != TabKind::Text || self.cursor_line + 1 >= self.lines.len() {
            return;
        }
        self.push_undo();
        self.lines.swap(self.cursor_line, self.cursor_line + 1);
        self.cursor_line += 1;
        self.dirty = true;
    }

    pub fn copy_line_down(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        if let Some(line) = self.lines.get(self.cursor_line).cloned() {
            self.push_undo();
            self.lines.insert(self.cursor_line + 1, line);
            self.cursor_line += 1;
            self.dirty = true;
        }
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let max_scroll = self.lines.len().saturating_sub(1);
        if delta < 0 {
            self.scroll_line = self.scroll_line.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_line = (self.scroll_line + delta as usize).min(max_scroll);
        }
    }

    pub fn find_matches(&self, query: &str) -> Vec<(usize, usize)> {
        if query.is_empty() {
            return Vec::new();
        }
        let q_low = query.to_lowercase();
        let mut out = Vec::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if let Some(byte_col) = line.to_lowercase().find(&q_low) {
                let char_col = line[..byte_col.min(line.len())].chars().count();
                out.push((idx + 1, char_col + 1));
            }
        }
        out
    }

    pub fn jump_next_match(&mut self, query: &str) {
        let matches = self.find_matches(query);
        if matches.is_empty() {
            return;
        }
        let cur = (self.cursor_line + 1, self.cursor_col + 1);
        let next = matches
            .iter()
            .find(|&&(l, c)| (l, c) > cur)
            .copied()
            .unwrap_or(matches[0]);
        self.jump_to(next.0, next.1);
    }

    pub fn jump_prev_match(&mut self, query: &str) {
        let matches = self.find_matches(query);
        if matches.is_empty() {
            return;
        }
        let cur = (self.cursor_line + 1, self.cursor_col + 1);
        let prev = matches
            .iter()
            .rev()
            .find(|&&(l, c)| (l, c) < cur)
            .copied()
            .unwrap_or(*matches.last().unwrap());
        self.jump_to(prev.0, prev.1);
    }

    pub fn jump_to(&mut self, line_1_based: usize, col_1_based: usize) {
        if self.lines.is_empty() {
            return;
        }
        self.cursor_line = line_1_based
            .saturating_sub(1)
            .min(self.lines.len().saturating_sub(1));
        self.cursor_col = col_1_based
            .saturating_sub(1)
            .min(self.current_line_len());
        self.scroll_line = self.cursor_line.saturating_sub(8);
    }

    pub fn ensure_cursor_visible(&mut self, visible_rows: usize) {
        if self.cursor_line < self.scroll_line {
            self.scroll_line = self.cursor_line;
        } else if self.cursor_line >= self.scroll_line + visible_rows {
            self.scroll_line = self.cursor_line + 1 - visible_rows;
        }
    }

    pub fn toggle_comment(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        let prefix = match self.language.as_str() {
            "python" | "shell" | "toml" | "yaml" => "# ",
            _ => "// ",
        };
        self.push_undo();
        if let Some(line) = self.lines.get_mut(self.cursor_line) {
            let trimmed = line.trim_start();
            let indent_len = line.len() - trimmed.len();
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let indent = &line[..indent_len];
                *line = format!("{indent}{rest}");
            } else {
                line.insert_str(indent_len, prefix);
            }
            self.dirty = true;
        }
    }

    pub fn format_document(&mut self) {
        if self.kind != TabKind::Text {
            return;
        }
        self.push_undo();
        for line in &mut self.lines {
            let trimmed = line.trim_end().to_string();
            *line = trimmed;
        }
        self.dirty = true;
    }

    pub fn replace_all(&mut self, find: &str, replace: &str) -> usize {
        if self.kind != TabKind::Text || find.is_empty() {
            return 0;
        }
        self.push_undo();
        let mut count = 0;
        for line in &mut self.lines {
            let hits = line.matches(find).count();
            if hits > 0 {
                count += hits;
                *line = line.replace(find, replace);
            }
        }
        if count > 0 {
            self.dirty = true;
        }
        count
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Err("No path associated with tab".into());
        };
        let content = self.text_value();
        fs::write(path, content).map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }
}

pub fn highlight_line(line: &str, lang: &str) -> Vec<(String, u32)> {
    let t = theme();
    if line.is_empty() {
        return Vec::new();
    }
    let comment_prefix = match lang {
        "python" | "shell" | "toml" | "yaml" => "#",
        _ => "//",
    };

    if let Some(idx) = line.find(comment_prefix) {
        // Simple heuristic: if not inside quotes before idx
        let before = &line[..idx];
        if before.matches('"').count() % 2 == 0 {
            let mut spans = highlight_code_segment(before, lang);
            spans.push((line[idx..].to_string(), t.syn_comment));
            return spans;
        }
    }
    highlight_code_segment(line, lang)
}

fn highlight_code_segment(seg: &str, _lang: &str) -> Vec<(String, u32)> {
    let t = theme();
    let mut out = Vec::new();
    let mut chars = seg.char_indices().peekable();
    let mut plain = String::new();

    let flush_plain = |plain: &mut String, out: &mut Vec<(String, u32)>| {
        if !plain.is_empty() {
            out.push((std::mem::take(plain), t.fg));
        }
    };

    while let Some((_, ch)) = chars.next() {
        if ch == '"' || ch == '\'' || ch == '`' {
            flush_plain(&mut plain, &mut out);
            let quote = ch;
            let mut s = String::from(quote);
            let mut escaped = false;
            while let Some((_, c)) = chars.next() {
                s.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == quote {
                    break;
                }
            }
            out.push((s, t.syn_string));
        } else if ch.is_ascii_digit() {
            flush_plain(&mut plain, &mut out);
            let mut num = String::from(ch);
            while let Some(&(_, c)) = chars.peek() {
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    num.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push((num, t.syn_number));
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            flush_plain(&mut plain, &mut out);
            let mut word = String::from(ch);
            while let Some(&(_, c)) = chars.peek() {
                if c.is_ascii_alphanumeric() || c == '_' {
                    word.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            let is_call = chars.peek().map(|&(_, c)| c == '(').unwrap_or(false);
            let color = if is_keyword(&word) {
                t.syn_keyword
            } else if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
                t.syn_type
            } else if is_call {
                t.syn_function
            } else {
                t.fg
            };
            out.push((word, color));
        } else {
            plain.push(ch);
        }
    }
    flush_plain(&mut plain, &mut out);
    out
}

fn is_keyword(w: &str) -> bool {
    matches!(
        w,
        "fn" | "pub"
            | "let"
            | "mut"
            | "const"
            | "static"
            | "struct"
            | "enum"
            | "impl"
            | "trait"
            | "type"
            | "use"
            | "mod"
            | "match"
            | "if"
            | "else"
            | "for"
            | "while"
            | "loop"
            | "return"
            | "async"
            | "await"
            | "function"
            | "export"
            | "import"
            | "from"
            | "class"
            | "interface"
            | "def"
            | "true"
            | "false"
            | "None"
            | "Some"
            | "Ok"
            | "Err"
            | "self"
            | "Self"
            | "null"
            | "undefined"
    )
}

pub fn active_enclosing_symbol(tab: &EditorTab) -> Option<(String, &'static str, usize)> {
    let syms = scan_outline(&tab.lines, &tab.language);
    syms.into_iter()
        .filter(|s| s.line <= tab.cursor_line + 1)
        .last()
        .map(|s| (s.name, s.kind, s.line))
}

pub fn render_text_editor<V: 'static>(
    tab: &EditorTab,
    settings: &AppSettings,
    find_query: &str,
    cx: &mut gpui::Context<V>,
    on_click_line: impl Fn(&mut V, usize, &mut gpui::Context<V>) + Clone + 'static,
    on_scroll: impl Fn(&mut V, isize, &mut gpui::Context<V>) + Clone + 'static,
) -> AnyElement {
    let t = theme();
    let max_rows = 36;
    let start = tab.scroll_line.min(tab.lines.len().saturating_sub(1));
    let end = (start + max_rows).min(tab.lines.len());
    let q_lower = find_query.to_lowercase();
    let sel_range = tab.selection_range();

    let sticky = if tab.scroll_line > 0 {
        active_enclosing_symbol(tab)
    } else {
        None
    };

    let mut rows = Vec::new();
    for line_idx in start..end {
        let line_text = &tab.lines[line_idx];
        let is_current = line_idx == tab.cursor_line;
        let is_selected = sel_range
            .map(|((sl, _), (el, _))| line_idx >= sl && line_idx <= el)
            .unwrap_or(false);
        let line_no = if settings.relative_line_numbers && !is_current {
            line_idx.abs_diff(tab.cursor_line)
        } else {
            line_idx + 1
        };

        let spans = highlight_line(line_text, &tab.language);
        let has_match = !q_lower.is_empty() && line_text.to_lowercase().contains(&q_lower);

        let row_bg = if is_selected || has_match {
            rgba(t.accent_soft)
        } else if is_current {
            rgba(t.bg_hover)
        } else {
            rgba(0x00000000)
        };

        let mut content_el = div()
            .flex()
            .flex_row()
            .when(settings.word_wrap, |d| d.flex_wrap())
            .items_center()
            .flex_1()
            .min_w_0()
            .text_size(px(settings.font_size));

        if spans.is_empty() {
            content_el = content_el.child(div().text_color(rgba(t.fg)).child(" "));
        } else {
            for (text, color) in spans {
                content_el = content_el.child(div().text_color(rgba(color)).child(text));
            }
        }

        if is_current {
            content_el = content_el.child(
                div()
                    .w(px(2.0))
                    .h(px(settings.font_size + 3.0))
                    .ml(px(2.0))
                    .bg(rgba(t.accent)),
            );
        }

        let click_cb = on_click_line.clone();
        rows.push(
            div()
                .id(SharedString::from(format!("ed-line-{line_idx}")))
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .min_h(px(settings.font_size + 7.0))
                .px(px(8.0))
                .bg(row_bg)
                .cursor_text()
                .on_click(cx.listener(move |this, _, _, cx| click_cb(this, line_idx, cx)))
                .child(
                    div()
                        .w(px(46.0))
                        .pr(px(12.0))
                        .text_right()
                        .text_size(px(12.0))
                        .text_color(if is_current {
                            rgba(t.fg)
                        } else {
                            rgba(t.fg_dim)
                        })
                        .flex_shrink_0()
                        .child(format!("{line_no}")),
                )
                .child(content_el),
        );
    }

    let scroll_cb = on_scroll.clone();
    let mut editor_body = div()
        .flex()
        .flex_row()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .on_scroll_wheel(cx.listener(move |this, event: &ScrollWheelEvent, _, cx| {
            let dy = match event.delta {
                gpui::ScrollDelta::Lines(p) => -p.y.round() as isize * 3,
                gpui::ScrollDelta::Pixels(p) => {
                    let y: f32 = p.y.into();
                    if y > 0.0 { -3 } else if y < 0.0 { 3 } else { 0 }
                }
            };
            if dy != 0 {
                scroll_cb(this, dy, cx);
            }
        }))
        .child(
            div()
                .id("editor-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .children(sticky.map(|(name, kind, line)| {
                    let jump_cb = on_click_line.clone();
                    div()
                        .id("sticky-outline")
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(16.0))
                        .py(px(4.0))
                        .bg(rgba(t.bg_island_elevated))
                        .border_b_1()
                        .border_color(rgba(t.border_subtle))
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            jump_cb(this, line.saturating_sub(1), cx);
                        }))
                        .child(div().text_color(rgba(t.accent)).child(kind))
                        .child(div().text_color(rgba(t.fg)).child(name))
                        .into_any_element()
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .py(px(6.0))
                        .overflow_hidden()
                        .children(rows),
                ),
        );

    if settings.minimap {
        let minimap_lines: Vec<AnyElement> = tab
            .lines
            .iter()
            .take(120)
            .enumerate()
            .map(|(i, l)| {
                let w = (l.len().min(60) as f32) * 0.9;
                let active = i == tab.cursor_line;
                let mm_cb = on_click_line.clone();
                div()
                    .id(SharedString::from(format!("mm-{i}")))
                    .h(px(3.0))
                    .mb(px(1.0))
                    .w(px(w.max(4.0)))
                    .rounded(px(1.0))
                    .cursor_pointer()
                    .bg(if active {
                        rgba(t.accent)
                    } else {
                        rgba(t.fg_dim)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| mm_cb(this, i, cx)))
                    .into_any_element()
            })
            .collect();
        editor_body = editor_body.child(
            div()
                .w(px(64.0))
                .h_full()
                .border_l_1()
                .border_color(rgba(t.border_subtle))
                .px(px(6.0))
                .py(px(8.0))
                .flex()
                .flex_col()
                .overflow_hidden()
                .children(minimap_lines),
        );
    }

    editor_body.into_any_element()
}

pub fn render_markdown_preview(tab: &EditorTab) -> AnyElement {
    let t = theme();
    let mut blocks = Vec::new();
    let mut in_code = false;
    let mut code_buf = Vec::new();

    for line in &tab.lines {
        if line.trim_start().starts_with("```") {
            if in_code {
                blocks.push(
                    div()
                        .p(px(12.0))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgba(t.bg_island_elevated))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .text_size(px(12.5))
                        .text_color(rgba(t.syn_string))
                        .child(code_buf.join("\n"))
                        .into_any_element(),
                );
                code_buf.clear();
                in_code = false;
            } else {
                in_code = true;
            }
            continue;
        }
        if in_code {
            code_buf.push(line.clone());
            continue;
        }
        let trimmed = line.trim();
        if let Some(h1) = trimmed.strip_prefix("# ") {
            blocks.push(
                div()
                    .text_size(px(22.0))
                    .text_color(rgba(t.fg))
                    .pb(px(4.0))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .child(h1.to_string())
                    .into_any_element(),
            );
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            blocks.push(
                div()
                    .text_size(px(18.0))
                    .text_color(rgba(t.fg))
                    .pt(px(6.0))
                    .child(h2.to_string())
                    .into_any_element(),
            );
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            blocks.push(
                div()
                    .text_size(px(15.0))
                    .text_color(rgba(t.accent))
                    .pt(px(4.0))
                    .child(h3.to_string())
                    .into_any_element(),
            );
        } else if let Some(quote) = trimmed.strip_prefix("> ") {
            blocks.push(
                div()
                    .pl(px(12.0))
                    .border_l_2()
                    .border_color(rgba(t.accent))
                    .text_color(rgba(t.fg_muted))
                    .child(quote.to_string())
                    .into_any_element(),
            );
        } else if !trimmed.is_empty() {
            blocks.push(
                div()
                    .text_size(px(14.0))
                    .text_color(rgba(t.fg))
                    .child(trimmed.to_string())
                    .into_any_element(),
            );
        }
    }

    div()
        .id("md-preview")
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(24.0))
        .flex_1()
        .overflow_y_scroll()
        .children(blocks)
        .into_any_element()
}

pub fn render_hex_view(tab: &EditorTab) -> AnyElement {
    let t = theme();
    let mut rows = Vec::new();
    for (chunk_idx, chunk) in tab.raw_bytes.chunks(16).take(256).enumerate() {
        let offset = chunk_idx * 16;
        let hex: String = chunk
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" ");
        let ascii: String = chunk
            .iter()
            .map(|&b| {
                if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        rows.push(
            div()
                .flex()
                .flex_row()
                .gap(px(16.0))
                .px(px(12.0))
                .py(px(2.0))
                .text_size(px(12.5))
                .child(div().w(px(72.0)).text_color(rgba(t.fg_dim)).child(format!("{offset:08x}")))
                .child(div().w(px(360.0)).text_color(rgba(t.accent)).child(hex))
                .child(div().text_color(rgba(t.fg)).child(ascii)),
        );
    }

    div()
        .id("hex-view")
        .flex()
        .flex_col()
        .flex_1()
        .py(px(10.0))
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}

pub fn render_csv_view(tab: &EditorTab) -> AnyElement {
    let t = theme();
    let sep = if tab.language == "tsv" { '\t' } else { ',' };
    let mut rows = Vec::new();
    for (r_idx, line) in tab.lines.iter().take(200).enumerate() {
        let is_header = r_idx == 0;
        let cells: Vec<AnyElement> = line
            .split(sep)
            .take(12)
            .map(|cell| {
                div()
                    .w(px(140.0))
                    .px(px(10.0))
                    .py(px(6.0))
                    .border_r_1()
                    .border_color(rgba(t.border_subtle))
                    .text_size(px(12.5))
                    .text_color(if is_header {
                        rgba(t.accent)
                    } else {
                        rgba(t.fg)
                    })
                    .overflow_hidden()
                    .child(cell.trim().to_string())
                    .into_any_element()
            })
            .collect();
        rows.push(
            div()
                .flex()
                .flex_row()
                .border_b_1()
                .border_color(rgba(t.border_subtle))
                .bg(if is_header {
                    rgba(t.bg_island_elevated)
                } else {
                    rgba(0x00000000)
                })
                .children(cells),
        );
    }

    div()
        .id("csv-view")
        .flex()
        .flex_col()
        .flex_1()
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}

pub fn render_diff_view(tab: &EditorTab) -> AnyElement {
    let t = theme();
    let rows: Vec<AnyElement> = tab
        .diff_lines
        .iter()
        .take(500)
        .map(|line| {
            let (bg, fg) = if line.starts_with('+') && !line.starts_with("+++") {
                (rgba(0x16a34a26), rgba(t.success_fg))
            } else if line.starts_with('-') && !line.starts_with("---") {
                (rgba(t.danger_bg), rgba(t.danger_fg))
            } else if line.starts_with("@@") {
                (rgba(t.accent_soft), rgba(t.accent))
            } else {
                (rgba(0x00000000), rgba(t.fg_muted))
            };
            div()
                .w_full()
                .px(px(12.0))
                .py(px(2.0))
                .bg(bg)
                .text_color(fg)
                .text_size(px(12.5))
                .child(line.clone())
                .into_any_element()
        })
        .collect();

    div()
        .id("diff-view")
        .flex()
        .flex_col()
        .flex_1()
        .py(px(8.0))
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}

pub fn render_image_view(tab: &EditorTab) -> AnyElement {
    let t = theme();
    let path_str: SharedString = tab
        .path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
        .into();
    let body: AnyElement = if let Some(path) = &tab.path {
        img(path.clone())
            .max_w(px(640.0))
            .max_h(px(480.0))
            .into_any_element()
    } else {
        div().child("No image path").into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(12.0))
        .p(px(24.0))
        .child(body)
        .child(
            div()
                .text_size(px(12.0))
                .text_color(rgba(t.fg_muted))
                .child(path_str),
        )
        .into_any_element()
}

pub fn render_welcome_view<V: 'static>(
    history: &RecentHistory,
    cx: &mut gpui::Context<V>,
    on_open_folder: impl Fn(&mut V, &mut gpui::Context<V>) + 'static,
    on_new_file: impl Fn(&mut V, &mut gpui::Context<V>) + 'static,
    on_open_palette: impl Fn(&mut V, &mut gpui::Context<V>) + 'static,
    on_open_recent_folder: impl Fn(&mut V, PathBuf, &mut gpui::Context<V>) + Clone + 'static,
    on_open_recent_file: impl Fn(&mut V, PathBuf, &mut gpui::Context<V>) + Clone + 'static,
) -> AnyElement {
    let t = theme();
    let recent_folders: Vec<AnyElement> = history
        .folders
        .iter()
        .take(5)
        .map(|folder| {
            let pb = PathBuf::from(folder);
            let name = pb
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| folder.clone());
            let cb = on_open_recent_folder.clone();
            let pb_click = pb.clone();
            div()
                .id(SharedString::from(format!("recent-dir-{folder}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .on_click(cx.listener(move |this, _, _, cx| cb(this, pb_click.clone(), cx)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("folder", 15.0, rgba(t.accent).into()))
                        .child(div().text_color(rgba(t.fg)).text_size(px(13.0)).child(name)),
                )
                .child(
                    div()
                        .text_color(rgba(t.fg_dim))
                        .text_size(px(11.5))
                        .child(folder.clone()),
                )
                .into_any_element()
        })
        .collect();

    let recent_files: Vec<AnyElement> = history
        .files
        .iter()
        .take(5)
        .map(|file| {
            let pb = PathBuf::from(file);
            let name = pb
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| file.clone());
            let cb = on_open_recent_file.clone();
            let pb_click = pb.clone();
            div()
                .id(SharedString::from(format!("recent-file-{file}")))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .hover(|s| s.bg(rgba(t.bg_hover)))
                .on_click(cx.listener(move |this, _, _, cx| cb(this, pb_click.clone(), cx)))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("code", 15.0, rgba(t.fg_muted).into()))
                        .child(div().text_color(rgba(t.fg)).text_size(px(13.0)).child(name)),
                )
                .child(
                    div()
                        .text_color(rgba(t.fg_dim))
                        .text_size(px(11.5))
                        .child(file.clone()),
                )
                .into_any_element()
        })
        .collect();

    let action_card = |id: &'static str,
                       icon_name: &'static str,
                       title: &'static str,
                       subtitle: &'static str| {
        div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(8.0))
            .bg(rgba(t.bg_island_elevated))
            .border_1()
            .border_color(rgba(t.border_subtle))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(t.bg_hover)).border_color(rgba(t.border)))
            .child(
                div()
                    .size(px(30.0))
                    .rounded(px(6.0))
                    .bg(rgba(t.accent_soft))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(icon_name, 15.0, rgba(t.accent).into())),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().text_size(px(13.0)).text_color(rgba(t.fg)).child(title))
                    .child(div().text_size(px(11.5)).text_color(rgba(t.fg_muted)).child(subtitle)),
            )
    };

    div()
        .id("welcome-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .p(px(32.0))
        .overflow_y_scroll()
        .child(
            div()
                .w_full()
                .max_w(px(860.0))
                .flex()
                .flex_col()
                .gap(px(24.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .pb(px(18.0))
                        .border_b_1()
                        .border_color(rgba(t.border_subtle))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(16.0))
                                .child(
                                    div()
                                        .size(px(44.0))
                                        .rounded(px(10.0))
                                        .bg(rgba(t.bg_active))
                                        .border_1()
                                        .border_color(rgba(t.border_subtle))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon("code", 22.0, rgba(t.accent).into())),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.0))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_row()
                                                .items_baseline()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(20.0))
                                                        .text_color(rgba(t.fg))
                                                        .child("Morsel"),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(4.0))
                                                        .bg(rgba(t.bg_island_elevated))
                                                        .border_1()
                                                        .border_color(rgba(t.border_subtle))
                                                        .text_size(px(11.0))
                                                        .text_color(rgba(t.fg_dim))
                                                        .child("v1.224.0"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(rgba(t.fg_muted))
                                                .child("A code editor that respects your palate"),
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(24.0))
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgba(t.fg_dim))
                                        .child("START"),
                                )
                                .child(
                                    action_card(
                                        "welcome-new-file",
                                        "plus",
                                        "New File",
                                        "Create an untitled buffer (Ctrl+N)",
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| on_new_file(this, cx))),
                                )
                                .child(
                                    action_card(
                                        "welcome-open-folder",
                                        "folder-open",
                                        "Open Folder...",
                                        "Open a project workspace (Ctrl+O)",
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| on_open_folder(this, cx))),
                                )
                                .child(
                                    action_card(
                                        "welcome-palette",
                                        "search",
                                        "Command Palette",
                                        "Run commands or switch views (Ctrl+Shift+P)",
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| on_open_palette(this, cx))),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(rgba(t.fg_dim))
                                        .child("RECENT"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .p(px(8.0))
                                        .rounded(px(8.0))
                                        .bg(rgba(t.bg_island_elevated))
                                        .border_1()
                                        .border_color(rgba(t.border_subtle))
                                        .children(
                                            if recent_folders.is_empty() && recent_files.is_empty() {
                                                vec![div()
                                                    .text_size(px(12.5))
                                                    .text_color(rgba(t.fg_dim))
                                                    .p(px(8.0))
                                                    .child("No recent folders or files yet.")
                                                    .into_any_element()]
                                            } else {
                                                recent_folders.into_iter().chain(recent_files).collect()
                                            },
                                        ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(14.0))
                        .pt(px(12.0))
                        .border_t_1()
                        .border_color(rgba(t.border_subtle))
                        .text_size(px(12.0))
                        .text_color(rgba(t.fg_dim))
                        .child("Ctrl+P Go to File")
                        .child("•")
                        .child("Ctrl+Shift+P Commands")
                        .child("•")
                        .child("Ctrl+B Sidebar")
                        .child("•")
                        .child("Ctrl+J Terminal")
                        .child("•")
                        .child("Ctrl+Shift+I AI"),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_edit_undo_redo() {
        let mut tab = EditorTab::untitled(1, 1);
        tab.insert_str("fn main() {}");
        assert_eq!(tab.lines, vec!["fn main() {}"]);
        assert!(tab.dirty);

        tab.undo();
        assert_eq!(tab.lines, vec![""]);

        tab.redo();
        assert_eq!(tab.lines, vec!["fn main() {}"]);
    }

    #[test]
    fn toggle_comment_and_replace() {
        let mut tab = EditorTab::untitled(2, 1);
        tab.language = "rust".into();
        tab.insert_str("let x = 1;");
        tab.toggle_comment();
        assert_eq!(tab.lines, vec!["// let x = 1;"]);
        tab.toggle_comment();
        assert_eq!(tab.lines, vec!["let x = 1;"]);

        let count = tab.replace_all("1", "42");
        assert_eq!(count, 1);
        assert_eq!(tab.lines, vec!["let x = 42;"]);
    }

    #[test]
    fn syntax_highlight_tokens() {
        let spans = highlight_line("pub fn hello() -> i32 { 42 } // hi", "rust");
        assert!(spans.iter().any(|(s, _)| s == "pub"));
        assert!(spans.iter().any(|(s, _)| s == "42"));
        assert!(spans.iter().any(|(s, _)| s.contains("// hi")));
    }
}
