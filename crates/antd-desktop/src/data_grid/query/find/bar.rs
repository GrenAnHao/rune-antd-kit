//! Localized Find bar modeled on AG Grid `agFindToolbarItem`.

use std::rc::Rc;

use rune::{Color, Cursor, El, Key, KeyHandler, TextEdit, Transition, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, CARET_UP};
use antd_tokens::theme::AntTheme;

use crate::data_grid::{GridPalette, GridShared, GridStoreState, grid_focus_key};
use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DataGridLocale;

use super::{close_find_shared, navigate_shared};

/// Shared Find search input used by the standalone Find bar and toolbar Find item.
pub(crate) fn build_find_search_input<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
    prefix: &str,
    close_on_escape: bool,
) -> El {
    let draft = TextEdit::new(&state.find_search);
    let input_key = format!("{}-{}-input", shared.key, prefix);
    let (sh_key, sh_esc, sh_clear, focus_key) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared), input_key.clone());
    build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}-{}-chrome", shared.key, prefix),
            input_key,
            clear_key: format!("{}-{}-clear", shared.key, prefix),
            draft: &draft,
            placeholder: dl.find_placeholder.clone(),
            clear_label: dl.find_clear.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::any(move |ev, tx| {
                match &ev.key {
                    Key::Enter => { navigate_shared(&sh_key, ev.mods.shift, tx); return true; }
                    Key::Escape => {
                        if close_on_escape { close_find_shared(&sh_esc, true, tx); } else {
                            tx.focus(grid_focus_key(&sh_esc.key), false);
                            tx.instant();
                        }
                        return true;
                    }
                    Key::Tab => return false,
                    _ => {}
                }
                let mut changed = false;
                sh_key.update(|st| {
                    let mut ed = TextEdit::new(&st.find_search);
                    ed.set_return_inserts_newline(false);
                    let _ = ed.key(ev, None);
                    if ed.text != st.find_search {
                        st.find_search = ed.text.clone();
                        st.invalidate_find();
                        changed = true;
                    }
                });
                if changed { tx.instant(); }
                changed
            }),
            on_clear: TxHandler::from_erased(move |_, tx| {
                sh_clear.update(|st| { st.find_search.clear(); st.invalidate_find(); });
                tx.focus(focus_key.clone(), false);
                tx.instant();
            }),
        },
    )
}

fn find_btn(theme: &AntTheme, key: String, label: String, enabled: bool, active: bool, child: El, on_press: TxHandler) -> El {
    let mut b = el().key(key).role("button").label(label.clone()).help(label)
        .size(22.0, 22.0).center().shrink_by(0.0).radius(theme.border_radius_xs)
        .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
        .hover_fill(theme.color_bg_text_hover)
        .cursor(if enabled { Cursor::Pointer } else { Cursor::Default })
        .focusable(enabled).keyboard_focus_only().press_on_return().on_press(on_press);
    if !enabled { b = b.disabled(true); }
    b.child(child)
}

pub(crate) fn build_find_bar<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let bar_h = (theme.control_height_sm + 10.0).max(30.0);
    let (active_num, total) = state.find_cache.borrow().match_counts();
    let has_query = !state.find_search.trim().is_empty();
    let has_matches = total > 0;
    let opts = state.find_options;

    let toggle = |suffix: &str, label: &str, glyph: &'static str, active: bool, flip: fn(&mut super::GridFindOptions)| {
        let sh = Rc::clone(shared);
        find_btn(
            theme, format!("{}-find-{suffix}", shared.key), label.to_owned(), true, active,
            text(glyph).font(if suffix == "case" { theme.font_strong() } else { theme.font_tabular(11.0) })
                .color(if active { theme.primary.base } else { theme.color_text_secondary }),
            TxHandler::from_erased(move |_, tx| {
                sh.update(|st| { flip(&mut st.find_options); st.invalidate_find(); });
                tx.instant();
            }),
        )
    };
    let case_btn = toggle("case", &dl.find_toggle_case, "Aa", opts.case_sensitive, |o| o.case_sensitive = !o.case_sensitive);
    let word_btn = toggle("word", &dl.find_whole_word, "W", opts.whole_word, |o| o.whole_word = !o.whole_word);
    let regex_btn = toggle("regex", &dl.find_regex, ".*", opts.regex, |o| o.regex = !o.regex);
    let nav_color = if has_matches { theme.color_text_secondary } else { theme.color_text_disabled };
    let (sh_prev, sh_next, sh_close) = (Rc::clone(shared), Rc::clone(shared), Rc::clone(shared));
    let prev_btn = find_btn(theme, format!("{}-find-prev", shared.key), dl.find_previous.clone(), has_matches, false, AntIcon::new(&CARET_UP).size(11.0).color(nav_color).build(cx), TxHandler::from_erased(move |_, tx| navigate_shared(&sh_prev, true, tx)));
    let next_btn = find_btn(theme, format!("{}-find-next", shared.key), dl.find_next.clone(), has_matches, false, AntIcon::new(&CARET_DOWN).size(11.0).color(nav_color).build(cx), TxHandler::from_erased(move |_, tx| navigate_shared(&sh_next, false, tx)));
    let close_btn = crate::data_grid::types::icon_button(
        el().key(format!("{}-find-close", shared.key)).role("button").label(dl.find_close.clone()).help(dl.find_close.clone()),
        theme, 22.0,
    ).shrink_by(0.0).on_press(TxHandler::from_erased(move |_, tx| close_find_shared(&sh_close, true, tx)))
        .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));

    let mut count_el = text(if has_query { format!("{active_num}/{total}") } else { String::new() })
        .key(format!("{}-find-count", shared.key))
        .font(theme.font_tabular(shared.font_size_sm))
        .color(if has_query && !has_matches { theme.error.base } else { theme.color_text_secondary })
        .shrink_by(0.0).transition(Transition::none());
    if has_query { count_el = count_el.pr(6.0); }

    row().key(format!("{}-find-bar", shared.key)).role("toolbar").label(dl.find_title.clone())
        .w_full().h(bar_h).shrink_by(0.0).px(shared.cell_pad_x).gap(6.0).items_center()
        .fill(palette.header_bg).border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color)
        .child(row().grow(1.0).min_w(80.0).max_w(260.0).h(24.0).child(build_find_search_input(cx, shared, state, dl, "find", true)))
        .child(row().items_center().gap(0.0).shrink_by(0.0).child(count_el).child(
            row().items_center().gap(2.0).shrink_by(0.0)
                .child(case_btn).child(word_btn).child(regex_btn).child(prev_btn).child(next_btn),
        ))
        .child(el().grow(1.0).min_w(0.0))
        .child(close_btn)
}
