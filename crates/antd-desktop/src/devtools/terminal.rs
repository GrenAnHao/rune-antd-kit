//! Interactive ANSI-capable [`TerminalPanel`] (`CommandConsole`) with built-in demo commands
//! (`help`, `status`, `cargo check`, `ls`, `cat <file>`, `env`, `metrics`, `clear`),
//! `Up`/`Down` command history recall, and a static cursor (**strict `0 FPS` idle — no blink timer**).

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{
    Cursor, El, InputPressHandler, Key, KeyHandler, ScrollSpec, Span, StateAccess, TextEdit,
    TextStyle, Tx, TxHandler, col, el, row, text, text_input,
};

use super::log_viewer::{parse_ansi_sgr, strip_ansi_fast};
use super::{ansi_color, dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::locale::DesktopLocale;

/// One output line inside [`TerminalPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalLine {
    pub text: String,
    pub is_command: bool,
}

impl TerminalLine {
    pub fn output(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_command: false,
        }
    }

    pub fn command(cmd: impl Into<String>) -> Self {
        Self {
            text: cmd.into(),
            is_command: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TerminalUiState {
    pub lines: Vec<TerminalLine>,
    pub input: TextEdit,
    pub history: Vec<String>,
    pub history_idx: Option<usize>,
    pub history_draft: String,
    pub copied: bool,
}

/// Semantic sub-parts exposed by [`TerminalPanel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TerminalPart {
    Root,
    Header,
    Output,
    Prompt,
}

pub type TerminalCommandFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;

/// Interactive ANSI terminal / command console with strict `0-FPS` idle cursor.
pub struct TerminalPanel {
    key: String,
    title: Option<String>,
    prompt: String,
    initial_lines: Vec<TerminalLine>,
    height: f32,
    borderless: bool,
    flex_height: bool,
    on_command: Option<TerminalCommandFn>,
    parts: PartModifiers<TerminalPart>,
}

impl TerminalPanel {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            prompt: "antd-rune ❯".into(),
            initial_lines: default_terminal_banner(),
            height: 280.0,
            borderless: false,
            flex_height: false,
            on_command: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = prompt.into();
        self
    }

    pub fn initial_lines(mut self, lines: Vec<TerminalLine>) -> Self {
        self.initial_lines = lines;
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.0);
        self
    }

    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn flex_height(mut self, flex: bool) -> Self {
        self.flex_height = flex;
        self
    }

    pub fn on_command<S: 'static>(
        mut self,
        f: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        self.on_command = Some(Rc::new(move |sa, cmd, tx| {
            f(sa.downcast::<S>(), cmd, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TerminalPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().devtools;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let host = cx.host().clone();

        let init_lines = self.initial_lines.clone();
        let ui = store.get_or_insert_with(&scope, &self.key, || TerminalUiState {
            lines: init_lines,
            ..TerminalUiState::default()
        });

        let bg = dev_surface(theme);
        let term_bg = if theme.dark { hex(0x0D1117) } else { dev_code_bg(theme) };
        let rec = dev_recessed(theme);

        let make_chip = |key: String, label: String, active: bool, handler: TxHandler| {
            let fill = if active { theme.primary.bg } else { rec };
            let fg = if active {
                ensure_dev_aa(theme.primary.text, fill, theme.dark)
            } else {
                ensure_dev_aa(theme.color_text, fill, theme.dark)
            };
            el().key(key)
                .role("button")
                .label(label.clone())
                .px(7.0)
                .h(21.0)
                .radius(theme.border_radius_sm)
                .fill(fill)
                .border(
                    1.0,
                    if active {
                        theme.primary.border
                    } else {
                        theme.color_border_secondary
                    },
                )
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center()
                .on_press(handler)
                .child(
                    text(label)
                        .font(TextStyle::new(10.0, 400.0).mono().lh(13.0))
                        .color(fg),
                )
        };

        let mut quick_chips = row().gap(4.0).flex_wrap().center_y();
        for cmd in ["help", "status", "cargo check", "ls", "metrics"] {
            let st_q = store.clone();
            let sc_q = scope.clone();
            let k_q = self.key.clone();
            let on_cmd = self.on_command.clone();
            let cmd_s = cmd.to_owned();
            quick_chips = quick_chips.child(make_chip(
                format!("{}/quick-{}", self.key, cmd.replace(' ', "-")),
                cmd.into(),
                false,
                TxHandler::from_erased(move |sa, tx| {
                    execute_in_store(&st_q, &sc_q, &k_q, &cmd_s);
                    if let Some(cb) = &on_cmd {
                        cb(sa, cmd_s.clone(), tx);
                    }
                }),
            ));
        }

        let plain_dump = ui
            .lines
            .iter()
            .map(|l| strip_ansi_fast(&l.text))
            .collect::<Vec<_>>()
            .join("\n");
        let h_cp = host.clone();
        let st_cp = store.clone();
        let sc_cp = scope.clone();
        let k_cp = self.key.clone();
        let st_cl = store.clone();
        let sc_cl = scope.clone();
        let k_cl = self.key.clone();

        let idle_bg = alpha_over(theme.success.base.alpha(if theme.dark { 0.16 } else { 0.12 }), bg);
        let idle_badge = el()
            .px(6.0)
            .h(19.0)
            .radius(theme.border_radius_sm)
            .fill(idle_bg)
            .center()
            .child(
                text(loc.term_idle_badge.clone())
                    .font(TextStyle::new(9.5, 700.0).mono().lh(12.0))
                    .color(ensure_dev_aa(theme.success.base, idle_bg, theme.dark)),
            );

        let header = self.parts.apply_part(TerminalPart::Header, row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .fill(bg)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                .child(
                    row()
                        .gap(8.0)
                        .flex_wrap()
                        .center_y()
                        .child(
                            AntIcon::new(&core_icons::CODE)
                                .size(13.0)
                                .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark))
                                .build(cx),
                        )
                        .child(
                            text(self.title.unwrap_or_else(|| loc.term_title.clone()))
                                .font(TextStyle::new(11.5, 600.0).lh(15.0))
                                .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
                        )
                        .child(quick_chips),
                )
                .child(
                    row()
                        .gap(5.0)
                        .center_y()
                        .child(idle_badge)
                        .child(make_chip(
                            format!("{}/copy", self.key),
                            if ui.copied {
                                loc.term_copied.clone()
                            } else {
                                loc.term_copy.clone()
                            },
                            ui.copied,
                            TxHandler::from_erased(move |_, tx| {
                                let _ = h_cp.request_write_clipboard(&plain_dump, tx);
                                st_cp.update(&sc_cp, &k_cp, TerminalUiState::default, |u| {
                                    u.copied = true;
                                });
                            }),
                        ))
                        .child(make_chip(
                            format!("{}/clear", self.key),
                            loc.term_clear.clone(),
                            false,
                            TxHandler::from_erased(move |_, _tx| {
                                st_cl.update(&sc_cl, &k_cl, TerminalUiState::default, |u| {
                                    u.lines.clear();
                                    u.copied = false;
                                });
                            }),
                        )),
                ), theme);

        let mut out_col = col().w_full().min_w(0.0).px(12.0).py(8.0).gap(2.0);
        for (i, line) in ui.lines.iter().enumerate() {
            let parsed = parse_ansi_sgr(&line.text);
            let mut full = String::new();
            let mut spans = Vec::new();
            for seg in parsed {
                let start = full.len();
                full.push_str(&seg.text);
                let end = full.len();
                if start < end {
                    let mut sp = Span::new(start, end);
                    if let Some(code) = seg.fg {
                        sp = sp.color(ensure_dev_aa(ansi_color(code, theme.dark), term_bg, theme.dark));
                    }
                    if seg.bold {
                        sp = sp.weight(700.0);
                    }
                    spans.push(sp);
                }
            }
            let base_fg = if line.is_command {
                ensure_dev_aa(hex(if theme.dark { 0x79C0FF } else { 0x0550AE }), term_bg, theme.dark)
            } else {
                ensure_dev_aa(theme.color_text, term_bg, theme.dark)
            };
            out_col = out_col.child(
                text(full)
                    .key(format!("{}/line-{i}", self.key))
                    .font(TextStyle::new(11.5, 400.0).mono().lh(17.5))
                    .color(base_fg)
                    .spans(spans)
                    .wrap(),
            );
        }

        let mut output = col()
            .key(format!("{}/output", self.key))
            .w_full()
            .min_w(0.0)
            .fill(term_bg)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(out_col);
        output = if self.flex_height {
            output.grow(1.0).min_h(0.0)
        } else {
            output.h(self.height)
        };
        let output_part = self.parts.apply_part(TerminalPart::Output, output, theme);

        // Prompt bar with static block caret (strict 0 FPS idle — no blink timer!)
        let input_key = format!("{}/input", self.key);
        let input_focus = input_key.clone();
        let st_in = store.clone();
        let sc_in = scope.clone();
        let k_in = self.key.clone();
        let on_cmd = self.on_command.clone();
        let prompt_fg = ensure_dev_aa(
            hex(if theme.dark { 0x56D364 } else { 0x1A7F37 }),
            term_bg,
            theme.dark,
        );

        let term_init = cx.resolve_pooled_text_edit(&input_key, &ui.input);
        let pool_lens = cx.pooled_text_edit_lens(&input_key, term_init.clone());
        let has_pool = pool_lens.is_some();
        let lens_k = pool_lens.clone();
        let ik_k = input_key.clone();
        let (st_chg, sc_chg, k_chg, ik_chg) = (
            st_in.clone(),
            sc_in.clone(),
            k_in.clone(),
            input_key.clone(),
        );
        let mut field = text_input(&term_init, TextStyle::new(12.0, 400.0).mono().lh(17.0))
            .key(input_key.clone())
            .label(loc.term_title.clone())
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .color(ensure_dev_aa(theme.color_text, term_bg, theme.dark))
            .caret(prompt_fg, theme.primary.base.alpha(0.24))
            .placeholder(loc.term_placeholder.clone(), theme.color_text_placeholder)
            .focusable(true)
            .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                tx.focus(&input_focus, false);
                !has_pool
            }))
            .on_input_key_handler(KeyHandler::from_erased(move |mut sa, ev, tx| {
                match ev.key {
                    Key::Enter => {
                        let submitted = if let Some(lens) = &lens_k
                            && let Some(ed) = lens.try_call(sa.reborrow())
                        {
                            let s = ed.text.trim().to_owned();
                            ed.clear();
                            s
                        } else {
                            let mut s = String::new();
                            st_in.update(&sc_in, &k_in, TerminalUiState::default, |u| {
                                s = u.input.text.trim().to_owned();
                            });
                            s
                        };
                        antd_primitives::write_slot_text(&st_in, &sc_in, &ik_k, "");
                        st_in.update(&sc_in, &k_in, TerminalUiState::default, |u| {
                            u.input.clear();
                            u.history_idx = None;
                            u.history_draft.clear();
                        });
                        if !submitted.is_empty() {
                            execute_in_store(&st_in, &sc_in, &k_in, &submitted);
                            if let Some(cb) = &on_cmd {
                                cb(sa, submitted, tx);
                            }
                        }
                        return true;
                    }
                    Key::Up => {
                        let mut next_txt = None;
                        st_in.update(&sc_in, &k_in, TerminalUiState::default, |u| {
                            if u.history.is_empty() {
                                return;
                            }
                            let next = match u.history_idx {
                                None => {
                                    u.history_draft = u.input.text.clone();
                                    u.history.len() - 1
                                }
                                Some(i) => i.saturating_sub(1),
                            };
                            u.history_idx = Some(next);
                            u.input = TextEdit::new(u.history[next].clone());
                            next_txt = Some(u.history[next].clone());
                        });
                        if let Some(t) = next_txt {
                            antd_primitives::write_slot_text(&st_in, &sc_in, &ik_k, &t);
                            if let Some(lens) = &lens_k
                                && let Some(ed) = lens.try_call(sa.reborrow())
                            {
                                *ed = TextEdit::new(t);
                            }
                        }
                        return true;
                    }
                    Key::Down => {
                        let mut next_txt = None;
                        st_in.update(&sc_in, &k_in, TerminalUiState::default, |u| {
                            if let Some(i) = u.history_idx {
                                if i + 1 < u.history.len() {
                                    u.history_idx = Some(i + 1);
                                    u.input = TextEdit::new(u.history[i + 1].clone());
                                    next_txt = Some(u.history[i + 1].clone());
                                } else {
                                    u.history_idx = None;
                                    u.input = TextEdit::new(u.history_draft.clone());
                                    next_txt = Some(u.history_draft.clone());
                                }
                            }
                        });
                        if let Some(t) = next_txt {
                            antd_primitives::write_slot_text(&st_in, &sc_in, &ik_k, &t);
                            if let Some(lens) = &lens_k
                                && let Some(ed) = lens.try_call(sa.reborrow())
                            {
                                *ed = TextEdit::new(t);
                            }
                        }
                        return true;
                    }
                    _ => {}
                }
                if has_pool {
                    return false;
                }
                let mut handled = false;
                st_in.update(&sc_in, &k_in, TerminalUiState::default, |u| {
                    if crate::devtools::text_edit_step(&mut u.input, ev) {
                        u.history_idx = None;
                        tx.instant();
                        handled = true;
                    }
                });
                handled
            }));
        if let Some(lens) = pool_lens {
            let lc = lens.clone();
            field = field
                .on_edit_handler(lens)
                .on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    if let Some(ed) = lc.try_call(sa.reborrow()) {
                        antd_primitives::mirror_slot_edit(&st_chg, &sc_chg, &ik_chg, ed);
                        let snap = ed.clone();
                        st_chg.update(&sc_chg, &k_chg, TerminalUiState::default, |u| {
                            u.input = snap;
                            u.history_idx = None;
                        });
                        tx.instant();
                    }
                }));
        }

        let prompt_bar = self.parts.apply_part(TerminalPart::Prompt, row()
                .w_full()
                .px(12.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .fill(term_bg)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
                .child(
                    text(self.prompt)
                        .font(TextStyle::new(11.5, 700.0).mono().lh(16.0))
                        .color(prompt_fg),
                )
                .child(field)
                .child(el().w(6.0).h(13.0).fill(prompt_fg.alpha(0.55)).radius(1.0)), theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .fill(bg)
            .clip_rounded(theme.border_radius_lg)
            .child(header)
            .child(output_part)
            .child(prompt_bar);
        if !self.borderless {
            root = root
                .radius(theme.border_radius_lg)
                .border(1.0, theme.color_border_secondary);
        }
        if self.flex_height {
            root = root.grow(1.0).h_full().min_h(0.0);
        }
        self.parts.apply_root(root, theme)
    }
}

/// Canonical alias matching developer-tools naming conventions.
pub type CommandConsole = TerminalPanel;

fn execute_in_store(
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    key: &str,
    raw_cmd: &str,
) {
    let cmd = raw_cmd.trim();
    store.update(scope, key, TerminalUiState::default, |u| {
        u.copied = false;
        if u.history.last().map(String::as_str) != Some(cmd) {
            u.history.push(cmd.to_owned());
        }
        if cmd.eq_ignore_ascii_case("clear") {
            u.lines.clear();
            return;
        }
        u.lines.push(TerminalLine::command(format!("$ {cmd}")));
        for out_line in eval_builtin_command(cmd) {
            u.lines.push(TerminalLine::output(out_line));
        }
    });
}

/// Evaluates built-in deterministic demo shell commands with ANSI SGR styling.
pub fn eval_builtin_command(cmd: &str) -> Vec<String> {
    let lower = cmd.trim().to_ascii_lowercase();
    if lower == "help" {
        return vec![
            "\x1b[1;36mAvailable commands:\x1b[0m".into(),
            "  help         Show this command index".into(),
            "  status       Show git working tree status".into(),
            "  cargo check  Run simulated workspace check summary".into(),
            "  ls           List workspace crate directories".into(),
            "  cat <file>   Print sample file snippet (Cargo.toml, lib.rs)".into(),
            "  env          Inspect runtime environment variables".into(),
            "  metrics      Show GPU frame budget & idle telemetry".into(),
            "  clear        Clear terminal scrollback".into(),
        ];
    }
    if lower == "status" || lower == "git status" {
        return vec![
            "On branch \x1b[1;32mmain\x1b[0m".into(),
            "Changes staged / modified:".into(),
            "  \x1b[33mM\x1b[0m  crates/antd-desktop/src/devtools/diff_viewer/render.rs".into(),
            "  \x1b[33mM\x1b[0m  crates/antd-desktop/src/devtools/log_viewer/render.rs".into(),
            "  \x1b[32mA\x1b[0m  crates/antd-desktop/src/devtools/terminal.rs".into(),
            "  \x1b[32mA\x1b[0m  crates/antd-desktop/src/devtools/diagnostics.rs".into(),
        ];
    }
    if lower.starts_with("cargo check") {
        return vec![
            "\x1b[1;32m    Checking\x1b[0m antd-tokens v0.1.0".into(),
            "\x1b[1;32m    Checking\x1b[0m antd-primitives v0.1.0".into(),
            "\x1b[1;32m    Checking\x1b[0m antd-desktop v0.1.0".into(),
            "\x1b[1;32m    Checking\x1b[0m antd-rune v0.1.0".into(),
            "\x1b[1;32m    Finished\x1b[0m `dev` profile in 1.42s (0 warnings, 0 errors)".into(),
        ];
    }
    if lower == "ls" || lower.starts_with("ls ") {
        return vec![
            "\x1b[1;34mCargo.toml\x1b[0m   \x1b[1;34mcrates/\x1b[0m   \x1b[1;34mexamples/\x1b[0m   \x1b[1;34mtools/\x1b[0m".into(),
            "crates/antd-desktop/src/devtools/{diff_viewer,log_viewer,json_tree,kv_editor,kanban,file_tree,terminal,diagnostics}".into(),
        ];
    }
    if let Some(arg) = cmd.trim().strip_prefix("cat ") {
        let name = arg.trim();
        return if name.contains("Cargo.toml") {
            vec![
                "[package]".into(),
                "name = \"antd-desktop\"".into(),
                "edition = \"2024\"".into(),
                "description = \"Native desktop IDE & productivity widgets for antd-rune\"".into(),
            ]
        } else {
            vec![
                format!("\x1b[90m// Preview: {name}\x1b[0m"),
                "pub use devtools::{DiffViewer, LogViewer, JsonTree, KeyValueEditor, KanbanBoard, FileTree, TerminalPanel, DiagnosticsPanel};".into(),
            ]
        };
    }
    if lower == "env" {
        return vec![
            "ANTD_RENDER_BACKEND=\x1b[32mDX12\x1b[0m".into(),
            "ANTD_IDLE_TARGET_FPS=\x1b[32m0\x1b[0m".into(),
            "RUST_LOG=\x1b[33minfo,antd_desktop=debug\x1b[0m".into(),
            "APP_ENV=production".into(),
        ];
    }
    if lower == "metrics" {
        return vec![
            "Renderer:      \x1b[1;36mRune GPU (DX12)\x1b[0m".into(),
            "Idle FPS:      \x1b[1;32m0 FPS\x1b[0m (no blink timers, no spin polling)".into(),
            "Log Cache:     100,000 rows · 1 byte/row LogLevelIndex".into(),
            "Unsafe blocks: \x1b[1;32m0\x1b[0m (#![forbid(unsafe_code)])".into(),
        ];
    }
    vec![format!(
        "\x1b[31mcommand not found:\x1b[0m {cmd} (type \x1b[1;36mhelp\x1b[0m for built-in commands)"
    )]
}

fn default_terminal_banner() -> Vec<TerminalLine> {
    vec![
        TerminalLine::output(
            "\x1b[1;36mAnt Design Rune Dev Console\x1b[0m · DX12 · \x1b[1;32m0 FPS idle\x1b[0m (static cursor)",
        ),
        TerminalLine::output(
            "Type \x1b[1;33mhelp\x1b[0m, \x1b[1;33mstatus\x1b[0m, \x1b[1;33mcargo check\x1b[0m, \x1b[1;33mls\x1b[0m, \x1b[1;33mcat Cargo.toml\x1b[0m, \x1b[1;33menv\x1b[0m, or \x1b[1;33mmetrics\x1b[0m.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_commands_return_ansi_output() {
        let h = eval_builtin_command("help");
        assert!(h.iter().any(|l| l.contains("cargo check")));
        let m = eval_builtin_command("metrics");
        assert!(m.iter().any(|l| l.contains("0 FPS")));
        let u = eval_builtin_command("unknown_cmd");
        assert!(u[0].contains("command not found"));
    }
}
