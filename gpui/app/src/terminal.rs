//! Interactive PTY terminal backed by `portable-pty` and `vt100`, matching Morsel's PTY architecture.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    div, prelude::*, px, rgba, AnyElement, App, Context, CursorStyle, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, MouseButton, SharedString, Window,
};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};

use crate::style::{mono_font, theme};

struct PtyHandle {
    writer: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
}

pub struct PtyTerminal {
    pub id: u64,
    pub title: String,
    pub shell: String,
    pub cwd: PathBuf,
    pub focus_handle: FocusHandle,
    parser: Arc<Mutex<vt100::Parser>>,
    pty: Option<Arc<PtyHandle>>,
    dirty: Arc<AtomicBool>,
    alive: Arc<AtomicBool>,
    rows: u16,
    cols: u16,
}

impl Focusable for PtyTerminal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn resolve_shell_command(shell: &str, cwd: &PathBuf) -> CommandBuilder {
    let mut cmd = match shell {
        "cmd" => CommandBuilder::new("cmd.exe"),
        "bash" => CommandBuilder::new("bash"),
        "powershell" => {
            let mut c = CommandBuilder::new("powershell.exe");
            c.arg("-NoLogo");
            c
        }
        _ => {
            #[cfg(target_os = "windows")]
            {
                let mut c = CommandBuilder::new("powershell.exe");
                c.arg("-NoLogo");
                c
            }
            #[cfg(not(target_os = "windows"))]
            {
                let prog = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
                CommandBuilder::new(prog)
            }
        }
    };
    if cwd.is_dir() {
        cmd.cwd(cwd);
    }
    cmd
}

impl PtyTerminal {
    pub fn new(id: u64, shell: &str, cwd: PathBuf, cx: &mut Context<Self>) -> Self {
        let rows = 14;
        let cols = 100;
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 1000)));
        let dirty = Arc::new(AtomicBool::new(true));
        let alive = Arc::new(AtomicBool::new(false));

        let mut term = Self {
            id,
            title: format!("{shell} #{id}"),
            shell: shell.to_string(),
            cwd,
            focus_handle: cx.focus_handle(),
            parser,
            pty: None,
            dirty,
            alive,
            rows,
            cols,
        };
        term.spawn_pty(cx);
        term
    }

    pub fn spawn_pty(&mut self, cx: &mut Context<Self>) {
        self.kill();

        let pty_system = native_pty_system();
        let pair = match pty_system.openpty(PtySize {
            rows: self.rows,
            cols: self.cols,
            pixel_width: 0,
            pixel_height: 0,
        }) {
            Ok(p) => p,
            Err(e) => {
                if let Ok(mut p) = self.parser.lock() {
                    p.process(format!("Failed to open PTY: {e}\r\n").as_bytes());
                }
                return;
            }
        };

        let cmd = resolve_shell_command(&self.shell, &self.cwd);
        let mut child = match pair.slave.spawn_command(cmd) {
            Ok(c) => c,
            Err(e) => {
                if let Ok(mut p) = self.parser.lock() {
                    p.process(format!("Failed to spawn {}: {e}\r\n", self.shell).as_bytes());
                }
                return;
            }
        };

        let killer = child.clone_killer();
        let Ok(mut reader) = pair.master.try_clone_reader() else {
            return;
        };
        let Ok(writer) = pair.master.take_writer() else {
            return;
        };

        let handle = Arc::new(PtyHandle {
            writer: Mutex::new(writer),
            master: Mutex::new(pair.master),
            killer: Mutex::new(killer),
        });
        self.pty = Some(handle);
        self.alive.store(true, Ordering::Relaxed);
        self.dirty.store(true, Ordering::Relaxed);

        let parser = Arc::clone(&self.parser);
        let dirty = Arc::clone(&self.dirty);
        let alive = Arc::clone(&self.alive);

        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if let Ok(mut p) = parser.lock() {
                            p.process(&buf[..n]);
                        }
                        dirty.store(true, Ordering::Relaxed);
                    }
                }
            }
            let _ = child.wait();
            if let Ok(mut p) = parser.lock() {
                p.process(b"\r\n[process exited]\r\n");
            }
            dirty.store(true, Ordering::Relaxed);
            alive.store(false, Ordering::Relaxed);
        });

        let dirty_poll = Arc::clone(&self.dirty);
        let alive_poll = Arc::clone(&self.alive);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(24))
                    .await;
                if dirty_poll.swap(false, Ordering::Relaxed) {
                    let ok = this.update(cx, |_, cx| cx.notify()).is_ok();
                    if !ok {
                        break;
                    }
                }
                if !alive_poll.load(Ordering::Relaxed) {
                    let _ = this.update(cx, |_, cx| cx.notify());
                    break;
                }
            }
        })
        .detach();
    }

    pub fn write_bytes(&self, bytes: &[u8]) {
        if let Some(pty) = &self.pty {
            if let Ok(mut w) = pty.writer.lock() {
                let _ = w.write_all(bytes);
                let _ = w.flush();
            }
        }
    }

    pub fn write_command(&self, cmd: &str) {
        self.write_bytes(format!("{cmd}\r").as_bytes());
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if let Ok(mut p) = self.parser.lock() {
            *p = vt100::Parser::new(self.rows, self.cols, 1000);
        }
        self.write_bytes(b"\x0c");
        cx.notify();
    }

    pub fn kill(&mut self) {
        if let Some(pty) = self.pty.take() {
            if let Ok(mut k) = pty.killer.lock() {
                let _ = k.kill();
            }
        }
        self.alive.store(false, Ordering::Relaxed);
    }

    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if let Ok(mut p) = self.parser.lock() {
            *p = vt100::Parser::new(self.rows, self.cols, 1000);
        }
        self.spawn_pty(cx);
        cx.notify();
    }

    pub fn resize_pty(&mut self, rows: u16, cols: u16) {
        let rows = rows.max(4);
        let cols = cols.max(20);
        if rows == self.rows && cols == self.cols {
            return;
        }
        self.rows = rows;
        self.cols = cols;
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(rows, cols);
        }
        if let Some(pty) = &self.pty {
            if let Ok(m) = pty.master.lock() {
                let _ = m.resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                });
            }
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.platform {
            match ks.key.as_str() {
                "c" => self.write_bytes(b"\x03"),
                "d" => self.write_bytes(b"\x04"),
                "l" => self.clear(cx),
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            self.write_bytes(text.as_bytes());
                        }
                    }
                }
                _ => {}
            }
            return;
        }

        match ks.key.as_str() {
            "enter" => self.write_bytes(b"\r"),
            "backspace" => self.write_bytes(b"\x7f"),
            "tab" => self.write_bytes(b"\t"),
            "escape" => self.write_bytes(b"\x1b"),
            "up" => self.write_bytes(b"\x1b[A"),
            "down" => self.write_bytes(b"\x1b[B"),
            "right" => self.write_bytes(b"\x1b[C"),
            "left" => self.write_bytes(b"\x1b[D"),
            "home" => self.write_bytes(b"\x1b[H"),
            "end" => self.write_bytes(b"\x1b[F"),
            "delete" => self.write_bytes(b"\x1b[3~"),
            _ => {
                if let Some(ch) = &ks.key_char {
                    self.write_bytes(ch.as_bytes());
                }
            }
        }
    }
}

fn vt_color_to_rgba(color: vt100::Color, default_fg: u32) -> u32 {
    match color {
        vt100::Color::Default => default_fg,
        vt100::Color::Idx(i) => match i {
            0 => 0x1e1e1eff,
            1 => 0xef4444ff,
            2 => 0x22c55eff,
            3 => 0xeab308ff,
            4 => 0x3b82f6ff,
            5 => 0xc084fcff,
            6 => 0x06b6d4ff,
            7 => 0xe5e7ebff,
            8 => 0x6b7280ff,
            9 => 0xf87171ff,
            10 => 0x4ade80ff,
            11 => 0xfacc15ff,
            12 => 0x60a5faff,
            13 => 0xd8b4feff,
            14 => 0x22d3eeff,
            _ => 0xffffffff,
        },
        vt100::Color::Rgb(r, g, b) => {
            ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | 0xff
        }
    }
}

impl Render for PtyTerminal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let focused = self.focus_handle.is_focused(window);
        let mono = mono_font().family;

        let mut row_elements: Vec<AnyElement> = Vec::new();
        if let Ok(guard) = self.parser.lock() {
            let screen = guard.screen();
            let (rows, cols) = screen.size();
            let (cur_row, cur_col) = screen.cursor_position();

            for r in 0..rows {
                let mut spans: Vec<AnyElement> = Vec::new();
                let mut run_text = String::new();
                let mut run_color = t.fg;

                for c in 0..cols {
                    let is_cursor = focused && r == cur_row && c == cur_col;
                    let cell = screen.cell(r, c);
                    let ch = cell
                        .map(|ce| {
                            let s = ce.contents();
                            if s.is_empty() { " ".to_string() } else { s }
                        })
                        .unwrap_or_else(|| " ".to_string());
                    let fg = cell
                        .map(|ce| vt_color_to_rgba(ce.fgcolor(), t.fg))
                        .unwrap_or(t.fg);

                    if is_cursor {
                        if !run_text.is_empty() {
                            spans.push(
                                div()
                                    .text_color(rgba(run_color))
                                    .child(std::mem::take(&mut run_text))
                                    .into_any_element(),
                            );
                        }
                        spans.push(
                            div()
                                .bg(rgba(t.accent))
                                .text_color(rgba(t.fg_inverse))
                                .child(ch)
                                .into_any_element(),
                        );
                    } else {
                        if fg != run_color && !run_text.is_empty() {
                            spans.push(
                                div()
                                    .text_color(rgba(run_color))
                                    .child(std::mem::take(&mut run_text))
                                    .into_any_element(),
                            );
                        }
                        run_color = fg;
                        run_text.push_str(&ch);
                    }
                }
                if !run_text.is_empty() {
                    let trimmed = run_text.trim_end();
                    if !trimmed.is_empty() {
                        spans.push(
                            div()
                                .text_color(rgba(run_color))
                                .child(trimmed.to_string())
                                .into_any_element(),
                        );
                    }
                }

                row_elements.push(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .h(px(17.0))
                        .font_family(mono.clone())
                        .text_size(px(12.5))
                        .children(if spans.is_empty() {
                            vec![div().child(" ").into_any_element()]
                        } else {
                            spans
                        })
                        .into_any_element(),
                );
            }
        }

        div()
            .id(SharedString::from(format!("pty-term-{}", self.id)))
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p(px(10.0))
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(Self::on_key_down))
            .children(row_elements)
    }
}
