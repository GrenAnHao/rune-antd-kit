//! Ant Design `Typography`: `Title`, `Text`, `Paragraph`, and `Link` (`General`).
//! (Inline editing & shimmer live in sibling `typography_edit.rs`.)

use std::rc::Rc;
use rune::Color;
use rune::Cursor;
use rune::El;
use rune::el;
use rune::row;
use rune::text;
use crate::context::UiCtx;
use crate::icons::AntIcon;
use crate::primitives::IconSource;
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;
use crate::types::hex;
use crate::types::rgba;
pub use super::typography_edit::{ActionPlacement, EditTrigger, TypographyEditable, TypographyPart};
use super::typography_edit::apply_shimmer_shader;
use super::typography_edit::build_editable_display;
use rune::col;
use rune_headless::Acts;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CopiedState(bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextType {
    #[default]
    Default,
    Secondary,
    Success,
    Warning,
    Danger,
}

impl TextType {
    pub(crate) fn color(self, theme: &AntTheme) -> Color {
        match self {
            Self::Default => theme.color_text,
            Self::Secondary => theme.color_text_secondary,
            Self::Success => theme.success.text,
            Self::Warning => theme.warning.text,
            Self::Danger => theme.error.text,
        }
    }
}

pub(crate) fn wrap_inline_decor(
    mut t: El,
    code: bool,
    keyboard: bool,
    mark: bool,
    theme: &AntTheme,
) -> El {
    if code {
        let (code_bg, code_border) = if theme.dark {
            (rgba(150, 150, 150, 0.14), rgba(150, 150, 150, 0.24))
        } else {
            (rgba(150, 150, 150, 0.10), rgba(100, 100, 100, 0.20))
        };
        t = el()
            .w_fit()
            .h_fit()
            .px(5.0)
            .py(1.0)
            .radius(3.0)
            .fill(code_bg)
            .border(1.0, code_border)
            .center_y()
            .child(t);
    } else if keyboard {
        let (kbd_bg, kbd_border) = if theme.dark {
            (rgba(150, 150, 150, 0.14), theme.color_border)
        } else {
            (rgba(150, 150, 150, 0.06), rgba(100, 100, 100, 0.20))
        };
        t = el()
            .w_fit()
            .h_fit()
            .px(5.0)
            .py(1.0)
            .radius(3.0)
            .fill(kbd_bg)
            .border_sides([1.0, 1.0, 2.0, 1.0], kbd_border)
            .center_y()
            .child(t);
    } else if mark {
        t = el()
            .w_fit()
            .h_fit()
            .px(2.0)
            .radius(2.0)
            .fill(hex(0xFFE58F))
            .center_y()
            .child(t);
    }
    t
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_copy_button(
    key_prefix: &str,
    content_to_copy: String,
    copied_override: Option<bool>,
    icons: (IconSource, IconSource),
    tooltips: Option<(&str, &str)>,
    copy_h: Option<rune::TxHandler>,
    parts: &PartModifiers<TypographyPart>,
    cx: &UiCtx,
) -> El {
    let theme = cx.theme();
    let copy_id = format!("{key_prefix}:{content_to_copy}");
    let is_copied = match copied_override {
        Some(val) => {
            cx.store().set(cx.scope(), &copy_id, CopiedState(val));
            val
        }
        None => cx
            .store()
            .get::<CopiedState>(cx.scope(), &copy_id)
            .is_some_and(|st| st.0),
    };
    let (glyph, icon_color, tip_label) = if is_copied {
        (icons.1, theme.success.base, tooltips.map(|t| t.1))
    } else {
        (icons.0, theme.primary.base, tooltips.map(|t| t.0))
    };
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let host = Rc::clone(cx.host());
    let controlled = copied_override.is_some();
    let copy_id_for_press = copy_id;
    let wrapped_press = rune::TxHandler::from_erased(move |s, tx| {
        tx.copy(content_to_copy.clone());
        let _ = host.write_clipboard_text(&content_to_copy);
        if !controlled {
            store.update(&scope, &copy_id_for_press, CopiedState::default, |st| {
                st.0 = !st.0;
            });
        }
        if let Some(h) = &copy_h {
            h.call(s, tx);
        }
    });
    let btn = el()
        .key(format!("{key_prefix}-copy"))
        .role("button")
        .label(tip_label.unwrap_or("Copy").to_owned())
        .padding(3.0)
        .radius(theme.border_radius_sm)
        .hover_fill(theme.color_fill_secondary)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .on_press(wrapped_press)
        .child(AntIcon::new(glyph).size(13.0).color(icon_color).build(cx));
    let btn = parts.apply_part(TypographyPart::CopyButton, btn, theme);
    if let Some(tip) = tip_label {
        #[cfg(any(feature = "data-display", feature = "__tooltip"))]
        {
            return crate::data_display::Tooltip::new(
                format!("{key_prefix}-copy-tip"),
                tip.to_owned(),
                btn,
            )
            .build(cx);
        }
        #[cfg(not(any(feature = "data-display", feature = "__tooltip")))]
        {
            return btn.help(tip.to_owned());
        }
    }
    btn
}

/// Ant Design heading (`h1` .. `h5`) with inline `editable` and `TypographyPart` support.
pub struct Title {
    key: Option<String>,
    content: String,
    level: u8,
    text_type: TextType,
    italic: bool,
    underline: bool,
    delete: bool,
    disabled: bool,
    mark: bool,
    code: bool,
    ellipsis_lines: Option<usize>,
    editable: Option<TypographyEditable>,
    parts: PartModifiers<TypographyPart>,
}

impl Title {
    pub fn new(content: impl Into<String>, level: u8) -> Self {
        Self {
            key: None,
            content: content.into(),
            level: level.clamp(1, 5),
            text_type: TextType::Default,
            italic: false,
            underline: false,
            delete: false,
            disabled: false,
            mark: false,
            code: false,
            ellipsis_lines: None,
            editable: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    pub fn text_type(mut self, ty: TextType) -> Self { self.text_type = ty; self }
    pub fn italic(mut self, italic: bool) -> Self { self.italic = italic; self }
    pub fn underline(mut self, underline: bool) -> Self { self.underline = underline; self }
    pub fn delete(mut self, delete: bool) -> Self { self.delete = delete; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn mark(mut self, mark: bool) -> Self { self.mark = mark; self }
    pub fn code(mut self, code: bool) -> Self { self.code = code; self }
    pub fn ellipsis_lines(mut self, lines: usize) -> Self { self.ellipsis_lines = Some(lines.max(1)); self }

    pub fn editable(mut self, enabled: bool) -> Self {
        self.editable = enabled.then(TypographyEditable::default);
        self
    }

    pub fn editable_cfg(mut self, cfg: TypographyEditable) -> Self {
        self.editable = Some(cfg);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<TypographyPart>) -> Self { self.parts = parts; self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: TypographyPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let mut style = theme.heading(self.level);
        if self.italic { style = style.italic(); }
        if self.code { style = style.mono(); }
        let fg = if self.disabled {
            theme.color_text_disabled
        } else if self.mark && theme.dark {
            rgba(0, 0, 0, 0.88)
        } else {
            self.text_type.color(theme)
        };

        let make_el = |s_val: String| {
            let len = s_val.len();
            let mut t = text(s_val)
                .role("heading")
                .level(u32::from(self.level))
                .font(style)
                .color(fg)
                .selectable(!self.disabled)
                .selection_color(theme.primary.base.alpha(0.22))
                .wrap();
            if let Some(lines) = self.ellipsis_lines { t = t.max_lines(lines); }
            if self.underline && len > 0 { t = t.spans([rune::Span::new(0, len).underline(fg)]); }
            if self.delete && len > 0 { t = t.strike(0, len, None); }
            let t = wrap_inline_decor(t, self.code, false, self.mark, theme);
            self.parts.apply_part(TypographyPart::Text, t, theme)
        };

        if let Some(edit_cfg) = self.editable {
            let k = self.key.clone().unwrap_or_else(|| format!("title-h{}", self.level));
            let (node, edit_btn) = build_editable_display(
                cx,
                &k,
                &self.content,
                edit_cfg,
                style,
                fg,
                &self.parts,
                make_el,
            );
            let mut r = row().key(k).gap(6.0).center_y().child(node);
            if let Some(eb) = edit_btn {
                r = r.child(eb);
            }
            return self.parts.apply_root(r, theme);
        }

        let mut t = make_el(self.content);
        if let Some(key) = self.key { t = t.key(key); }
        self.parts.apply_root(t, theme)
    }
}

/// Inline Ant Design `Typography.Text` supporting `strong`, `italic`, `code`, `keyboard`, `mark`,
/// `underline`, `delete`, `disabled`, `ellipsis`, GPU `shimmer`, `editable`, and `copyable`.
pub struct Text {
    key: Option<String>,
    content: String,
    text_type: TextType,
    strong: bool,
    italic: bool,
    code: bool,
    keyboard: bool,
    mark: bool,
    underline: bool,
    delete: bool,
    disabled: bool,
    ellipsis: bool,
    shimmer: bool,
    copied: Option<bool>,
    copyable_enabled: bool,
    copy_text: Option<String>,
    copy_icons: (IconSource, IconSource),
    copy_tooltips: (Option<String>, Option<String>),
    copy_hide_tooltip: bool,
    copy_placement: ActionPlacement,
    copy_handler: Option<rune::TxHandler>,
    editable: Option<TypographyEditable>,
    parts: PartModifiers<TypographyPart>,
}

impl Text {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            key: None,
            content: content.into(),
            text_type: TextType::Default,
            strong: false,
            italic: false,
            code: false,
            keyboard: false,
            mark: false,
            underline: false,
            delete: false,
            disabled: false,
            ellipsis: false,
            shimmer: false,
            copied: None,
            copyable_enabled: false,
            copy_text: None,
            copy_icons: ((&crate::icons::COPY).into(), (&crate::icons::CHECK).into()),
            copy_tooltips: (None, None),
            copy_hide_tooltip: false,
            copy_placement: ActionPlacement::End,
            copy_handler: None,
            editable: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    pub fn text_type(mut self, ty: TextType) -> Self { self.text_type = ty; self }
    pub fn secondary(mut self) -> Self { self.text_type = TextType::Secondary; self }
    pub fn strong(mut self, strong: bool) -> Self { self.strong = strong; self }
    pub fn italic(mut self, italic: bool) -> Self { self.italic = italic; self }
    pub fn code(mut self, code: bool) -> Self { self.code = code; self }
    pub fn keyboard(mut self, keyboard: bool) -> Self { self.keyboard = keyboard; self }
    pub fn mark(mut self, mark: bool) -> Self { self.mark = mark; self }
    pub fn underline(mut self, underline: bool) -> Self { self.underline = underline; self }
    pub fn delete(mut self, delete: bool) -> Self { self.delete = delete; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn ellipsis(mut self, ellipsis: bool) -> Self { self.ellipsis = ellipsis; self }
    pub fn shimmer(mut self, shimmer: bool) -> Self { self.shimmer = shimmer; self }
    pub fn copied(mut self, copied: bool) -> Self { self.copied = Some(copied); self }
    pub fn copyable_default(mut self) -> Self { self.copyable_enabled = true; self }
    pub fn copy_text(mut self, txt: impl Into<String>) -> Self { self.copyable_enabled = true; self.copy_text = Some(txt.into()); self }
    pub fn copy_icons(mut self, default_icon: impl Into<IconSource>, copied_icon: impl Into<IconSource>) -> Self {
        self.copyable_enabled = true;
        self.copy_icons = (default_icon.into(), copied_icon.into());
        self
    }
    pub fn copy_tooltips(mut self, copy: impl Into<String>, copied: impl Into<String>) -> Self {
        self.copyable_enabled = true;
        self.copy_tooltips = (Some(copy.into()), Some(copied.into()));
        self
    }
    pub fn copy_tooltip(mut self, tip: impl Into<String>) -> Self { self.copyable_enabled = true; self.copy_tooltips.0 = Some(tip.into()); self }
    pub fn copied_tooltip(mut self, tip: impl Into<String>) -> Self { self.copyable_enabled = true; self.copy_tooltips.1 = Some(tip.into()); self }
    pub fn copy_hide_tooltip(mut self, hide: bool) -> Self { self.copyable_enabled = true; self.copy_hide_tooltip = hide; self }
    pub fn copy_placement(mut self, placement: ActionPlacement) -> Self { self.copyable_enabled = true; self.copy_placement = placement; self }
    pub fn copyable<S: 'static>(mut self, on_copy: impl Fn(&mut S, &mut rune::Tx) + 'static) -> Self {
        self.copyable_enabled = true;
        self.copy_handler = Some(rune::TxHandler::new(on_copy));
        self
    }
    pub fn editable(mut self, enabled: bool) -> Self {
        self.editable = enabled.then(TypographyEditable::default);
        self
    }
    pub fn editable_cfg(mut self, cfg: TypographyEditable) -> Self { self.editable = Some(cfg); self }
    pub fn parts(mut self, parts: PartModifiers<TypographyPart>) -> Self { self.parts = parts; self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: TypographyPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let mut style = if self.code || self.keyboard {
            theme.font_code()
        } else if self.strong {
            theme.font_strong()
        } else {
            theme.font_base()
        };
        if self.italic { style = style.italic(); }
        let fg = if self.disabled {
            theme.color_text_disabled
        } else if self.mark && theme.dark {
            rgba(0, 0, 0, 0.88)
        } else {
            self.text_type.color(theme)
        };

        let key_prefix = self.key.clone().unwrap_or_else(|| "text".to_owned());
        let make_text = |s_val: String| -> El {
            let len = s_val.len();
            let mut t = text(s_val)
                .font(style)
                .color(fg)
                .selectable(!self.disabled)
                .selection_color(theme.primary.base.alpha(0.22));
            if self.ellipsis { t = t.truncate(); }
            if self.code || self.keyboard { t = t.trailing_space_on_double_click(false); }
            if self.underline && len > 0 { t = t.spans([rune::Span::new(0, len).underline(fg)]); }
            if self.delete && len > 0 { t = t.strike(0, len, None); }
            t = wrap_inline_decor(t, self.code, self.keyboard, self.mark, theme);
            if self.shimmer {
                t = apply_shimmer_shader(t, theme);
            }
            self.parts.apply_part(TypographyPart::Text, t, theme)
        };

        let is_editable = self.editable.is_some();
        let (main_el, edit_btn) = if let Some(edit_cfg) = self.editable {
            build_editable_display(cx, &key_prefix, &self.content, edit_cfg, style, fg, &self.parts, make_text)
        } else {
            (make_text(self.content.clone()), None)
        };

        let copy_btn = if self.copyable_enabled {
            let to_copy = self.copy_text.unwrap_or_else(|| self.content.clone());
            let typo_loc = &cx.locale().typography;
            let c0 = self.copy_tooltips.0.unwrap_or_else(|| typo_loc.copy.clone());
            let c1 = self.copy_tooltips.1.unwrap_or_else(|| typo_loc.copied.clone());
            let tips = (!self.copy_hide_tooltip).then_some((c0.as_str(), c1.as_str()));
            Some(build_copy_button(
                &key_prefix,
                to_copy,
                self.copied,
                self.copy_icons,
                tips,
                self.copy_handler,
                &self.parts,
                cx,
            ))
        } else {
            None
        };

        if copy_btn.is_some() || edit_btn.is_some() {
            let mut r = row().gap(6.0).center_y();
            if self.copy_placement == ActionPlacement::Start {
                if let Some(cb) = copy_btn { r = r.child(cb); }
                if let Some(eb) = edit_btn { r = r.child(eb); }
                if !self.content.is_empty() { r = r.child(main_el); }
            } else {
                if !self.content.is_empty() { r = r.child(main_el); }
                if let Some(eb) = edit_btn { r = r.child(eb); }
                if let Some(cb) = copy_btn { r = r.child(cb); }
            }
            if let Some(key) = self.key { r = r.key(key); }
            return self.parts.apply_root(r, theme);
        }

        let out = if is_editable {
            let mut wrap = el().child(main_el);
            if let Some(key) = self.key { wrap = wrap.key(key); }
            wrap
        } else {
            let mut single = main_el;
            if let Some(key) = self.key { single = single.key(key); }
            single
        };
        self.parts.apply_root(out, theme)
    }
}

// ─── Merged from `typography_extra.rs (Paragraph, Link)` ────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ParagraphExpandedState(bool);

/// Multi-line `Typography.Paragraph` with wrapping, optional ellipsis line clamp, expandable toggle,
/// suffix, inline `editable`, `copyable` placement, GPU `shimmer` sweep, and `TypographyPart`.
pub struct Paragraph {
    key: Option<String>,
    content: String,
    text_type: TextType,
    strong: bool,
    italic: bool,
    underline: bool,
    delete: bool,
    code: bool,
    mark: bool,
    disabled: bool,
    shimmer: bool,
    ellipsis_lines: Option<usize>,
    expandable: bool,
    expanded: Option<bool>,
    expand_symbol: Option<String>,
    collapse_symbol: Option<String>,
    suffix: Option<String>,
    copied: Option<bool>,
    copyable_enabled: bool,
    copy_text: Option<String>,
    copy_icons: (IconSource, IconSource),
    copy_tooltips: (Option<String>, Option<String>),
    copy_hide_tooltip: bool,
    copy_placement: ActionPlacement,
    copy_handler: Option<rune::TxHandler>,
    on_expand: Option<rune::TxHandler>,
    editable: Option<TypographyEditable>,
    parts: PartModifiers<TypographyPart>,
}

impl Paragraph {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            key: None,
            content: content.into(),
            text_type: TextType::Default,
            strong: false,
            italic: false,
            underline: false,
            delete: false,
            code: false,
            mark: false,
            disabled: false,
            shimmer: false,
            ellipsis_lines: None,
            expandable: false,
            expanded: None,
            expand_symbol: None,
            collapse_symbol: None,
            suffix: None,
            copied: None,
            copyable_enabled: false,
            copy_text: None,
            copy_icons: ((&crate::icons::COPY).into(), (&crate::icons::CHECK).into()),
            copy_tooltips: (None, None),
            copy_hide_tooltip: false,
            copy_placement: ActionPlacement::End,
            copy_handler: None,
            on_expand: None,
            editable: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    pub fn text_type(mut self, ty: TextType) -> Self { self.text_type = ty; self }
    pub fn secondary(mut self) -> Self { self.text_type = TextType::Secondary; self }
    pub fn strong(mut self, strong: bool) -> Self { self.strong = strong; self }
    pub fn italic(mut self, italic: bool) -> Self { self.italic = italic; self }
    pub fn underline(mut self, underline: bool) -> Self { self.underline = underline; self }
    pub fn delete(mut self, delete: bool) -> Self { self.delete = delete; self }
    pub fn code(mut self, code: bool) -> Self { self.code = code; self }
    pub fn mark(mut self, mark: bool) -> Self { self.mark = mark; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn shimmer(mut self, shimmer: bool) -> Self { self.shimmer = shimmer; self }
    pub fn ellipsis_lines(mut self, lines: usize) -> Self { self.ellipsis_lines = Some(lines.max(1)); self }
    pub fn expandable(mut self, expandable: bool) -> Self { self.expandable = expandable; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = Some(expanded); self }
    pub fn expand_symbol(mut self, label: impl Into<String>) -> Self { self.expand_symbol = Some(label.into()); self }
    pub fn collapse_symbol(mut self, label: impl Into<String>) -> Self { self.collapse_symbol = Some(label.into()); self }
    pub fn symbol(mut self, expand: impl Into<String>, collapse: impl Into<String>) -> Self {
        self.expand_symbol = Some(expand.into());
        self.collapse_symbol = Some(collapse.into());
        self
    }
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self { self.suffix = Some(suffix.into()); self }
    pub fn on_expand<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_expand = Some(rune::TxHandler::new(move |s: &mut S, _| f(s)));
        self
    }
    pub fn copied(mut self, copied: bool) -> Self { self.copied = Some(copied); self }
    pub fn copyable_default(mut self) -> Self { self.copyable_enabled = true; self }
    pub fn copy_text(mut self, txt: impl Into<String>) -> Self { self.copyable_enabled = true; self.copy_text = Some(txt.into()); self }
    pub fn copy_icons(mut self, default_icon: impl Into<IconSource>, copied_icon: impl Into<IconSource>) -> Self {
        self.copyable_enabled = true;
        self.copy_icons = (default_icon.into(), copied_icon.into());
        self
    }
    pub fn copy_tooltips(mut self, copy: impl Into<String>, copied: impl Into<String>) -> Self {
        self.copyable_enabled = true;
        self.copy_tooltips = (Some(copy.into()), Some(copied.into()));
        self
    }
    pub fn copy_hide_tooltip(mut self, hide: bool) -> Self { self.copyable_enabled = true; self.copy_hide_tooltip = hide; self }
    pub fn copy_placement(mut self, placement: ActionPlacement) -> Self { self.copyable_enabled = true; self.copy_placement = placement; self }
    pub fn copyable<S: 'static>(mut self, on_copy: impl Fn(&mut S, &mut rune::Tx) + 'static) -> Self {
        self.copyable_enabled = true;
        self.copy_handler = Some(rune::TxHandler::new(on_copy));
        self
    }
    pub fn editable(mut self, enabled: bool) -> Self {
        self.editable = enabled.then(TypographyEditable::default);
        self
    }
    pub fn editable_cfg(mut self, cfg: TypographyEditable) -> Self { self.editable = Some(cfg); self }
    pub fn parts(mut self, parts: PartModifiers<TypographyPart>) -> Self { self.parts = parts; self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: TypographyPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let typo_loc = &cx.locale().typography;
        let mut style = if self.code {
            theme.font_code()
        } else if self.strong {
            theme.font_strong()
        } else {
            theme.font_base()
        };
        if self.italic { style = style.italic(); }
        let fg = if self.disabled {
            theme.color_text_disabled
        } else if self.mark && theme.dark {
            rgba(0, 0, 0, 0.88)
        } else {
            self.text_type.color(theme)
        };

        let p_key = self.key.clone().unwrap_or_else(|| "paragraph".to_owned());
        let is_expanded = if self.expandable {
            if let Some(controlled_val) = self.expanded {
                cx.store().set(cx.scope(), &p_key, ParagraphExpandedState(controlled_val));
                controlled_val
            } else {
                cx.store()
                    .get::<ParagraphExpandedState>(cx.scope(), &p_key)
                    .is_some_and(|st| st.0)
            }
        } else {
            false
        };

        let inline_actions = self.ellipsis_lines.is_none() && (self.copyable_enabled || self.editable.is_some());
        let suffix_val = self.suffix.clone();
        let make_para = |s_val: String| -> El {
            let display_content = if let Some(suf) = &suffix_val {
                format!("{s_val} {suf}")
            } else {
                s_val
            };
            let len = display_content.len();
            let mut t = text(display_content)
                .font(style)
                .color(fg)
                .selectable(!self.disabled)
                .selection_color(theme.primary.base.alpha(0.22))
                .wrap_anywhere();
            if inline_actions {
                t = t.min_w(0.0).shrink_by(1.0);
            } else {
                t = t.w_full();
            }
            if let Some(lines) = self.ellipsis_lines && !is_expanded {
                t = t.max_lines(lines);
            }
            if self.underline && len > 0 { t = t.spans([rune::Span::new(0, len).underline(fg)]); }
            if self.delete && len > 0 { t = t.strike(0, len, None); }
            if self.code || self.mark { t = wrap_inline_decor(t, self.code, false, self.mark, theme); }
            if self.shimmer { t = apply_shimmer_shader(t, theme); }
            self.parts.apply_part(TypographyPart::Text, t, theme)
        };

        let (t_node, edit_btn) = if let Some(edit_cfg) = self.editable {
            build_editable_display(cx, &p_key, &self.content, edit_cfg, style, fg, &self.parts, make_para)
        } else {
            (make_para(self.content.clone()), None)
        };

        let has_edit_btn = edit_btn.is_some();
        let needs_expand = self.expandable && self.ellipsis_lines.is_some();
        let needs_actions = self.copyable_enabled || needs_expand || has_edit_btn;
        if !needs_actions {
            let mut out = t_node;
            if let Some(key) = self.key { out = out.key(key); }
            return self.parts.apply_root(out, theme);
        }

        let mut actions = row().gap(8.0).center_y();
        if let Some(eb) = edit_btn {
            actions = actions.child(eb);
        }
        if needs_expand {
            let store = cx.store().clone();
            let scope = cx.scope().to_owned();
            let toggle_key = p_key.clone();
            let controlled = self.expanded.is_some();
            let user_expand = self.on_expand;
            let toggle_lbl = if is_expanded {
                self.collapse_symbol.unwrap_or_else(|| typo_loc.collapse.clone())
            } else {
                self.expand_symbol.unwrap_or_else(|| typo_loc.expand.clone())
            };
            let toggle_btn = el()
                .key(format!("{p_key}-expand"))
                .role("button")
                .label(toggle_lbl.clone())
                .w_fit()
                .hover_group_pointer()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .on_press(rune::TxHandler::from_erased(move |s, tx| {
                    if !controlled {
                        store.update(&scope, &toggle_key, ParagraphExpandedState::default, |st| st.0 = !st.0);
                    }
                    if let Some(h) = &user_expand { h.call(s, tx); }
                }))
                .child(
                    text(toggle_lbl)
                        .font(theme.font_base())
                        .color(theme.link.base)
                        .group_color(theme.link.hover),
                );
            actions = actions.child(self.parts.apply_part(TypographyPart::ExpandButton, toggle_btn, theme));
        }

        let copy_btn = if self.copyable_enabled {
            let to_copy = self.copy_text.unwrap_or(self.content);
            let c0 = self.copy_tooltips.0.unwrap_or_else(|| typo_loc.copy.clone());
            let c1 = self.copy_tooltips.1.unwrap_or_else(|| typo_loc.copied.clone());
            let tips = (!self.copy_hide_tooltip).then_some((c0.as_str(), c1.as_str()));
            Some(build_copy_button(
                &p_key,
                to_copy,
                self.copied,
                self.copy_icons,
                tips,
                self.copy_handler,
                &self.parts,
                cx,
            ))
        } else {
            None
        };

        let mut wrap_col = col().w_full().gap(4.0);
        if self.copy_placement == ActionPlacement::Start {
            if let Some(cb) = copy_btn {
                wrap_col = wrap_col.child(row().w_full().gap(4.0).center_y().child(cb).child(t_node));
            } else {
                wrap_col = wrap_col.child(t_node);
            }
            if needs_expand || has_edit_btn {
                wrap_col = wrap_col.child(actions);
            }
        } else if inline_actions && !needs_expand {
            if let Some(cb) = copy_btn {
                actions = actions.child(cb);
            }
            let mut r = row().w_full().gap(4.0).center_y().child(t_node).child(actions);
            if let Some(key) = self.key { r = r.key(key); }
            return self.parts.apply_root(r, theme);
        } else {
            if let Some(cb) = copy_btn {
                actions = actions.child(cb);
            }
            wrap_col = wrap_col.child(t_node).child(actions);
        }
        if let Some(key) = self.key { wrap_col = wrap_col.key(key); }
        self.parts.apply_root(wrap_col, theme)
    }
}

/// Interactive `Typography.Link` (`colorPrimary`, pointer cursor, accessible `"link"` role).
pub struct Link {
    key: Option<String>,
    content: String,
    text_type: Option<TextType>,
    strong: bool,
    italic: bool,
    delete: bool,
    code: bool,
    disabled: bool,
    underline: bool,
    acts: Acts,
    parts: PartModifiers<TypographyPart>,
}

impl Link {
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            key: None,
            content: content.into(),
            text_type: None,
            strong: false,
            italic: false,
            delete: false,
            code: false,
            disabled: false,
            underline: false,
            acts: Acts::new(),
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self { self.key = Some(key.into()); self }
    pub fn text_type(mut self, ty: TextType) -> Self { self.text_type = Some(ty); self }
    pub fn danger(mut self, danger: bool) -> Self { if danger { self.text_type = Some(TextType::Danger); } self }
    pub fn strong(mut self, strong: bool) -> Self { self.strong = strong; self }
    pub fn italic(mut self, italic: bool) -> Self { self.italic = italic; self }
    pub fn delete(mut self, delete: bool) -> Self { self.delete = delete; self }
    pub fn code(mut self, code: bool) -> Self { self.code = code; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn underline(mut self, underline: bool) -> Self { self.underline = underline; self }
    pub fn on_press<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self { self.acts.press(f); self }
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut rune::Tx) + 'static) -> Self { self.acts.press_tx(f); self }
    pub fn parts(mut self, parts: PartModifiers<TypographyPart>) -> Self { self.parts = parts; self }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }
    pub fn map_part(mut self, part: TypographyPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_part(part, f); self }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let (fg, hover_fg) = if self.disabled {
            (theme.color_text_disabled, theme.color_text_disabled)
        } else if let Some(ty) = self.text_type {
            let c = ty.color(theme);
            let hc = match ty {
                TextType::Danger => theme.error.text_hover,
                TextType::Success => theme.success.text_hover,
                TextType::Warning => theme.warning.text_hover,
                _ => theme.link.hover,
            };
            (c, hc)
        } else {
            (theme.link.base, theme.link.hover)
        };
        let mut style = if self.code {
            theme.font_code()
        } else if self.strong {
            theme.font_strong()
        } else {
            theme.font_base()
        };
        if self.italic { style = style.italic(); }
        let len = self.content.len();
        let a11y_label = if self.content.trim().is_empty() {
            "Link".to_owned()
        } else {
            self.content.clone()
        };
        let mut t = text(self.content).font(style).color(fg);
        if self.underline && len > 0 { t = t.spans([rune::Span::new(0, len).underline(fg)]); }
        if self.delete && len > 0 { t = t.strike(0, len, None); }
        if !self.disabled { t = t.group_color(hover_fg); }
        if self.code { t = wrap_inline_decor(t, true, false, false, theme); }
        let t = self.parts.apply_part(TypographyPart::Text, t, theme);

        let mut wrap = el()
            .w_fit()
            .role("link")
            .label(a11y_label)
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .child(t);
        if !self.disabled {
            wrap = wrap.hover_group_pointer().cursor(Cursor::Pointer);
        } else {
            wrap = wrap.disabled(true).cursor(Cursor::NotAllowed);
        }
        if let Some(key) = self.key { wrap = wrap.key(key); }
        let built = self.acts.apply(wrap, !self.disabled);
        self.parts.apply_root(built, theme)
    }
}
