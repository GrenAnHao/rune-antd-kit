//! Workbench search bar ([`SearchBar`]) with shortcut keycap badge (`Ctrl+K` / `/`),
//! clear button, loading indicator, and trailing filter slot.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{FieldChrome, FieldClearButton, PartModifiers, Slot};
use antd_tokens::alpha_over;
use antd_tokens::types::{ComponentSize, Variant};
use rune::{
    Align, BoolHandler, EditLens, El, InputPressHandler, Key, KeyHandler, StateAccess, TextEdit,
    Tx, TxHandler, el, row, text, text_input,
};

use crate::locale::DesktopLocale;

/// Semantic sub-parts exposed by [`SearchBar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SearchBarPart {
    Root,
    Prefix,
    Input,
    ClearButton,
    ShortcutBadge,
    FilterSlot,
}

#[derive(Clone, Debug, Default)]
struct SearchBarUiState {
    draft: TextEdit,
    focused: bool,
}

pub type SearchBarChangeFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;

/// Workbench search input reusing [`FieldChrome`] and [`FieldClearButton`] with optional
/// shortcut keycap badge (`Ctrl+K`, `/`, etc.) and trailing filter action slot.
pub struct SearchBar<'a> {
    key: String,
    external_edit: Option<&'a TextEdit>,
    placeholder: Option<String>,
    shortcut_hint: Option<String>,
    variant: Variant,
    size: ComponentSize,
    allow_clear: bool,
    loading: bool,
    disabled: bool,
    filter_slot: Option<Slot>,
    on_edit: Option<EditLens>,
    on_change: Option<SearchBarChangeFn>,
    on_submit: Option<SearchBarChangeFn>,
    on_clear: Option<TxHandler>,
    parts: PartModifiers<SearchBarPart>,
}

impl<'a> SearchBar<'a> {
    /// Creates an uncontrolled [`SearchBar`] backed by `WidgetStore`.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            external_edit: None,
            placeholder: None,
            shortcut_hint: None,
            variant: Variant::Filled,
            size: ComponentSize::Middle,
            allow_clear: true,
            loading: false,
            disabled: false,
            filter_slot: None,
            on_edit: None,
            on_change: None,
            on_submit: None,
            on_clear: None,
            parts: PartModifiers::new(),
        }
    }

    /// Creates a controlled [`SearchBar`] reading from caller-owned `edit`.
    pub fn controlled(key: impl Into<String>, edit: &'a TextEdit) -> Self {
        let mut s = Self::new(key);
        s.external_edit = Some(edit);
        s
    }

    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Displays a muted keyboard shortcut keycap badge (e.g. `"Ctrl+K"` or `"/"`) while empty
    /// and unfocused.
    pub fn shortcut_hint(mut self, hint: impl Into<String>) -> Self {
        let h = hint.into();
        self.shortcut_hint = (!h.trim().is_empty()).then_some(h);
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

    pub fn allow_clear(mut self, allow: bool) -> Self {
        self.allow_clear = allow;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn filter_slot(mut self, slot: impl Into<Slot>) -> Self {
        self.filter_slot = Some(slot.into());
        self
    }

    pub fn on_edit<S: 'static>(
        mut self,
        f: impl Fn(&mut S) -> &mut TextEdit + 'static,
    ) -> Self {
        self.on_edit = Some(EditLens::new(f));
        self
    }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |sa, q, tx| f(sa.downcast::<S>(), q, tx)));
        self
    }

    pub fn on_submit<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_submit = Some(Rc::new(move |sa, q, tx| f(sa.downcast::<S>(), q, tx)));
        self
    }

    pub fn on_clear<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.on_clear = Some(TxHandler::from_erased(move |sa, tx| {
            f(sa.downcast::<S>(), tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<SearchBarPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<SearchBarUiState>(&scope, &self.key)
            .unwrap_or_default();
        let active_edit: TextEdit = match self.external_edit {
            Some(ext) => ext.clone(),
            None => ui.draft.clone(),
        };
        let is_empty = active_edit.text.is_empty();
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| loc.search_placeholder.clone());
        let font = theme.size_font(self.size);
        let h = theme.size_height(self.size);
        let input_key = format!("{}/input", self.key);
        let is_controlled = self.external_edit.is_some();

        let st_sub = store.clone();
        let sc_sub = scope.clone();
        let k_sub = self.key.clone();
        let current_txt_for_sub = active_edit.text.clone();
        let on_submit = self.on_submit;
        let on_change = self.on_change;
        let on_change_pool = on_change.clone();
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
        let lens_sub = pool_lens.clone();
        let key_handler = KeyHandler::from_erased(move |mut sa, ev, tx| {
            if ev.key == Key::Enter {
                if let Some(cb) = &on_submit {
                    let q = if is_controlled {
                        current_txt_for_sub.clone()
                    } else if let Some(lens) = &lens_sub
                        && let Some(ed) = lens.try_call(sa.reborrow())
                    {
                        ed.text.clone()
                    } else {
                        st_sub
                            .get::<SearchBarUiState>(&sc_sub, &k_sub)
                            .map(|s| s.draft.text.clone())
                            .unwrap_or_default()
                    };
                    cb(sa, &q, tx);
                }
                return true;
            }
            if !is_controlled && !has_active_lens && !matches!(&ev.key, Key::Escape | Key::Tab) {
                let mut next = st_sub
                    .get::<SearchBarUiState>(&sc_sub, &k_sub)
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
                    let txt = next.text.clone();
                    st_sub.update(&sc_sub, &k_sub, SearchBarUiState::default, |s| {
                        s.draft = next;
                    });
                    if txt != prev_t
                        && let Some(cb) = &on_change
                    {
                        cb(sa, &txt, tx);
                    }
                    return true;
                }
            }
            false
        });

        let fkey = input_key.clone();
        let mut field = text_input(&active_edit, font)
            .key(input_key.clone())
            .label(placeholder.clone())
            .single_line()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align_y(Align::Center)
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
                let on_chg = on_change_pool;
                field = field.on_input_change_handler(TxHandler::from_erased(move |mut sa, tx| {
                    let mut next_txt = None;
                    if let Some(ed) = plens.try_call(sa.reborrow()) {
                        antd_primitives::mirror_slot_edit(&st_c, &sc_c, &ik_c, ed);
                        let snap = ed.clone();
                        next_txt = Some(snap.text.clone());
                        st_c.update(&sc_c, &k_c, SearchBarUiState::default, |s| {
                            s.draft = snap;
                        });
                    }
                    if let (Some(txt), Some(cb)) = (next_txt.as_deref(), &on_chg) {
                        cb(sa, txt, tx);
                    }
                }));
            }
        }

        if self.disabled {
            field = field.inert();
        }
        let field = self.parts.apply_part(SearchBarPart::Input, field, theme);

        let prefix_icon = if self.loading {
            AntIcon::new(&core_icons::LOADING)
                .size(14.0)
                .color(theme.primary.text)
                .spin(true)
                .build(cx)
        } else {
            AntIcon::new(&core_icons::SEARCH)
                .size(14.0)
                .color(if self.disabled {
                    theme.color_text_disabled
                } else {
                    theme.color_text_tertiary
                })
                .build(cx)
        };
        let prefix_el = self
            .parts
            .apply_part(SearchBarPart::Prefix, prefix_icon, theme);

        let mut inner = row()
            .w_full()
            .h_full()
            .center_y()
            .gap(6.0)
            .child(prefix_el)
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .center_y()
                    .pr(if (!is_empty && self.allow_clear && !self.disabled)
                        || (self.shortcut_hint.is_some() && is_empty && !ui.focused)
                    {
                        4.0
                    } else {
                        0.0
                    })
                    .clip_x()
                    .child(field),
            );

        if self.allow_clear && !is_empty && !self.disabled {
            let st_clr = store.clone();
            let sc_clr = scope.clone();
            let k_clr = self.key.clone();
            let user_clr = self.on_clear;
            let clr_btn = FieldClearButton::new(
                format!("{}/clear", self.key),
                loc.clear_search.clone(),
            )
            .padded(2.0, theme.border_radius_xs)
            .icon_size(12.5)
            .color(theme.color_text_tertiary)
            .hover_fill(theme.color_bg_text_hover)
            .focusable(true)
            .press_on_return(true)
            .on_press(TxHandler::from_erased(move |sa, tx| {
                if !is_controlled {
                    st_clr.update(&sc_clr, &k_clr, SearchBarUiState::default, |s| {
                        s.draft = TextEdit::default();
                    });
                }
                if let Some(cb) = &user_clr {
                    cb.call(sa, tx);
                }
            }))
            .build(cx);
            inner = inner.child(
                self.parts
                    .apply_part(SearchBarPart::ClearButton, clr_btn, theme),
            );
        } else if let Some(hint) = self.shortcut_hint
            && is_empty
            && !ui.focused
        {
            let kbd_bg = alpha_over(
                theme.color_fill_tertiary,
                if theme.dark {
                    theme.color_bg_elevated
                } else {
                    theme.color_bg_container
                },
            );
            let badge = el()
                .key(format!("{}/shortcut", self.key))
                .px(5.0)
                .h(20.0)
                .radius(theme.border_radius_xs)
                .fill(kbd_bg)
                .border(1.0, theme.color_border_secondary)
                .center()
                .shrink_by(0.0)
                .child(
                    text(hint)
                        .font(theme.font_tabular(11.0).lh(14.0).family(rune::Family::Mono))
                        .color(theme.color_text_tertiary),
                );
            inner = inner.child(
                self.parts
                    .apply_part(SearchBarPart::ShortcutBadge, badge, theme),
            );
        }

        if let Some(filter) = self.filter_slot {
            let f_el = self
                .parts
                .apply_part(SearchBarPart::FilterSlot, filter.render_el(cx), theme);
            inner = inner.child(f_el);
        }

        let st_foc = store;
        let sc_foc = scope;
        let k_foc = self.key.clone();
        let shell = FieldChrome::new(&self.key)
            .variant(self.variant)
            .size(self.size)
            .disabled(self.disabled)
            .focused(ui.focused)
            .track_focus_within(false)
            .shell(inner, cx)
            .h(h)
            .chain_on_focus_within_change_handler(BoolHandler::from_erased(move |_, within, tx| {
                let prev = st_foc
                    .get::<SearchBarUiState>(&sc_foc, &k_foc)
                    .is_some_and(|s| s.focused);
                if prev == within {
                    tx.live_only();
                } else {
                    st_foc.update(&sc_foc, &k_foc, SearchBarUiState::default, |s| {
                        s.focused = within;
                    });
                }
            }));

        self.parts.apply_root(shell, theme)
    }
}
