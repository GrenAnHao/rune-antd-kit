//! Inline click/double-click editable text ([`EditableText`]) for session renaming and
//! compact title editing, supporting `Enter` commit, `Escape` cancel, controlled/uncontrolled
//! state, and placeholder copy.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::primitives::{FieldChrome, PartModifiers};
use antd_tokens::types::{ComponentSize, Variant};
use rune::{
    Align, BoolHandler, Cursor, EditLens, El, Key, KeyHandler, StateAccess, TextEdit, Tx,
    TxHandler, el, row, text, text_input,
};

use super::action_icon::{ActionIcon, ActionIconSize, ActionIconVariant};
use crate::locale::DesktopLocale;

/// Interaction trigger that enters inline edit mode on [`EditableText`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditableTextTrigger {
    #[default]
    Click,
    DoubleClick,
    IconOnly,
}

/// Semantic sub-parts exposed by [`EditableText`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditableTextPart {
    Root,
    Text,
    Input,
    EditButton,
    ConfirmButton,
    CancelButton,
}

#[derive(Clone, Debug, Default)]
struct EditableTextUiState {
    editing: bool,
    draft: TextEdit,
    uncontrolled_value: Option<String>,
}

pub type EditableTextCommitFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type EditableTextEditingChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Click- or double-click-to-edit inline text label with `Enter` submit and `Escape` rollback.
pub struct EditableText {
    key: String,
    value: Option<String>,
    default_value: String,
    placeholder: Option<String>,
    editing: Option<bool>,
    variant: Variant,
    size: ComponentSize,
    trigger: EditableTextTrigger,
    show_edit_icon: bool,
    show_action_buttons: bool,
    commit_on_blur: bool,
    disabled: bool,
    on_commit: Option<EditableTextCommitFn>,
    on_editing_change: Option<EditableTextEditingChangeFn>,
    parts: PartModifiers<EditableTextPart>,
}

impl EditableText {
    /// Creates an uncontrolled [`EditableText`] seeded with `default_value`.
    pub fn new(key: impl Into<String>, default_value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: None,
            default_value: default_value.into(),
            placeholder: None,
            editing: None,
            variant: Variant::Borderless,
            size: ComponentSize::Middle,
            trigger: EditableTextTrigger::Click,
            show_edit_icon: true,
            show_action_buttons: true,
            commit_on_blur: true,
            disabled: false,
            on_commit: None,
            on_editing_change: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a controlled [`EditableText`] backed by `value` (strictly authoritative).
    pub fn controlled(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(key, "").value(value)
    }

    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn editing(mut self, editing: bool) -> Self {
        self.editing = Some(editing);
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ComponentSize) -> Self {
        self.size = size;
        self
    }

    pub fn trigger(mut self, trigger: EditableTextTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    pub fn show_edit_icon(mut self, show: bool) -> Self {
        self.show_edit_icon = show;
        self
    }

    pub fn show_action_buttons(mut self, show: bool) -> Self {
        self.show_action_buttons = show;
        self
    }

    pub fn commit_on_blur(mut self, commit: bool) -> Self {
        self.commit_on_blur = commit;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_commit<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_commit = Some(Rc::new(move |sa, val, tx| f(sa.downcast::<S>(), val, tx)));
        self
    }

    pub fn on_commit_any(mut self, f: EditableTextCommitFn) -> Self {
        self.on_commit = Some(f);
        self
    }

    pub fn on_editing_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_editing_change = Some(Rc::new(move |sa, ed, tx| {
            f(sa.downcast::<S>(), ed, tx)
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<EditableTextPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let placeholder = self
            .placeholder
            .unwrap_or_else(|| loc.editable_placeholder.clone());
        let ui = store
            .get::<EditableTextUiState>(&scope, &self.key)
            .unwrap_or_default();

        let is_controlled_val = self.value.is_some();
        let is_controlled_edit = self.editing.is_some();
        let current_val = self
            .value
            .unwrap_or_else(|| ui.uncontrolled_value.unwrap_or(self.default_value));
        let editing = !self.disabled && self.editing.unwrap_or(ui.editing);

        let font = theme.size_font(self.size);
        let h = match self.size {
            ComponentSize::Small => 24.0,
            ComponentSize::Middle => 30.0,
            ComponentSize::Large => 36.0,
        };
        let input_key = format!("{}/input", self.key);

        if editing {
            let base_draft = if ui.editing || is_controlled_edit {
                ui.draft
            } else {
                TextEdit::new(current_val.clone())
            };
            let draft = cx.resolve_pooled_text_edit(&input_key, &base_draft);
            let pool_lens = cx.pooled_text_edit_lens(&input_key, draft.clone());
            let has_pool_lens = pool_lens.is_some();

            let st_edit = store.clone();
            let sc_edit = scope.clone();
            let k_edit = self.key.clone();
            let draft_seed = draft.clone();

            let st_commit = store.clone();
            let sc_commit = scope.clone();
            let k_commit = self.key.clone();
            let lens_commit = pool_lens.clone();
            let on_commit = self.on_commit.clone();
            let on_ed_chg = self.on_editing_change.clone();
            let commit_fn = Rc::new(move |mut sa: StateAccess<'_>, tx: &mut Tx| {
                let final_text = if let Some(lens) = &lens_commit
                    && let Some(ed) = lens.try_call(sa.reborrow())
                {
                    ed.text.trim().to_owned()
                } else {
                    st_commit
                        .get::<EditableTextUiState>(&sc_commit, &k_commit)
                        .map(|s| s.draft.text.trim().to_owned())
                        .unwrap_or_default()
                };
                st_commit.update(&sc_commit, &k_commit, EditableTextUiState::default, |s| {
                    if !is_controlled_edit {
                        s.editing = false;
                    }
                    if !is_controlled_val {
                        s.uncontrolled_value = Some(final_text.clone());
                    }
                });
                if let Some(cb) = &on_commit {
                    cb(sa.reborrow(), &final_text, tx);
                }
                if let Some(cb) = &on_ed_chg {
                    cb(sa, false, tx);
                }
            });

            let st_cancel = store.clone();
            let sc_cancel = scope.clone();
            let k_cancel = self.key.clone();
            let ik_cancel = input_key.clone();
            let orig_val = current_val.clone();
            let on_ed_cancel = self.on_editing_change.clone();
            let cancel_fn = Rc::new(move |sa: StateAccess<'_>, tx: &mut Tx| {
                antd_primitives::write_slot_text(&st_cancel, &sc_cancel, &ik_cancel, &orig_val);
                st_cancel.update(&sc_cancel, &k_cancel, EditableTextUiState::default, |s| {
                    if !is_controlled_edit {
                        s.editing = false;
                    }
                    s.draft = TextEdit::new(orig_val.clone());
                });
                if let Some(cb) = &on_ed_cancel {
                    cb(sa, false, tx);
                }
            });

            let commit_key_cb = commit_fn.clone();
            let cancel_key_cb = cancel_fn.clone();
            let key_handler = KeyHandler::from_erased(move |sa, ev, tx| match ev.key {
                Key::Enter => {
                    commit_key_cb(sa, tx);
                    true
                }
                Key::Escape => {
                    cancel_key_cb(sa, tx);
                    true
                }
                _ => {
                    if has_pool_lens || ev.key == Key::Tab {
                        return false;
                    }
                    let mut next = st_edit
                        .get::<EditableTextUiState>(&sc_edit, &k_edit)
                        .map(|s| s.draft)
                        .unwrap_or_else(|| draft_seed.clone());
                    next.set_return_inserts_newline(false);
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
                        st_edit.update(&sc_edit, &k_edit, EditableTextUiState::default, |s| {
                            s.draft = next;
                        });
                        true
                    } else {
                        false
                    }
                }
            });

            let _keep_lens_type: Option<EditLens> = None;
            let mut field = text_input(&draft, font)
                .key(input_key.clone())
                .label(placeholder.clone())
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .align_y(Align::Center)
                .color(theme.color_text)
                .caret(theme.color_text, theme.primary.base.alpha(0.22))
                .placeholder(placeholder, theme.color_text_placeholder)
                .focusable(true)
                .on_input_key_handler(key_handler);
            if let Some(lens) = pool_lens {
                let lens_chg = lens.clone();
                let (st_c, sc_c, k_c, ik_c) = (store.clone(), scope.clone(), self.key.clone(), input_key.clone());
                field = field
                    .on_edit_handler(lens)
                    .on_input_change_handler(TxHandler::from_erased(move |mut sa, _| {
                        if let Some(ed) = lens_chg.try_call(sa.reborrow()) {
                            antd_primitives::mirror_slot_edit(&st_c, &sc_c, &ik_c, ed);
                            let snap = ed.clone();
                            st_c.update(&sc_c, &k_c, EditableTextUiState::default, |s| {
                                s.draft = snap;
                            });
                        }
                    }));
            }

            if self.commit_on_blur {
                let commit_blur = commit_fn.clone();
                let st_blur = store.clone();
                let sc_blur = scope.clone();
                let k_blur = self.key.clone();
                field = field.chain_on_focus_within_change_handler(BoolHandler::from_erased(
                    move |sa, within, tx| {
                        let still_editing = st_blur
                            .get::<EditableTextUiState>(&sc_blur, &k_blur)
                            .is_some_and(|s| s.editing || is_controlled_edit);
                        if !within && still_editing {
                            commit_blur(sa, tx);
                        } else {
                            tx.live_only();
                        }
                    },
                ));
            }
            let field = self.parts.apply_part(EditableTextPart::Input, field, theme);

            let input_variant = match self.variant {
                Variant::Borderless => Variant::Outlined,
                other => other,
            };
            let input_box = FieldChrome::new(format!("{}/chrome", self.key))
                .variant(input_variant)
                .size(self.size)
                .focused(true)
                .track_focus_within(false)
                .shell(field, cx)
                .h(h)
                .grow(1.0)
                .min_w(0.0);

            let mut r = row()
                .key(self.key.clone())
                .w_full()
                .min_w(0.0)
                .gap(4.0)
                .center_y()
                .child(input_box);

            if self.show_action_buttons {
                let ok_btn = ActionIcon::new(format!("{}/confirm", self.key), &core_icons::CHECK)
                    .size(ActionIconSize::Small)
                    .variant(ActionIconVariant::Filled)
                    .color(theme.success.text)
                    .preserve_focus_on_press(true)
                    .tooltip(loc.confirm.clone())
                    .on_press_handler(TxHandler::from_erased(move |sa, tx| commit_fn(sa, tx)))
                    .build(cx);
                let cancel_btn = ActionIcon::new(format!("{}/cancel", self.key), &core_icons::CLOSE)
                    .size(ActionIconSize::Small)
                    .variant(ActionIconVariant::Borderless)
                    .preserve_focus_on_press(true)
                    .tooltip(loc.cancel.clone())
                    .on_press_handler(TxHandler::from_erased(move |sa, tx| cancel_fn(sa, tx)))
                    .build(cx);
                r = r
                    .child(
                        self.parts
                            .apply_part(EditableTextPart::ConfirmButton, ok_btn, theme),
                    )
                    .child(
                        self.parts
                            .apply_part(EditableTextPart::CancelButton, cancel_btn, theme),
                    );
            }

            return self.parts.apply_root(r, theme);
        }

        // Display mode
        let st_open = store.clone();
        let sc_open = scope;
        let k_open = self.key.clone();
        let init_val = current_val.clone();
        let focus_target = input_key;
        let on_ed_open = self.on_editing_change;
        let start_edit = TxHandler::from_erased(move |sa, tx| {
            st_open.update(&sc_open, &k_open, EditableTextUiState::default, |s| {
                if !is_controlled_edit {
                    s.editing = true;
                }
                s.draft = TextEdit::new(init_val.clone());
            });
            if let Some(cb) = &on_ed_open {
                cb(sa, true, tx);
            }
            tx.focus(&focus_target, false);
        });

        let is_empty = current_val.trim().is_empty();
        let display_str = if is_empty {
            placeholder
        } else {
            current_val
        };
        let display_fg = if self.disabled {
            theme.color_text_disabled
        } else if is_empty {
            theme.color_text_placeholder
        } else {
            theme.color_text
        };

        let mut lbl_el = el()
            .key(format!("{}/text", self.key))
            .grow(1.0)
            .min_w(0.0)
            .h(h)
            .px(if self.variant == Variant::Borderless {
                2.0
            } else {
                8.0
            })
            .radius(theme.border_radius_sm)
            .center_y()
            .child(text(display_str.clone()).font(font).color(display_fg).truncate());

        if !self.disabled {
            match self.trigger {
                EditableTextTrigger::Click => {
                    lbl_el = lbl_el
                        .role("button")
                        .label(display_str)
                        .cursor(Cursor::Pointer)
                        .hover_fill(theme.color_fill_quaternary)
                        .focusable(true)
                        .keyboard_focus_only()
                        .press_on_return()
                        .on_press(start_edit.clone());
                }
                EditableTextTrigger::DoubleClick => {
                    lbl_el = lbl_el
                        .role("button")
                        .label(display_str)
                        .cursor(Cursor::Pointer)
                        .hover_fill(theme.color_fill_quaternary)
                        .focusable(true)
                        .keyboard_focus_only()
                        .on_double_press(start_edit.clone());
                }
                EditableTextTrigger::IconOnly => {}
            }
        }
        let lbl_el = self.parts.apply_part(EditableTextPart::Text, lbl_el, theme);

        let mut r = row()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .gap(4.0)
            .center_y()
            .child(lbl_el);

        if self.show_edit_icon && !self.disabled {
            let edit_btn = ActionIcon::new(format!("{}/edit", self.key), &core_icons::EDIT)
                .size(ActionIconSize::Small)
                .variant(ActionIconVariant::Borderless)
                .tooltip(loc.edit.clone())
                .on_press_handler(start_edit)
                .build(cx);
            r = r.child(
                self.parts
                    .apply_part(EditableTextPart::EditButton, edit_btn, theme),
            );
        }

        self.parts.apply_root(r, theme)
    }
}
