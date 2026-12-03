//! Real GPUI multi-line code editor entity with EntityInputHandler,
//! virtualized uniform_list scrolling, ShapedLine syntax coloring, and mouse hit-testing.

use std::collections::HashMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use gpui::{
    actions, div, fill, point, prelude::*, px, rgba, size, uniform_list, App, Bounds,
    ClipboardItem, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ScrollStrategy,
    ShapedLine, SharedString, Style, TextAlign, TextRun, UTF16Selection, UniformListScrollHandle,
    Window,
};

use crate::editor::{highlight_line, Eol};
use crate::state::{global_settings, scan_outline};
use crate::style::{mono_font, theme};

actions!(
    code_editor,
    [
        EdBackspace,
        EdDelete,
        EdEnter,
        EdTab,
        EdLeft,
        EdRight,
        EdUp,
        EdDown,
        EdWordLeft,
        EdWordRight,
        EdSelectLeft,
        EdSelectRight,
        EdSelectUp,
        EdSelectDown,
        EdHome,
        EdEnd,
        EdSelectHome,
        EdSelectEnd,
        EdPageUp,
        EdPageDown,
        EdSelectAll,
        EdCopy,
        EdCut,
        EdPaste,
        EdUndo,
        EdRedo,
    ]
);

const CONTEXT: &str = "CodeEditor";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", EdBackspace, Some(CONTEXT)),
        KeyBinding::new("delete", EdDelete, Some(CONTEXT)),
        KeyBinding::new("enter", EdEnter, Some(CONTEXT)),
        KeyBinding::new("tab", EdTab, Some(CONTEXT)),
        KeyBinding::new("left", EdLeft, Some(CONTEXT)),
        KeyBinding::new("right", EdRight, Some(CONTEXT)),
        KeyBinding::new("up", EdUp, Some(CONTEXT)),
        KeyBinding::new("down", EdDown, Some(CONTEXT)),
        KeyBinding::new("ctrl-left", EdWordLeft, Some(CONTEXT)),
        KeyBinding::new("alt-left", EdWordLeft, Some(CONTEXT)),
        KeyBinding::new("ctrl-right", EdWordRight, Some(CONTEXT)),
        KeyBinding::new("alt-right", EdWordRight, Some(CONTEXT)),
        KeyBinding::new("shift-left", EdSelectLeft, Some(CONTEXT)),
        KeyBinding::new("shift-right", EdSelectRight, Some(CONTEXT)),
        KeyBinding::new("shift-up", EdSelectUp, Some(CONTEXT)),
        KeyBinding::new("shift-down", EdSelectDown, Some(CONTEXT)),
        KeyBinding::new("home", EdHome, Some(CONTEXT)),
        KeyBinding::new("end", EdEnd, Some(CONTEXT)),
        KeyBinding::new("shift-home", EdSelectHome, Some(CONTEXT)),
        KeyBinding::new("shift-end", EdSelectEnd, Some(CONTEXT)),
        KeyBinding::new("pageup", EdPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", EdPageDown, Some(CONTEXT)),
        KeyBinding::new("ctrl-a", EdSelectAll, Some(CONTEXT)),
        KeyBinding::new("cmd-a", EdSelectAll, Some(CONTEXT)),
        KeyBinding::new("ctrl-c", EdCopy, Some(CONTEXT)),
        KeyBinding::new("cmd-c", EdCopy, Some(CONTEXT)),
        KeyBinding::new("ctrl-x", EdCut, Some(CONTEXT)),
        KeyBinding::new("cmd-x", EdCut, Some(CONTEXT)),
        KeyBinding::new("ctrl-v", EdPaste, Some(CONTEXT)),
        KeyBinding::new("cmd-v", EdPaste, Some(CONTEXT)),
        KeyBinding::new("ctrl-z", EdUndo, Some(CONTEXT)),
        KeyBinding::new("cmd-z", EdUndo, Some(CONTEXT)),
        KeyBinding::new("ctrl-y", EdRedo, Some(CONTEXT)),
        KeyBinding::new("ctrl-shift-z", EdRedo, Some(CONTEXT)),
        KeyBinding::new("cmd-shift-z", EdRedo, Some(CONTEXT)),
    ]);
}

pub struct CodeEditor {
    pub focus_handle: FocusHandle,
    pub scroll_handle: UniformListScrollHandle,
    pub path: Option<PathBuf>,
    pub language: String,
    pub eol: Eol,
    pub lines: Vec<String>,
    pub dirty: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub selection_anchor: Option<(usize, usize)>,
    pub marked_range: Option<Range<usize>>,
    pub is_selecting: bool,
    pub find_query: String,
    pub undo_stack: Vec<(Vec<String>, usize, usize)>,
    pub redo_stack: Vec<(Vec<String>, usize, usize)>,
    pub line_layouts: HashMap<usize, (ShapedLine, Bounds<Pixels>)>,
    pub editor_bounds: Option<Bounds<Pixels>>,
}

impl Focusable for CodeEditor {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl CodeEditor {
    pub fn new(
        path: Option<PathBuf>,
        language: String,
        eol: Eol,
        lines: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            scroll_handle: UniformListScrollHandle::new(),
            path,
            language,
            eol,
            lines: if lines.is_empty() {
                vec![String::new()]
            } else {
                lines
            },
            dirty: false,
            cursor_line: 0,
            cursor_col: 0,
            selection_anchor: None,
            marked_range: None,
            is_selecting: false,
            find_query: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            line_layouts: HashMap::new(),
            editor_bounds: None,
        }
    }

    pub fn text_value(&self) -> String {
        self.lines.join(self.eol.sep())
    }

    pub fn current_line_len(&self) -> usize {
        self.lines
            .get(self.cursor_line)
            .map(|l| l.chars().count())
            .unwrap_or(0)
    }

    pub fn byte_idx_at_char(s: &str, char_col: usize) -> usize {
        s.char_indices()
            .nth(char_col)
            .map(|(i, _)| i)
            .unwrap_or(s.len())
    }

    pub fn char_col_at_byte(s: &str, byte_idx: usize) -> usize {
        s[..byte_idx.min(s.len())].chars().count()
    }

    fn push_undo(&mut self) {
        self.undo_stack
            .push((self.lines.clone(), self.cursor_line, self.cursor_col));
        if self.undo_stack.len() > 120 {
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

    pub fn insert_str(&mut self, s: &str, cx: &mut Context<Self>) {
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
        self.scroll_to_cursor();
        cx.notify();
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
    }

    pub fn scroll_to_cursor(&self) {
        self.scroll_handle
            .scroll_to_item(self.cursor_line, ScrollStrategy::Center);
    }

    pub fn jump_to(&mut self, line_1: usize, col_1: usize, cx: &mut Context<Self>) {
        if self.lines.is_empty() {
            return;
        }
        self.cursor_line = line_1
            .saturating_sub(1)
            .min(self.lines.len().saturating_sub(1));
        self.cursor_col = col_1.saturating_sub(1).min(self.current_line_len());
        self.selection_anchor = None;
        self.scroll_to_cursor();
        cx.notify();
    }

    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Err("No path".into());
        };
        fs::write(path, self.text_value()).map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), String> {
        fs::write(path, self.text_value()).map_err(|e| e.to_string())?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }

    pub fn toggle_comment(&mut self, cx: &mut Context<Self>) {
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
        cx.notify();
    }

    pub fn format_document(&mut self, cx: &mut Context<Self>) {
        self.push_undo();
        for line in &mut self.lines {
            *line = line.trim_end().to_string();
        }
        self.dirty = true;
        cx.notify();
    }

    pub fn move_line_up(&mut self, cx: &mut Context<Self>) {
        if self.cursor_line == 0 {
            return;
        }
        self.push_undo();
        self.lines.swap(self.cursor_line, self.cursor_line - 1);
        self.cursor_line -= 1;
        self.dirty = true;
        self.scroll_to_cursor();
        cx.notify();
    }

    pub fn move_line_down(&mut self, cx: &mut Context<Self>) {
        if self.cursor_line + 1 >= self.lines.len() {
            return;
        }
        self.push_undo();
        self.lines.swap(self.cursor_line, self.cursor_line + 1);
        self.cursor_line += 1;
        self.dirty = true;
        self.scroll_to_cursor();
        cx.notify();
    }

    pub fn copy_line_down(&mut self, cx: &mut Context<Self>) {
        if let Some(line) = self.lines.get(self.cursor_line).cloned() {
            self.push_undo();
            self.lines.insert(self.cursor_line + 1, line);
            self.cursor_line += 1;
            self.dirty = true;
            self.scroll_to_cursor();
            cx.notify();
        }
    }

    pub fn replace_all(&mut self, find: &str, replace: &str, cx: &mut Context<Self>) -> usize {
        if find.is_empty() {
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
        cx.notify();
        count
    }

    pub fn find_matches(&self, query: &str) -> Vec<(usize, usize)> {
        if query.is_empty() {
            return Vec::new();
        }
        let q_low = query.to_lowercase();
        let mut out = Vec::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if let Some(byte_col) = line.to_lowercase().find(&q_low) {
                let char_col = Self::char_col_at_byte(line, byte_col);
                out.push((idx + 1, char_col + 1));
            }
        }
        out
    }

    pub fn jump_next_match(&mut self, query: &str, cx: &mut Context<Self>) {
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
        self.jump_to(next.0, next.1, cx);
    }

    pub fn jump_prev_match(&mut self, query: &str, cx: &mut Context<Self>) {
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
        self.jump_to(prev.0, prev.1, cx);
    }

    pub fn active_enclosing_symbol(&self) -> Option<(String, &'static str, usize)> {
        let syms = scan_outline(&self.lines, &self.language);
        syms.into_iter()
            .filter(|s| s.line <= self.cursor_line + 1)
            .last()
            .map(|s| (s.name, s.kind, s.line))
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

    fn move_left(&mut self, extend: bool, cx: &mut Context<Self>) {
        self.update_selection(extend);
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_col = self.current_line_len();
        }
        self.scroll_to_cursor();
        cx.notify();
    }

    fn move_right(&mut self, extend: bool, cx: &mut Context<Self>) {
        self.update_selection(extend);
        let len = self.current_line_len();
        if self.cursor_col < len {
            self.cursor_col += 1;
        } else if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_col = 0;
        }
        self.scroll_to_cursor();
        cx.notify();
    }

    fn move_up(&mut self, extend: bool, cx: &mut Context<Self>) {
        self.update_selection(extend);
        if self.cursor_line > 0 {
            self.cursor_line -= 1;
            self.cursor_col = self.cursor_col.min(self.current_line_len());
        }
        self.scroll_to_cursor();
        cx.notify();
    }

    fn move_down(&mut self, extend: bool, cx: &mut Context<Self>) {
        self.update_selection(extend);
        if self.cursor_line + 1 < self.lines.len() {
            self.cursor_line += 1;
            self.cursor_col = self.cursor_col.min(self.current_line_len());
        }
        self.scroll_to_cursor();
        cx.notify();
    }

    fn hit_test_position(&self, pos: Point<Pixels>) -> (usize, usize) {
        let mut best_line = self.cursor_line;
        let mut best_dist = f32::MAX;
        for (&line_idx, (_, bounds)) in &self.line_layouts {
            let top: f32 = bounds.top().into();
            let bottom: f32 = bounds.bottom().into();
            let py: f32 = pos.y.into();
            if py >= top && py <= bottom {
                best_line = line_idx;
                break;
            }
            let dist = if py < top { top - py } else { py - bottom };
            if dist < best_dist {
                best_dist = dist;
                best_line = line_idx;
            }
        }
        let col = if let Some((shaped, bounds)) = self.line_layouts.get(&best_line) {
            let rel_x = pos.x - bounds.left();
            let byte_idx = shaped.closest_index_for_x(rel_x);
            self.lines
                .get(best_line)
                .map(|l| Self::char_col_at_byte(l, byte_idx))
                .unwrap_or(0)
        } else {
            0
        };
        (best_line, col)
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
        self.is_selecting = true;
        let (line, col) = self.hit_test_position(event.position);
        if event.modifiers.shift {
            if self.selection_anchor.is_none() {
                self.selection_anchor = Some((self.cursor_line, self.cursor_col));
            }
        } else {
            self.selection_anchor = Some((line, col));
        }
        self.cursor_line = line;
        self.cursor_col = col;
        cx.notify();
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.is_selecting = false;
        if self.selection_anchor == Some((self.cursor_line, self.cursor_col)) {
            self.selection_anchor = None;
        }
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.is_selecting {
            return;
        }
        let (line, col) = self.hit_test_position(event.position);
        self.cursor_line = line;
        self.cursor_col = col;
        cx.notify();
    }

    // Action handlers
    fn act_backspace(&mut self, _: &EdBackspace, _: &mut Window, cx: &mut Context<Self>) {
        self.push_undo();
        if !self.delete_selection() {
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
        }
        self.scroll_to_cursor();
        cx.notify();
    }

    fn act_delete(&mut self, _: &EdDelete, _: &mut Window, cx: &mut Context<Self>) {
        self.push_undo();
        if !self.delete_selection() {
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
        cx.notify();
    }

    fn act_enter(&mut self, _: &EdEnter, _: &mut Window, cx: &mut Context<Self>) {
        self.push_undo();
        self.delete_selection();
        self.newline_inner();
        self.dirty = true;
        self.scroll_to_cursor();
        cx.notify();
    }

    fn act_tab(&mut self, _: &EdTab, _: &mut Window, cx: &mut Context<Self>) {
        let spaces = " ".repeat(global_settings(cx).tab_size);
        self.insert_str(&spaces, cx);
    }

    fn act_home(&mut self, _: &EdHome, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        self.cursor_col = 0;
        cx.notify();
    }

    fn act_end(&mut self, _: &EdEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        self.cursor_col = self.current_line_len();
        cx.notify();
    }

    fn act_select_home(&mut self, _: &EdSelectHome, _: &mut Window, cx: &mut Context<Self>) {
        self.update_selection(true);
        self.cursor_col = 0;
        cx.notify();
    }

    fn act_select_end(&mut self, _: &EdSelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.update_selection(true);
        self.cursor_col = self.current_line_len();
        cx.notify();
    }

    fn act_page_up(&mut self, _: &EdPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        self.cursor_line = self.cursor_line.saturating_sub(24);
        self.cursor_col = self.cursor_col.min(self.current_line_len());
        self.scroll_to_cursor();
        cx.notify();
    }

    fn act_page_down(&mut self, _: &EdPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        self.cursor_line = (self.cursor_line + 24).min(self.lines.len().saturating_sub(1));
        self.cursor_col = self.cursor_col.min(self.current_line_len());
        self.scroll_to_cursor();
        cx.notify();
    }

    fn act_word_left(&mut self, _: &EdWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        if self.cursor_col == 0 {
            if self.cursor_line > 0 {
                self.cursor_line -= 1;
                self.cursor_col = self.current_line_len();
            }
        } else if let Some(line) = self.lines.get(self.cursor_line) {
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
        cx.notify();
    }

    fn act_word_right(&mut self, _: &EdWordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.selection_anchor = None;
        let len = self.current_line_len();
        if self.cursor_col >= len {
            if self.cursor_line + 1 < self.lines.len() {
                self.cursor_line += 1;
                self.cursor_col = 0;
            }
        } else if let Some(line) = self.lines.get(self.cursor_line) {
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
        cx.notify();
    }

    fn act_select_all(&mut self, _: &EdSelectAll, _: &mut Window, cx: &mut Context<Self>) {
        if self.lines.is_empty() {
            return;
        }
        self.selection_anchor = Some((0, 0));
        self.cursor_line = self.lines.len() - 1;
        self.cursor_col = self.current_line_len();
        cx.notify();
    }

    fn act_copy(&mut self, _: &EdCopy, _: &mut Window, cx: &mut Context<Self>) {
        let text = self.selected_text().unwrap_or_else(|| self.text_value());
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    fn act_cut(&mut self, _: &EdCut, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.push_undo();
            self.delete_selection();
            cx.notify();
        }
    }

    fn act_paste(&mut self, _: &EdPaste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            if let Some(text) = item.text() {
                self.insert_str(&text, cx);
            }
        }
    }

    fn act_undo(&mut self, _: &EdUndo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((lines, line, col)) = self.undo_stack.pop() {
            self.redo_stack
                .push((self.lines.clone(), self.cursor_line, self.cursor_col));
            self.lines = lines;
            self.cursor_line = line.min(self.lines.len().saturating_sub(1));
            self.cursor_col = col.min(self.current_line_len());
            self.dirty = true;
            self.selection_anchor = None;
            self.scroll_to_cursor();
            cx.notify();
        }
    }

    fn act_redo(&mut self, _: &EdRedo, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((lines, line, col)) = self.redo_stack.pop() {
            self.undo_stack
                .push((self.lines.clone(), self.cursor_line, self.cursor_col));
            self.lines = lines;
            self.cursor_line = line.min(self.lines.len().saturating_sub(1));
            self.cursor_col = col.min(self.current_line_len());
            self.dirty = true;
            self.selection_anchor = None;
            self.scroll_to_cursor();
            cx.notify();
        }
    }
}

impl EntityInputHandler for CodeEditor {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let line = self.lines.get(self.cursor_line)?;
        let len = line.encode_utf16().count();
        let s = range_utf16.start.min(len);
        let e = range_utf16.end.min(len);
        *actual_range = Some(s..e);
        let utf16: Vec<u16> = line.encode_utf16().skip(s).take(e - s).collect();
        Some(String::from_utf16_lossy(&utf16))
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let line = self.lines.get(self.cursor_line)?;
        let byte_idx = Self::byte_idx_at_char(line, self.cursor_col);
        let utf16_col = line[..byte_idx].encode_utf16().count();
        Some(UTF16Selection {
            range: utf16_col..utf16_col,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range.clone()
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_range = None;
        self.insert_str(new_text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.insert_str(new_text, cx);
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (_, col) = self.hit_test_position(point);
        Some(col)
    }
}

struct CodeLineElement {
    editor: Entity<CodeEditor>,
    line_idx: usize,
    font_size: f32,
}

impl IntoElement for CodeLineElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for CodeLineElement {
    type RequestLayoutState = ();
    type PrepaintState = (ShapedLine, Option<PaintQuad>, Option<PaintQuad>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();
        style.size.height = px(self.font_size + 7.0).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let t = theme();
        let ed = self.editor.read(cx);
        let line_text = ed
            .lines
            .get(self.line_idx)
            .cloned()
            .unwrap_or_default();
        let spans = highlight_line(&line_text, &ed.language);
        let base_font = mono_font();

        let (display, runs): (SharedString, Vec<TextRun>) = if line_text.is_empty() {
            (
                " ".into(),
                vec![TextRun {
                    len: 1,
                    font: base_font,
                    color: rgba(t.fg).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }],
            )
        } else {
            let runs = spans
                .into_iter()
                .map(|(seg, col)| TextRun {
                    len: seg.len(),
                    font: base_font.clone(),
                    color: rgba(col).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                })
                .collect();
            (line_text.clone().into(), runs)
        };

        let shaped = window
            .text_system()
            .shape_line(display, px(self.font_size), &runs, None);

        let sel_quad = ed.selection_range().and_then(|((sl, sc), (el, ec))| {
            if self.line_idx < sl || self.line_idx > el {
                return None;
            }
            let start_col = if self.line_idx == sl { sc } else { 0 };
            let end_col = if self.line_idx == el {
                ec
            } else {
                line_text.chars().count()
            };
            let sb = CodeEditor::byte_idx_at_char(&line_text, start_col);
            let eb = CodeEditor::byte_idx_at_char(&line_text, end_col);
            let x1 = shaped.x_for_index(sb);
            let x2 = if self.line_idx < el {
                bounds.size.width
            } else {
                shaped.x_for_index(eb)
            };
            Some(fill(
                Bounds::from_corners(
                    point(bounds.left() + x1, bounds.top()),
                    point(bounds.left() + x2.max(x1 + px(4.0)), bounds.bottom()),
                ),
                rgba(t.selection),
            ))
        });

        let caret_quad = if ed.cursor_line == self.line_idx && ed.focus_handle.is_focused(window) {
            let byte_col = CodeEditor::byte_idx_at_char(&line_text, ed.cursor_col);
            let x = shaped.x_for_index(byte_col);
            Some(fill(
                Bounds::new(
                    point(bounds.left() + x, bounds.top() + px(2.0)),
                    size(px(2.0), bounds.size.height - px(4.0)),
                ),
                rgba(t.accent),
            ))
        } else {
            None
        };

        (shaped, sel_quad, caret_quad)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (shaped, sel_quad, caret_quad) = std::mem::replace(
            prepaint,
            (ShapedLine::default(), None, None),
        );
        if let Some(q) = sel_quad {
            window.paint_quad(q);
        }
        let line_h = px(self.font_size + 7.0);
        if let Err(err) = shaped.paint(bounds.origin, line_h, TextAlign::Left, None, window, cx) {
            log::error!("code line paint failed: {err}");
        }
        if let Some(q) = caret_quad {
            window.paint_quad(q);
        }
        let line_idx = self.line_idx;
        self.editor.update(cx, |ed, _| {
            ed.line_layouts.insert(line_idx, (shaped, bounds));
        });
    }
}

struct InputSinkElement {
    editor: Entity<CodeEditor>,
}

impl IntoElement for InputSinkElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for InputSinkElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();
        style.size.height = gpui::relative(1.0).into();
        (window.request_layout(style, [], cx), ())
    }
    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _req: &mut (),
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }
    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _req: &mut (),
        _pre: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.editor.read(cx).focus_handle.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );
        self.editor.update(cx, |ed, _| ed.editor_bounds = Some(bounds));
    }
}

impl Render for CodeEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let settings = global_settings(cx);
        let line_count = self.lines.len().max(1);
        let font_size = settings.font_size;
        let rel_nums = settings.relative_line_numbers;
        let cursor_line = self.cursor_line;
        let q_lower = self.find_query.to_lowercase();
        let ed_entity = cx.entity();

        let sticky = if self.scroll_handle.0.borrow().base_handle.offset().y < px(-10.0) {
            self.active_enclosing_symbol()
        } else {
            None
        };

        div()
            .id("code-editor-root")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .relative()
            .on_action(cx.listener(Self::act_backspace))
            .on_action(cx.listener(Self::act_delete))
            .on_action(cx.listener(Self::act_enter))
            .on_action(cx.listener(Self::act_tab))
            .on_action(cx.listener(|this, _: &EdLeft, _, cx| this.move_left(false, cx)))
            .on_action(cx.listener(|this, _: &EdRight, _, cx| this.move_right(false, cx)))
            .on_action(cx.listener(|this, _: &EdUp, _, cx| this.move_up(false, cx)))
            .on_action(cx.listener(|this, _: &EdDown, _, cx| this.move_down(false, cx)))
            .on_action(cx.listener(|this, _: &EdSelectLeft, _, cx| this.move_left(true, cx)))
            .on_action(cx.listener(|this, _: &EdSelectRight, _, cx| this.move_right(true, cx)))
            .on_action(cx.listener(|this, _: &EdSelectUp, _, cx| this.move_up(true, cx)))
            .on_action(cx.listener(|this, _: &EdSelectDown, _, cx| this.move_down(true, cx)))
            .on_action(cx.listener(Self::act_word_left))
            .on_action(cx.listener(Self::act_word_right))
            .on_action(cx.listener(Self::act_home))
            .on_action(cx.listener(Self::act_end))
            .on_action(cx.listener(Self::act_select_home))
            .on_action(cx.listener(Self::act_select_end))
            .on_action(cx.listener(Self::act_page_up))
            .on_action(cx.listener(Self::act_page_down))
            .on_action(cx.listener(Self::act_select_all))
            .on_action(cx.listener(Self::act_copy))
            .on_action(cx.listener(Self::act_cut))
            .on_action(cx.listener(Self::act_paste))
            .on_action(cx.listener(Self::act_undo))
            .on_action(cx.listener(Self::act_redo))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .children(sticky.map(|(name, kind, line)| {
                div()
                    .id("sticky-outline")
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(14.0))
                    .py(px(4.0))
                    .bg(rgba(t.bg_island_elevated))
                    .border_b_1()
                    .border_color(rgba(t.border_subtle))
                    .text_size(px(11.5))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.jump_to(line, 1, cx)))
                    .child(div().text_color(rgba(t.accent)).child(kind))
                    .child(div().text_color(rgba(t.fg)).child(name))
                    .into_any_element()
            }))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(InputSinkElement {
                                editor: ed_entity.clone(),
                            }),
                    )
                    .child(
                        uniform_list(
                            "code-lines",
                            line_count,
                            cx.processor(move |this, range: Range<usize>, _window, _cx| {
                                range
                                    .map(|idx| {
                                        let is_cur = idx == cursor_line;
                                        let line_no = if rel_nums && !is_cur {
                                            idx.abs_diff(cursor_line)
                                        } else {
                                            idx + 1
                                        };
                                        let has_match = !q_lower.is_empty()
                                            && this
                                                .lines
                                                .get(idx)
                                                .map(|l| l.to_lowercase().contains(&q_lower))
                                                .unwrap_or(false);
                                        div()
                                            .id(idx)
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .w_full()
                                            .h(px(font_size + 7.0))
                                            .bg(if has_match {
                                                rgba(t.accent_soft)
                                            } else if is_cur {
                                                rgba(t.bg_hover)
                                            } else {
                                                rgba(0x00000000)
                                            })
                                            .child(
                                                div()
                                                    .w(px(48.0))
                                                    .pr(px(12.0))
                                                    .text_right()
                                                    .font_family(mono_font().family)
                                                    .text_size(px(12.0))
                                                    .text_color(if is_cur {
                                                        rgba(t.fg)
                                                    } else {
                                                        rgba(t.fg_dim)
                                                    })
                                                    .flex_shrink_0()
                                                    .child(format!("{line_no}")),
                                            )
                                            .child(
                                                div().flex_1().min_w_0().child(CodeLineElement {
                                                    editor: ed_entity.clone(),
                                                    line_idx: idx,
                                                    font_size,
                                                }),
                                            )
                                    })
                                    .collect()
                            }),
                        )
                        .track_scroll(&self.scroll_handle)
                        .flex_1()
                        .h_full(),
                    )
                    .children(if settings.minimap {
                        let mm: Vec<_> = self
                            .lines
                            .iter()
                            .take(140)
                            .enumerate()
                            .map(|(i, l)| {
                                let w = (l.len().min(60) as f32) * 0.9;
                                let active = i == cursor_line;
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
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.jump_to(i + 1, 1, cx);
                                    }))
                            })
                            .collect();
                        Some(
                            div()
                                .w(px(60.0))
                                .h_full()
                                .border_l_1()
                                .border_color(rgba(t.border_subtle))
                                .px(px(6.0))
                                .py(px(8.0))
                                .flex()
                                .flex_col()
                                .overflow_hidden()
                                .children(mm),
                        )
                    } else {
                        None
                    }),
            )
    }
}
