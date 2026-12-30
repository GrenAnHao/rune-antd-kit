//! Multi-line auto-growing chat input composer ([`ChatComposer`], alias `ChatInput`) with
//! `Enter` send / `Shift+Enter` newline, Send ↔ Stop Streaming toggle, removable attachment chips,
//! top/bottom toolbar slots, and character/token counter.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{FieldChrome, IconSource, PartModifiers, Slot};
use antd_tokens::alpha_over;
use antd_tokens::types::Variant;
use rune::{
    Align, BoolHandler, Color, Cursor, EditLens, El, InputPressHandler, Key, KeyHandler,
    StateAccess, TextEdit, Tx, TxHandler, col, el, row, text, text_input,
};

use super::action_icon::{ActionIcon, ActionIconSize, ActionIconVariant};
use crate::locale::DesktopLocale;

/// Removable context / attachment chip rendered above the composer text input.
#[derive(Clone)]
pub struct ChatAttachmentChip {
    pub id: String,
    pub label: String,
    pub icon: Option<IconSource>,
    pub meta: Option<String>,
}

impl ChatAttachmentChip {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            meta: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }
}

/// Semantic sub-parts exposed by [`ChatComposer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatComposerPart {
    Root,
    TopToolbar,
    Attachments,
    Input,
    BottomToolbar,
    Counter,
    SendButton,
}

#[derive(Clone, Debug, Default)]
struct ChatComposerUiState {
    draft: TextEdit,
    focused: bool,
}

pub type ChatSendFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type ChatStopFn = Rc<dyn Fn(StateAccess<'_>, &mut Tx)>;
pub type ChatRemoveAttachmentFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// Multi-line auto-growing AI chat composer with `Enter` to send / `Shift+Enter` for newline,
/// Send ↔ Stop Streaming toggle, removable attachment chips, and top/bottom toolbar slots.
pub struct ChatComposer<'a> {
    key: String,
    external_edit: Option<&'a TextEdit>,
    placeholder: Option<String>,
    min_lines: usize,
    max_lines: usize,
    streaming: bool,
    disabled: bool,
    allow_empty_send: bool,
    show_counter: bool,
    token_estimate: Option<usize>,
    token_limit: Option<usize>,
    attachments: Vec<ChatAttachmentChip>,
    top_toolbar: Option<Slot>,
    bottom_toolbar: Option<Slot>,
    variant: Variant,
    on_edit: Option<EditLens>,
    on_send: Option<ChatSendFn>,
    on_stop: Option<ChatStopFn>,
    on_remove_attachment: Option<ChatRemoveAttachmentFn>,
    parts: PartModifiers<ChatComposerPart>,
}

/// Canonical alias matching ChatAI naming conventions.
pub type ChatInput<'a> = ChatComposer<'a>;

impl<'a> ChatComposer<'a> {
    /// Creates an uncontrolled [`ChatComposer`] backed by `WidgetStore`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            external_edit: None,
            placeholder: None,
            min_lines: 2,
            max_lines: 7,
            streaming: false,
            disabled: false,
            allow_empty_send: false,
            show_counter: true,
            token_estimate: None,
            token_limit: None,
            attachments: Vec::new(),
            top_toolbar: None,
            bottom_toolbar: None,
            variant: Variant::Outlined,
            on_edit: None,
            on_send: None,
            on_stop: None,
            on_remove_attachment: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a controlled [`ChatComposer`] backed by caller-owned `edit`.
    pub fn controlled(key: impl Into<String>, edit: &'a TextEdit) -> Self {
        let mut s = Self::new(key);
        s.external_edit = Some(edit);
        s
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines.clamp(1, 12);
        self
    }

    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = lines.clamp(1, 20);
        self
    }

    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn allow_empty_send(mut self, allow: bool) -> Self {
        self.allow_empty_send = allow;
        self
    }

    pub fn show_counter(mut self, show: bool) -> Self {
        self.show_counter = show;
        self
    }

    pub fn token_count(mut self, tokens: usize, limit: Option<usize>) -> Self {
        self.token_estimate = Some(tokens);
        self.token_limit = limit;
        self
    }

    pub fn attachments(mut self, chips: impl IntoIterator<Item = ChatAttachmentChip>) -> Self {
        self.attachments = chips.into_iter().collect();
        self
    }

    pub fn top_toolbar(mut self, slot: impl Into<Slot>) -> Self {
        self.top_toolbar = Some(slot.into());
        self
    }

    pub fn bottom_toolbar(mut self, slot: impl Into<Slot>) -> Self {
        self.bottom_toolbar = Some(slot.into());
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn on_edit<S: 'static>(
        mut self,
        f: impl Fn(&mut S) -> &mut TextEdit + 'static,
    ) -> Self {
        self.on_edit = Some(EditLens::new(f));
        self
    }

    pub fn on_send<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_send = Some(Rc::new(move |sa, msg, tx| f(sa.downcast::<S>(), msg, tx)));
        self
    }

    pub fn on_stop<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_stop = Some(Rc::new(move |sa, tx| f(sa.downcast::<S>(), tx)));
        self
    }

    pub fn on_remove_attachment<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_remove_attachment = Some(Rc::new(move |sa, id, tx| {
            f(sa.downcast::<S>(), id, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ChatComposerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let is_controlled = self.external_edit.is_some();
        let ui = store
            .get::<ChatComposerUiState>(&scope, &self.key)
            .unwrap_or_default();
        let mut active_edit: TextEdit = match self.external_edit {
            Some(ext) => ext.clone(),
            None => ui.draft.clone(),
        };
        active_edit.set_return_inserts_newline(true);

        let placeholder = self
            .placeholder
            .unwrap_or_else(|| loc.composer_placeholder.clone());
        let char_count = active_edit.text.chars().count();
        let estimated_tokens = self
            .token_estimate
            .unwrap_or_else(|| estimate_tokens(&active_edit.text));
        let has_content = !active_edit.text.trim().is_empty() || !self.attachments.is_empty();
        let can_send = !self.disabled && (has_content || self.allow_empty_send);

        let max_lines = self.max_lines.max(self.min_lines);
        let visual_lines = count_visual_lines(&active_edit.text).clamp(self.min_lines, max_lines);
        let font = theme.font_base();
        let line_h = font.line_height.max(20.0);
        let input_h = visual_lines as f32 * line_h + 6.0;
        let input_key = format!("{}/input", self.key);

        let st_ed = store.clone();
        let sc_ed = scope.clone();
        let k_ed = self.key.clone();
        let has_edit_lens = self.on_edit.is_some();
        let active_edit = if is_controlled {
            active_edit
        } else {
            cx.resolve_pooled_text_edit(&input_key, &active_edit)
        };
        let pool_lens = (!is_controlled && !has_edit_lens && !self.disabled)
            .then(|| cx.pooled_text_edit_lens(&input_key, active_edit.clone()))
            .flatten();
        let effective_lens = self.on_edit.clone().or(pool_lens.clone());
        let has_active_lens = effective_lens.is_some();
        let draft_seed = active_edit.clone();

        let st_send = store.clone();
        let sc_send = scope.clone();
        let k_send = self.key.clone();
        let ik_send = input_key.clone();
        let lens_send = pool_lens.clone();
        let on_send_cb = self.on_send.clone();
        let ctrl_text_for_send = active_edit.text.clone();
        let allow_empty = self.allow_empty_send;
        let has_attachments = !self.attachments.is_empty();
        let send_action = Rc::new(move |mut sa: StateAccess<'_>, tx: &mut Tx| {
            let msg = if is_controlled {
                ctrl_text_for_send.clone()
            } else if let Some(lens) = &lens_send
                && let Some(ed) = lens.try_call(sa.reborrow())
            {
                ed.text.clone()
            } else {
                st_send
                    .get::<ChatComposerUiState>(&sc_send, &k_send)
                    .map(|s| s.draft.text.clone())
                    .unwrap_or_default()
            };
            if msg.trim().is_empty() && !has_attachments && !allow_empty {
                return;
            }
            if !is_controlled {
                antd_primitives::write_slot_text(&st_send, &sc_send, &ik_send, "");
                if let Some(lens) = &lens_send
                    && let Some(ed) = lens.try_call(sa.reborrow())
                {
                    *ed = TextEdit::default();
                }
                st_send.update(&sc_send, &k_send, ChatComposerUiState::default, |s| {
                    s.draft = TextEdit::default();
                });
            }
            if let Some(cb) = &on_send_cb {
                cb(sa, &msg, tx);
            }
        });

        let send_on_key = send_action.clone();
        let streaming = self.streaming;
        let disabled = self.disabled;
        let key_handler = KeyHandler::from_erased(move |sa, ev, tx| {
            if disabled {
                return false;
            }
            let plain_enter = ev.key == Key::Enter
                && !ev.mods.shift
                && !ev.mods.ctrl
                && !ev.mods.cmd
                && !ev.mods.logo
                && !ev.mods.alt;
            if plain_enter {
                if !streaming {
                    send_on_key(sa, tx);
                }
                return true;
            }
            if !is_controlled && !has_active_lens && !matches!(&ev.key, Key::Escape | Key::Tab) {
                let mut next = st_ed
                    .get::<ChatComposerUiState>(&sc_ed, &k_ed)
                    .map(|s| s.draft)
                    .unwrap_or_else(|| draft_seed.clone());
                next.set_return_inserts_newline(true);
                let prev_t = next.text.clone();
                let (pa, pf) = (next.anchor, next.focus);
                let select_all = matches!(&ev.key, Key::Command('a'))
                    || (ev.mods.ctrl && matches!(&ev.key, Key::Text(t) if t.eq_ignore_ascii_case("a")));
                if select_all {
                    next.anchor = 0;
                    next.focus = next.text.len();
                } else {
                    let _ = next.key(ev, None);
                }
                if next.text != prev_t || next.anchor != pa || next.focus != pf {
                    st_ed.update(&sc_ed, &k_ed, ChatComposerUiState::default, |s| {
                        s.draft = next;
                    });
                    return true;
                }
            }
            false
        });

        let fkey = input_key.clone();
        let mut field = text_input(&active_edit, font)
            .key(input_key.clone())
            .label(placeholder.clone())
            .w_full()
            .min_w(0.0)
            .h(input_h)
            .align_y(Align::Start)
            .color(if self.disabled {
                theme.color_text_disabled
            } else {
                theme.color_text
            })
            .caret(theme.color_text, theme.primary.base.alpha(0.22))
            .placeholder(placeholder, theme.color_text_placeholder)
            .read_only(self.disabled)
            .focusable(!self.disabled)
            .on_input_press_handler(InputPressHandler::any(move |_, tx| {
                tx.focus(&fkey, false);
                true
            }))
            .on_input_key_handler(key_handler);
        if let Some(lens) = effective_lens {
            field = field.on_edit_handler(lens);
            if !is_controlled && let Some(plens) = pool_lens {
                let (st_c, sc_c, k_c, ik_c) = (store.clone(), scope.clone(), self.key.clone(), input_key);
                field = field.on_input_change_handler(TxHandler::from_erased(move |mut sa, _| {
                    if let Some(ed) = plens.try_call(sa.reborrow()) {
                        antd_primitives::mirror_slot_edit(&st_c, &sc_c, &ik_c, ed);
                        let snap = ed.clone();
                        st_c.update(&sc_c, &k_c, ChatComposerUiState::default, |s| {
                            s.draft = snap;
                        });
                    }
                }));
            }
        }
        if self.disabled {
            field = field.inert();
        }
        let field = self.parts.apply_part(ChatComposerPart::Input, field, theme);

        let mut inner = col().w_full().min_w(0.0).gap(8.0);

        if let Some(top) = self.top_toolbar {
            let top_el = row()
                .key(format!("{}/top", self.key))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .center_y()
                .child(top.render_el(cx));
            inner = inner.child(
                self.parts
                    .apply_part(ChatComposerPart::TopToolbar, top_el, theme),
            );
        }

        if !self.attachments.is_empty() {
            let surf_base = if theme.dark {
                theme.color_bg_elevated
            } else {
                theme.color_bg_container
            };
            let mut chips_row = row()
                .key(format!("{}/attachments", self.key))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .center_y();
            for chip in self.attachments {
                let cid = chip.id.clone();
                let cb = self.on_remove_attachment.clone();
                let ic = chip
                    .icon
                    .unwrap_or_else(|| (&core_icons::FILE_TEXT).into());
                let mut chip_el = row()
                    .key(format!("{}/att-{}", self.key, chip.id))
                    .h(26.0)
                    .pl(8.0)
                    .pr(4.0)
                    .gap(5.0)
                    .center_y()
                    .radius(theme.border_radius_sm)
                    .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                    .border(1.0, theme.color_border_secondary)
                    .child(
                        AntIcon::new(ic)
                            .size(12.5)
                            .color(theme.primary.text)
                            .build(cx),
                    )
                    .child(
                        text(chip.label)
                            .font(theme.font_sm())
                            .color(theme.color_text)
                            .truncate(),
                    );
                if let Some(meta) = chip.meta {
                    chip_el = chip_el.child(
                        text(meta)
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.color_text_tertiary)
                            .shrink_by(0.0),
                    );
                }
                if !self.disabled {
                    let rm_btn = ActionIcon::new(
                        format!("{}/att-rm-{}", self.key, chip.id),
                        &core_icons::CLOSE,
                    )
                    .size(ActionIconSize::Custom(18.0))
                    .icon_size(10.0)
                    .variant(ActionIconVariant::Borderless)
                    .tooltip(loc.remove_attachment.clone())
                    .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                        if let Some(f) = &cb {
                            f(sa, &cid, tx);
                        } else {
                            tx.live_only();
                        }
                    }))
                    .build(cx);
                    chip_el = chip_el.child(rm_btn);
                }
                chips_row = chips_row.child(chip_el);
            }
            inner = inner.child(
                self.parts
                    .apply_part(ChatComposerPart::Attachments, chips_row, theme),
            );
        }

        inner = inner.child(field);

        // Bottom toolbar row: left slots + right counter & Send/Stop button
        let left_tools = match self.bottom_toolbar {
            Some(slot) => row()
                .grow(1.0)
                .min_w(0.0)
                .flex_wrap()
                .gap(4.0)
                .center_y()
                .child(slot.render_el(cx)),
            None => row().grow(1.0).min_w(0.0),
        };
        let left_tools = self
            .parts
            .apply_part(ChatComposerPart::BottomToolbar, left_tools, theme);

        let mut right_cluster = row().gap(8.0).center_y().shrink_by(0.0);
        if self.show_counter {
            let counter_txt = if let Some(lim) = self.token_limit {
                format!("{estimated_tokens}/{lim} tok")
            } else {
                format!(
                    "{} · {}",
                    loc.format_chars(char_count),
                    loc.format_tokens(estimated_tokens)
                )
            };
            let over = self.token_limit.is_some_and(|l| estimated_tokens > l);
            let cnt_el = text(counter_txt)
                .font(theme.font_tabular(11.5).lh(16.0))
                .color(if over {
                    theme.error.text
                } else {
                    theme.color_text_tertiary
                })
                .shrink_by(0.0);
            right_cluster = right_cluster.child(
                self.parts
                    .apply_part(ChatComposerPart::Counter, cnt_el, theme),
            );
        }

        let primary_btn = if self.streaming {
            let on_stop = self.on_stop;
            el().key(format!("{}/stop", self.key))
                .role("button")
                .label(loc.stop.clone())
                .help(loc.stop.clone())
                .size(32.0, 32.0)
                .radius(16.0)
                .fill(theme.error.base)
                .hover_fill(theme.error.hover)
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    if let Some(f) = &on_stop {
                        f(sa, tx);
                    } else {
                        tx.live_only();
                    }
                }))
                .child(el().size(10.0, 10.0).radius(2.0).fill(Color::WHITE))
        } else {
            let bg = if can_send {
                theme.primary.base
            } else {
                theme.color_fill_secondary
            };
            let fg = if can_send {
                Color::WHITE
            } else {
                theme.color_text_disabled
            };
            let mut btn = el()
                .key(format!("{}/send", self.key))
                .role("button")
                .label(loc.send.clone())
                .help(loc.send.clone())
                .size(32.0, 32.0)
                .radius(16.0)
                .fill(bg)
                .center()
                .focusable(can_send)
                .keyboard_focus_only()
                .press_on_return();
            if can_send {
                btn = btn
                    .cursor(Cursor::Pointer)
                    .hover_fill(theme.primary.hover)
                    .on_press(TxHandler::from_erased(move |sa, tx| send_action(sa, tx)));
            } else {
                btn = btn.cursor(Cursor::NotAllowed).disabled(true);
            }
            btn.child(AntIcon::new(&core_icons::SEND).size(15.0).color(fg).build(cx))
        };
        right_cluster = right_cluster.child(
            self.parts
                .apply_part(ChatComposerPart::SendButton, primary_btn, theme),
        );

        let bottom_row = row()
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(8.0)
            .center_y()
            .justify_between()
            .child(left_tools)
            .child(right_cluster);
        inner = inner.child(bottom_row);

        let st_foc = store;
        let sc_foc = scope;
        let k_foc = self.key.clone();
        let card_focus_key = format!("{}/input", self.key);
        let mut card = col()
            .key(format!("{}/card", self.key))
            .w_full()
            .min_w(0.0)
            .px(14.0)
            .py(12.0)
            .radius(14.0)
            .child(inner);
        if !self.disabled {
            card = card
                .on_press(TxHandler::any(move |tx| {
                    tx.focus(&card_focus_key, false);
                }))
                .role("group");
        }

        let shell = FieldChrome::new(&self.key)
            .variant(self.variant)
            .radius(14.0)
            .disabled(self.disabled)
            .focused(ui.focused)
            .track_focus_within(false)
            .apply(card, cx)
            .chain_on_focus_within_change_handler(BoolHandler::from_erased(move |_, within, tx| {
                let prev = st_foc
                    .get::<ChatComposerUiState>(&sc_foc, &k_foc)
                    .is_some_and(|s| s.focused);
                if prev == within {
                    tx.live_only();
                } else {
                    st_foc.update(&sc_foc, &k_foc, ChatComposerUiState::default, |s| {
                        s.focused = within;
                    });
                }
            }));

        self.parts.apply_root(shell, theme)
    }
}

fn count_visual_lines(text: &str) -> usize {
    if text.is_empty() {
        1
    } else {
        text.split('\n').count()
    }
}

/// Lightweight deterministic token estimate for counter display (`~1 token per 4 ASCII chars`,
/// `~1 token per 1.5 CJK chars`).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut cjk = 0usize;
    let mut other = 0usize;
    for ch in text.chars() {
        if ('\u{4E00}'..='\u{9FFF}').contains(&ch) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    (cjk * 2).div_ceil(3) + other.div_ceil(4)
}
