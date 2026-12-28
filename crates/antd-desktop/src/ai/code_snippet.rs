//! Standalone syntax-highlighted [`CodeBlock`] (built directly on [`BlockChrome`]) and
//! single-line copyable command [`Snippet`].

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use rune::{
    Color, El, Family, ScrollSpec, Shadow, Span, TextStyle, Tx, TxHandler, col, row, text,
};
use rune_kit_core::syntax::{Highlighter, Paint, SyntaxTheme};

use super::action_icon::{ActionIcon, ActionIconSize, ActionIconVariant};
use super::hash_text;
use crate::locale::DesktopLocale;
use crate::markdown::{
    BlockChrome, BlockChromePart, BlockCopyFn, BlockExpandChangeFn, BlockVariant,
    format_block_title,
};

#[derive(Clone, Debug, Default)]
struct CodeBlockUiState {
    show_line_numbers: Option<bool>,
    wrap_lines: Option<bool>,
}

/// Syntax-highlighted code viewer built directly on the universal [`BlockChrome`] container,
/// reusing `rune-kit-core`'s 190-language lexer and Ant Design light/dark syntax theme.
pub struct CodeBlock {
    key: String,
    code: String,
    language: String,
    title: Option<String>,
    variant: BlockVariant,
    full_featured: bool,
    collapsible: Option<bool>,
    default_expand: bool,
    expanded: Option<bool>,
    show_line_numbers: bool,
    allow_line_number_toggle: bool,
    wrap_lines: bool,
    allow_wrap_toggle: bool,
    copyable: bool,
    shadow: bool,
    max_height: Option<f32>,
    font_size: Option<f32>,
    extra_actions: Vec<El>,
    on_copy: Option<BlockCopyFn>,
    on_expand_change: Option<BlockExpandChangeFn>,
    parts: PartModifiers<BlockChromePart>,
}

impl CodeBlock {
    pub fn new(key: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            code: code.into(),
            language: "text".into(),
            title: None,
            variant: BlockVariant::Filled,
            full_featured: true,
            collapsible: None,
            default_expand: true,
            expanded: None,
            show_line_numbers: true,
            allow_line_number_toggle: true,
            wrap_lines: false,
            allow_wrap_toggle: true,
            copyable: true,
            shadow: false,
            max_height: None,
            font_size: None,
            extra_actions: Vec::new(),
            on_copy: None,
            on_expand_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = lang.into();
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        let t = title.into();
        self.title = (!t.trim().is_empty()).then_some(t);
        self
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn full_featured(mut self, enabled: bool) -> Self {
        self.full_featured = enabled;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = Some(collapsible);
        self
    }

    pub fn default_expand(mut self, expanded: bool) -> Self {
        self.default_expand = expanded;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn line_numbers(mut self, show: bool) -> Self {
        self.show_line_numbers = show;
        self
    }

    pub fn allow_line_number_toggle(mut self, allow: bool) -> Self {
        self.allow_line_number_toggle = allow;
        self
    }

    pub fn wrap_lines(mut self, wrap: bool) -> Self {
        self.wrap_lines = wrap;
        self
    }

    pub fn allow_wrap_toggle(mut self, allow: bool) -> Self {
        self.allow_wrap_toggle = allow;
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn max_height(mut self, h: f32) -> Self {
        self.max_height = (h.is_finite() && h > 40.0).then_some(h);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = (size.is_finite() && size >= 10.0).then_some(size);
        self
    }

    pub fn extra_action(mut self, action: El) -> Self {
        self.extra_actions.push(action);
        self
    }

    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(move |sa, code, tx| f(sa.downcast::<S>(), code, tx)));
        self
    }

    pub fn on_expand_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_expand_change = Some(Rc::new(move |sa, exp, tx| {
            f(sa.downcast::<S>(), exp, tx)
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BlockChromePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<CodeBlockUiState>(&scope, &self.key)
            .unwrap_or_default();
        let show_ln = ui.show_line_numbers.unwrap_or(self.show_line_numbers);
        let wrap = ui.wrap_lines.unwrap_or(self.wrap_lines);

        let title = format_block_title(&self.language, self.title.as_deref());
        let icon_src = if self.title.is_some() {
            &core_icons::FILE_TEXT
        } else {
            &core_icons::CODE
        };

        let code_body = render_highlighted_lines(
            theme,
            &self.key,
            &self.code,
            &self.language,
            show_ln,
            wrap,
            self.font_size.unwrap_or(12.5),
            self.max_height,
        );

        let mut chrome = BlockChrome::new(self.key.clone(), title)
            .variant(self.variant)
            .full_featured(self.full_featured)
            .default_expand(self.default_expand)
            .icon(icon_src)
            .language_badge(self.language.clone())
            .copy_text(self.code.clone())
            .copyable(self.copyable)
            .shadow(self.shadow)
            .body(code_body)
            .parts(self.parts);

        if let Some(c) = self.collapsible {
            chrome = chrome.collapsible(c);
        }
        if let Some(exp) = self.expanded {
            chrome = chrome.expanded(exp);
        }
        if let Some(cb) = self.on_copy {
            chrome = chrome.on_copy_any(cb);
        }
        if let Some(cb) = self.on_expand_change {
            chrome = chrome.on_expand_change_any(cb);
        }
        for act in self.extra_actions {
            chrome = chrome.extra_action(act);
        }

        if self.full_featured && self.allow_line_number_toggle {
            let st = store.clone();
            let sc = scope.clone();
            let k = self.key.clone();
            let next_ln = !show_ln;
            let ln_btn = ActionIcon::new(format!("{}/line-numbers", self.key), &core_icons::BAR_CHART)
                .variant(ActionIconVariant::Borderless)
                .size(ActionIconSize::Custom(26.0))
                .icon_size(13.0)
                .active(show_ln)
                .tooltip(if show_ln {
                    loc.hide_line_numbers.clone()
                } else {
                    loc.show_line_numbers.clone()
                })
                .on_press_any(move |_| {
                    st.update(&sc, &k, CodeBlockUiState::default, |s| {
                        s.show_line_numbers = Some(next_ln);
                    });
                })
                .build(cx);
            chrome = chrome.extra_action(ln_btn);
        }

        if self.allow_wrap_toggle {
            let st = store.clone();
            let sc = scope;
            let k = self.key;
            let next_wrap = !wrap;
            let wrap_btn = ActionIcon::new(format!("{k}/wrap"), &core_icons::COLUMN_WIDTH)
                .variant(ActionIconVariant::Borderless)
                .size(ActionIconSize::Custom(26.0))
                .icon_size(13.0)
                .active(wrap)
                .tooltip(if wrap {
                    loc.unwrap_lines.clone()
                } else {
                    loc.wrap_lines.clone()
                })
                .on_press_any(move |_| {
                    st.update(&sc, &k, CodeBlockUiState::default, |s| {
                        s.wrap_lines = Some(next_wrap);
                    });
                })
                .build(cx);
            chrome = chrome.extra_action(wrap_btn);
        }

        chrome.build(cx)
    }
}

#[derive(Clone, Debug, Default)]
struct SnippetUiState {
    copied_hash: Option<u64>,
}

/// Semantic sub-parts exposed by [`Snippet`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SnippetPart {
    Root,
    Prefix,
    Code,
    CopyButton,
}

/// Single-line copyable command/code snippet (e.g., `$ cargo add antd-rune`), sharing
/// [`BlockChrome`] surface math and zero-timer pointer-leave copy reset.
pub struct Snippet {
    key: String,
    content: String,
    prefix: Option<String>,
    language: String,
    variant: BlockVariant,
    copyable: bool,
    shadow: bool,
    on_copy: Option<BlockCopyFn>,
    parts: PartModifiers<SnippetPart>,
}

impl Snippet {
    pub fn new(key: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            content: content.into(),
            prefix: Some("$".into()),
            language: "sh".into(),
            variant: BlockVariant::Filled,
            copyable: true,
            shadow: false,
            on_copy: None,
            parts: PartModifiers::new(),
        }
    }

    /// Sets the leading prompt symbol (pass `""` to hide; excluded from clipboard copy).
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        let p = prefix.into();
        self.prefix = (!p.is_empty()).then_some(p);
        self
    }

    pub fn no_prefix(mut self) -> Self {
        self.prefix = None;
        self
    }

    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = lang.into();
        self
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(move |sa, code, tx| f(sa.downcast::<S>(), code, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SnippetPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let trimmed = self.content.trim().to_owned();
        let content_hash = hash_text(&trimmed);
        let mut ui = store
            .get::<SnippetUiState>(&scope, &self.key)
            .unwrap_or_default();
        if ui.copied_hash.is_some_and(|h| h != content_hash) {
            ui.copied_hash = None;
            store.update(&scope, &self.key, SnippetUiState::default, |s| {
                s.copied_hash = None;
            });
        }
        let is_copied = ui.copied_hash == Some(content_hash);

        let (outer_fill, _, border_color) =
            crate::markdown::block_chrome_surfaces(theme, self.variant);
        let font = TextStyle::new(13.0, 450.0).lh(20.0).family(Family::Mono);
        let syntax_theme = crate::markdown::build_markdown_syntax_theme(theme);
        let spans = highlight_line_spans(&self.language, &trimmed, &syntax_theme);

        let mut code_row = row()
            .grow(1.0)
            .min_w(0.0)
            .gap(8.0)
            .center_y()
            .clip_x();

        if let Some(pref) = self.prefix {
            let p_el = text(pref)
                .font(font)
                .color(theme.color_text_tertiary)
                .shrink_by(0.0);
            code_row = code_row.child(self.parts.apply_part(SnippetPart::Prefix, p_el, theme));
        }

        let code_el = text(trimmed.clone())
            .font(font)
            .color(theme.color_text)
            .spans(spans)
            .selectable(true)
            .selection_color(theme.primary.base.alpha(0.24))
            .truncate()
            .grow(1.0)
            .min_w(0.0);
        code_row = code_row.child(self.parts.apply_part(SnippetPart::Code, code_el, theme));

        let mut root = row()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .h(38.0)
            .pl(12.0)
            .pr(6.0)
            .gap(8.0)
            .center_y()
            .radius(theme.border_radius_lg)
            .child(code_row);

        match self.variant {
            BlockVariant::Filled => {
                root = root.fill(outer_fill);
            }
            BlockVariant::Outlined => {
                root = root.fill(outer_fill).border(1.0, border_color).border_layout();
            }
            BlockVariant::Borderless => {
                root = root.pl(0.0).pr(0.0);
            }
        }
        if self.shadow && self.variant != BlockVariant::Borderless {
            root = root.box_shadow(Shadow {
                y: 2.0,
                blur: 8.0,
                color: Color::BLACK.alpha(if theme.dark { 0.30 } else { 0.06 }),
                ..Shadow::default()
            });
        }

        if is_copied {
            let st = store.clone();
            let sc = scope.clone();
            let k = self.key.clone();
            root = root.on_hover_change_any(move |entered, tx| {
                if !entered {
                    st.update(&sc, &k, SnippetUiState::default, |s| {
                        s.copied_hash = None;
                    });
                } else {
                    tx.live_only();
                }
            });
        }

        if self.copyable {
            let host = cx.host().clone();
            let st = store;
            let sc = scope;
            let k = self.key.clone();
            let cb = self.on_copy;
            let copy_text = trimmed;
            let copy_btn = ActionIcon::new(
                format!("{}/copy", self.key),
                if is_copied {
                    &core_icons::CHECK
                } else {
                    &core_icons::COPY
                },
            )
            .variant(ActionIconVariant::Borderless)
            .size(ActionIconSize::Small)
            .color(if is_copied {
                theme.success.text
            } else {
                theme.color_text_secondary
            })
            .tooltip(if is_copied {
                loc.copied.clone()
            } else {
                loc.copy.clone()
            })
            .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                let _ = host.request_write_clipboard(&copy_text, tx);
                st.update(&sc, &k, SnippetUiState::default, |s| {
                    s.copied_hash = Some(content_hash);
                });
                if let Some(f) = &cb {
                    f(sa, &copy_text, tx);
                }
            }))
            .build(cx);
            root = root.child(
                self.parts
                    .apply_part(SnippetPart::CopyButton, copy_btn, theme),
            );
        }

        self.parts.apply_root(root, theme)
    }
}

/// Renders a compact inline read-only code block used inside `ThoughtChain` step details.
pub(crate) fn render_inline_mono_box(cx: &UiCtx, key: String, code: &str, max_h: f32) -> El {
    let theme = cx.theme();
    let surface = alpha_over(
        theme.color_fill_quaternary,
        if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        },
    );
    let body = render_highlighted_lines(theme, &key, code, "json", false, true, 12.0, Some(max_h));
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .radius(theme.border_radius_sm)
        .fill(surface)
        .border(1.0, theme.color_border_secondary.alpha(0.75))
        .child(body)
}

#[allow(clippy::too_many_arguments)]
fn render_highlighted_lines(
    theme: &AntTheme,
    key: &str,
    code: &str,
    language: &str,
    show_line_numbers: bool,
    wrap_lines: bool,
    font_size: f32,
    max_height: Option<f32>,
) -> El {
    let syntax_theme = crate::markdown::build_markdown_syntax_theme(theme);
    let highlighter = Highlighter::builtin();
    let hl_ranges = highlighter.highlight(Some(language), code);
    let lh = (font_size * 1.58).round();
    let font = TextStyle::new(font_size, 400.0).lh(lh).family(Family::Mono);
    let num_font = theme.font_tabular((font_size - 0.5).max(10.5)).lh(lh).family(Family::Mono);
    let sel_tint = theme.primary.base.alpha(0.24);

    let trimmed_code = code.strip_suffix('\n').unwrap_or(code);
    let lines: Vec<&str> = if trimmed_code.is_empty() {
        vec![""]
    } else {
        trimmed_code.split('\n').collect()
    };
    let digits = lines.len().max(1).to_string().len().max(2);
    let gutter_w = digits as f32 * (font_size * 0.65) + 12.0;

    let mut byte_cursor = 0usize;
    let mut lines_col = col().px(12.0).py(10.0).gap(1.0);
    if wrap_lines {
        lines_col = lines_col.w_full().min_w(0.0);
    }

    for (idx, line_raw) in lines.iter().enumerate() {
        let line_clean = line_raw.strip_suffix('\r').unwrap_or(line_raw);
        let line_start = byte_cursor;
        let line_end = byte_cursor + line_clean.len();
        byte_cursor += line_raw.len() + 1;

        let mut spans = Vec::new();
        for (r, paint) in hl_ranges.iter() {
            if r.end <= line_start || r.start >= line_end {
                continue;
            }
            let s = r.start.saturating_sub(line_start).min(line_clean.len());
            let e = r.end.saturating_sub(line_start).min(line_clean.len());
            if s < e && line_clean.is_char_boundary(s) && line_clean.is_char_boundary(e) {
                let color = match *paint {
                    Paint::Kind(k) => syntax_theme.color(k),
                    Paint::Color(c) => c,
                };
                spans.push(Span::new(s, e).color(color));
            }
        }

        let display_text = if line_clean.is_empty() {
            " ".to_owned()
        } else {
            line_clean.to_owned()
        };
        let mut txt = text(display_text)
            .font(font)
            .color(theme.color_text)
            .selectable(true)
            .selection_color(sel_tint);
        if !spans.is_empty() {
            txt = txt.spans(spans);
        }
        if wrap_lines {
            txt = txt.wrap().wrap_anywhere().grow(1.0).min_w(0.0);
        } else {
            txt = txt.shrink_by(0.0);
        }

        let mut lr = row().gap(12.0);
        if wrap_lines {
            lr = lr.w_full().min_w(0.0);
        }
        if show_line_numbers {
            lr = lr.child(
                row()
                    .w(gutter_w)
                    .shrink_by(0.0)
                    .justify_end()
                    .child(
                        text(format!("{}", idx + 1))
                            .font(num_font)
                            .color(theme.color_text_tertiary)
                            .a11y_hidden(),
                    ),
            );
        }
        lr = lr.child(txt);
        lines_col = lines_col.child(lr);
    }

    let content = if wrap_lines {
        col().w_full().min_w(0.0).child(lines_col)
    } else {
        col().w_full().min_w(0.0).scroll_x().child(lines_col)
    };

    let mut wrapper = col()
        .key(format!("{key}/code-scroll"))
        .w_full()
        .min_w(0.0);
    if let Some(mh) = max_height {
        wrapper = wrapper
            .max_h(mh)
            .clip_y()
            .scroll(ScrollSpec { stick_bottom: false });
    }
    wrapper.child(content)
}

fn highlight_line_spans(language: &str, line: &str, syntax_theme: &SyntaxTheme) -> Vec<Span> {
    if line.is_empty() {
        return Vec::new();
    }
    let hl = Highlighter::builtin().highlight(Some(language), line);
    let mut spans = Vec::new();
    for (r, paint) in hl.iter() {
        let s = r.start.min(line.len());
        let e = r.end.min(line.len());
        if s < e && line.is_char_boundary(s) && line.is_char_boundary(e) {
            let color = match *paint {
                Paint::Kind(k) => syntax_theme.color(k),
                Paint::Color(c) => c,
            };
            spans.push(Span::new(s, e).color(color));
        }
    }
    spans
}

#[allow(dead_code)]
fn _unused_icon_guard(cx: &UiCtx) -> El {
    AntIcon::new(&core_icons::CODE).size(12.0).build(cx)
}
