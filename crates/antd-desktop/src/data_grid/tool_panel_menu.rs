//! Right-side column tool panel and built-in grid context menu (reusing `InlineSearchInput`,
//! `InlineCheckbox`, `SortableContext`, `DesktopActionButton`, and `crate::context_menu::ContextMenu`).

use std::rc::Rc;

use rune::{
    Chord, ChordKey, ChordMod, Color, Cursor, El, Key, KeyHandler, KeyPlatform, TextEdit,
    TxHandler, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::dnd::{
    CollisionDetection, DndContext, DragModifier, DragOverlay, DragOverlayStyle, SortingStrategy,
    array_move,
};
use antd_primitives::icons;
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::context_menu::{ContextMenu, ContextMenuItem};
use crate::inline_controls::{
    InlineCheckState, InlineCheckboxSpec, InlineSearchSpec, build_inline_checkbox,
    build_inline_search_box,
};
use crate::locale::DataGridLocale;

use super::row_model::ProjectedBacking;
use super::{
    GridPanelTab, GridPin, GridShared, GridStoreState, ResolvedColumn, update_grid_state,
};

pub(super) fn ordered_column_ids<T: 'static>(shared: &GridShared<T>, state: &GridStoreState) -> Vec<String> {
    let mut ids = Vec::with_capacity(shared.all_columns.len());
    if let Some(order) = &state.column_order {
        for id in order {
            if shared.all_columns.iter().any(|c| &c.id == id) && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
    }
    for c in &shared.all_columns {
        if !ids.contains(&c.id) {
            ids.push(c.id.clone());
        }
    }
    ids
}

/// Compact outlined panel search box shared by the Columns and Filters side-panel tabs.
pub(super) fn build_panel_search_box<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    dl: &DataGridLocale,
    state: &GridStoreState,
    placeholder: &str,
) -> El {
    let sel_mode = shared.selection_mode;
    let search = state.column_panel_search.clone();
    let draft = TextEdit::new(&search);
    let (st_k, sc_k, gk_k) = (shared.store.clone(), shared.scope.clone(), shared.key.clone());
    let (st_c, sc_c, gk_c) = (shared.store.clone(), shared.scope.clone(), shared.key.clone());
    build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}-cp-search-chrome", shared.key),
            input_key: format!("{}-cp-search-input", shared.key),
            clear_key: format!("{}-cp-search-clear", shared.key),
            draft: &draft,
            placeholder: placeholder.to_owned(),
            clear_label: dl.clear_filters.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::any(move |ev, _| {
                if matches!(ev.key, Key::Escape | Key::Tab) { return false; }
                let mut changed = false;
                st_k.update(&sc_k, &gk_k, || GridStoreState::new(sel_mode), |s| {
                    let mut ed = TextEdit::new(&s.column_panel_search);
                    ed.set_return_inserts_newline(false);
                    let _ = ed.key(ev, None);
                    if ed.text != s.column_panel_search {
                        s.column_panel_search = ed.text.clone();
                        changed = true;
                    }
                });
                changed
            }),
            on_clear: TxHandler::from_erased(move |_, _| {
                st_c.update(&sc_c, &gk_c, || GridStoreState::new(sel_mode), |s| {
                    s.column_panel_search.clear();
                });
            }),
        },
    )
}

/// Side-panel header row with localized title and close button.
pub(super) fn build_panel_header<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    title: String,
) -> El {
    let theme = cx.theme();
    let sh_close = Rc::clone(shared);
    let close_label = title.clone();
    let close_btn = super::types::icon_button(
        el()
            .key(format!("{}-cp-close", shared.key))
            .role("button")
            .label(close_label.clone())
            .help(close_label),
        theme,
        20.0,
    )
        .on_press(TxHandler::from_erased(move |_, tx| {
            sh_close.update(|st| {
            st.column_panel_open = false;
        });
            tx.instant();
        }))
        .child(text("×").font(theme.font_sm()).color(theme.color_text_tertiary));
    row()
        .key(format!("{}-cp-header", shared.key))
        .w_full()
        .gap(4.0)
        .center_y()
        .child(text(title).font(theme.font_strong()).color(theme.color_text).grow(1.0).min_w(0.0))
        .child(close_btn)
}

/// Horizontal `Columns | Filters` tab strip for the built-in side panel.
pub(super) fn build_panel_tabs<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let tab = |tag: &'static str, label: String, active: bool, target: GridPanelTab| -> El {
        let sh = Rc::clone(shared);
        el()
            .key(format!("{}-panel-tab-{tag}", shared.key))
            .role("tab")
            .label(label.clone())
            .a11y_selected(active)
            .h(24.0)
            .grow(1.0)
            .center()
            .radius(theme.border_radius_xs)
            .fill(if active { theme.primary.bg } else { Color::TRANSPARENT })
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(TxHandler::from_erased(move |_, tx| {
                sh.update(|st| {
                st.panel_tab = target;
            });
                tx.instant();
            }))
            .child(
                text(label)
                    .font(theme.font_sm())
                    .color(if active { theme.primary.base } else { theme.color_text_secondary }),
            )
    };
    row()
        .key(format!("{}-panel-tabs", shared.key))
        .w_full()
        .h(24.0)
        .gap(2.0)
        .fill(theme.color_fill_quaternary)
        .radius(theme.border_radius_xs)
        .child(tab("columns", dl.columns_panel_title.clone(), state.panel_tab == GridPanelTab::Columns, GridPanelTab::Columns))
        .child(tab("filters", dl.panel_tab_filters.clone(), state.panel_tab == GridPanelTab::Filters, GridPanelTab::Filters))
}

/// Builds the collapsible Columns/Filters side panel (AG Grid Enterprise Side Bar subset).
pub(crate) fn build_column_panel<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    dl: &DataGridLocale,
) -> El {
    if state.panel_tab == GridPanelTab::Filters {
        return super::filter_panel::build_filter_panel(cx, shared, state, dl);
    }
    let theme = cx.theme();
    let sel_mode = shared.selection_mode;
    let search = state.column_panel_search.clone();
    let search_box = build_panel_search_box(cx, shared, dl, state, dl.columns_search_placeholder.as_str());

    let ids = ordered_column_ids(shared, state);
    let ids_end = ids.clone();
    let (st_d, sc_d, gk_d) = (shared.store.clone(), shared.scope.clone(), shared.key.clone());
    let cb_reorder = shared.callbacks.on_column_reorder.clone();
    let dnd = DndContext::new(format!("{}-panel-dnd", shared.key))
        .activation_distance(4.0)
        .collision_detection(CollisionDetection::ClosestCenterY)
        .modifier(DragModifier::RestrictToVerticalAxis)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some((from, to)) = ev.sortable_indices(&ids_end) else { return };
            let mut next = ids_end.clone();
            array_move(&mut next, from, to);
            update_grid_state(&st_d, &sc_d, &gk_d, sel_mode, |st| {
                st.column_order = Some(next.clone());
            });
            if let Some(cb) = &cb_reorder { cb(s, &next, tx); }
        })
        .open(cx);
    let sortable = dnd
        .sortable(ids.clone())
        .container_id("column-panel")
        .strategy(SortingStrategy::VerticalList);

    let query = search.trim().to_ascii_lowercase();
    let mut list = col().w_full().gap(2.0);
    let ordered_cols: Vec<_> = ids
        .iter()
        .filter_map(|id| shared.all_columns.iter().find(|c| &c.id == id).cloned())
        .collect();
    for def in &ordered_cols {
        let title = def.title.search_text().unwrap_or(&def.id).to_owned();
        if !query.is_empty()
            && !super::row_model::contains_ascii_ci(&title, &query)
            && !super::row_model::contains_ascii_ci(&def.id, &query)
        {
            continue;
        }
        let visible = !state.hidden_columns.contains(&def.id);
        let pin = state.pins.get(&def.id).copied().unwrap_or(def.fixed);
        let col_id = def.id.clone();
        let sh_cb = Rc::clone(shared);
        let cid_cb = col_id.clone();
        let on_toggle = TxHandler::from_erased(move |_, _| {
            sh_cb.update(|st| {
            if !st.hidden_columns.remove(&cid_cb) {
                st.hidden_columns.insert(cid_cb.clone());
            }
        });
        });
        let cb = build_inline_checkbox(
            cx,
            InlineCheckboxSpec {
                key: format!("{}-cp-chk-{}", shared.key, col_id),
                label: title.clone(),
                state: if visible { InlineCheckState::Checked } else { InlineCheckState::Unchecked },
                disabled: false,
                dense: true,
                on_press: Some(on_toggle),
            },
        );
        let pin_btn = |tag: &'static str, label: &'static str, target: GridPin| {
            let sh_p = Rc::clone(shared);
            let cid_p = col_id.clone();
            super::types::icon_button(
                el()
                    .key(format!("{}-cp-{tag}-{}", shared.key, col_id))
                    .role("button")
                    .label(label.to_owned())
                    .help(label.to_owned()),
                theme,
                20.0,
            )
            .on_press(TxHandler::from_erased(move |sa, tx| {
                    sh_p.update(|st| {
                    st.pins.insert(cid_p.clone(), target);
                });
                    if let Some(cb) = &sh_p.callbacks.on_pin_change {
                        cb(sa, &cid_p, target, tx);
                    }
                }))
                .child(text(label).font(theme.font_sm()).color(theme.color_text_tertiary))
        };
        let pin_mark = match pin {
            GridPin::Left => "L",
            GridPin::Right => "R",
            GridPin::None => "-",
        };
        let item = sortable.item(&col_id);
        let grip = item.attach_handle(
            el()
                .key(format!("{}-cp-grip-{}", shared.key, col_id))
                .role("button")
                .label(title.clone())
                .size(14.0, 20.0)
                .center()
                .cursor(Cursor::Grab)
                .child(text("⋮⋮").font(theme.font_tabular(9.0)).color(theme.color_text_quaternary)),
        );
        let row_el = row()
            .key(format!("{}-cp-row-{}", shared.key, col_id))
            .w_full()
            .h(24.0)
            .gap(4.0)
            .center_y()
            .child(grip)
            .child(cb)
            .child(text(title).font(theme.font_sm()).color(theme.color_text).truncate().grow(1.0).min_w(0.0))
            .child(text(pin_mark).font(theme.font_tabular(10.0)).color(theme.primary.base))
            .child(pin_btn("pin-left", "L", GridPin::Left))
            .child(pin_btn("pin-right", "R", GridPin::Right))
            .child(pin_btn("unpin", "U", GridPin::None));
        list = list.child(item.attach_droppable(row_el));
    }

    let titles: Vec<(String, String)> = shared
        .all_columns
        .iter()
        .map(|c| (c.id.clone(), c.title.search_text().unwrap_or(&c.id).to_owned()))
        .collect();
    DragOverlay::new(&dnd)
        .key(format!("{}-cp-overlay", shared.key))
        .style(DragOverlayStyle::Raw)
        .push(cx, move |active| {
            let label = titles.iter().find(|(id, _)| id == &active.id).map_or(active.id.clone(), |(_, t)| t.clone());
            row()
                .w_full()
                .h_full()
                .px(8.0)
                .center_y()
                .radius(theme.border_radius_sm)
                .fill(theme.color_bg_elevated)
                .border(1.0, theme.primary.border)
                .child(text(label).font(theme.font_sm()).color(theme.color_text).truncate())
        });

    let sh_fit = Rc::clone(shared);
    let est_vp_w = if state.col_window.viewport_w > 1.0 { state.col_window.viewport_w } else { 900.0 - 210.0 };
    let fit_btn = DesktopActionButton::new(dl.size_columns_to_fit.clone())
        .key(format!("{}-cp-fit-btn", shared.key))
        .size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            let st = sh_fit.store.get::<GridStoreState>(&sh_fit.scope, &sh_fit.key)
                .unwrap_or_else(|| GridStoreState::new(sh_fit.selection_mode));
            let (cols, _, _, _) = super::column_dnd::resolve_columns(&sh_fit.all_columns, &st);
            if cols.is_empty() { return; }
            let total: f32 = cols.iter().map(|c| c.width).sum::<f32>().max(1.0);
            let scale = (est_vp_w / total).max(0.5);
            sh_fit.update(|s| {
            for c in &cols {
                let w = (c.width * scale).clamp(c.def.min_width, c.def.max_width);
                s.column_widths.insert(c.def.id.clone(), w);
            }
        });
            tx.instant();
        }))
        .build(cx);
    let sh_rst = Rc::clone(shared);
    let reset_btn = DesktopActionButton::new(dl.reset_column_widths.clone())
        .key(format!("{}-cp-reset-btn", shared.key))
        .size(ComponentSize::Small)
        .on_press_handler(TxHandler::from_erased(move |_, tx| {
            sh_rst.update(|st| {
            st.column_widths.clear();
            st.hidden_columns.clear();
        });
            tx.instant();
        }))
        .build(cx);
    let mut body_scroll = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(rune::ScrollSpec::default())
        .gap(6.0)
        .child(list);
    if let Some(rg_section) = super::row_group_panel::build_panel_row_group_section(cx, shared, state, dl) {
        body_scroll = body_scroll.child(rg_section);
    }
    col()
        .key(format!("{}-column-panel", shared.key))
        .w(206.0)
        .h_full()
        .shrink_by(0.0)
        .px(8.0)
        .py(8.0)
        .gap(6.0)
        .fill(theme.color_bg_container)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.color_border_secondary)
        .child(build_panel_header(cx, shared, dl.columns_panel_title.clone()))
        .child(build_panel_tabs(cx, shared, state, dl))
        .child(search_box)
        .child(body_scroll)
        .child(fit_btn)
        .child(reset_btn)
}

/// What the clipboard actions can act on for the current selection.
struct SelectionAbilities {
    has_selection: bool,
    has_editable: bool,
}

fn selection_abilities<T: 'static>(sh: &GridShared<T>, st: &GridStoreState) -> SelectionAbilities {
    let is_data_row = |r: usize| sh.display.is_data_row(r);
    let editable_cols = |c0: usize, c1: usize| {
        sh.columns.get(c0..=c1.min(sh.columns.len().saturating_sub(1)))
            .is_some_and(|cols| cols.iter().any(|c| c.def.is_editable()))
    };
    let (mut has_selection, mut has_editable) = (false, false);
    let last_row = sh.display.len().saturating_sub(1);
    for ((r0, c0), (r1, c1)) in st.normalized_cell_ranges() {
        if r0 <= last_row && (r0..=r1.min(last_row)).any(is_data_row) {
            has_selection = true;
            has_editable |= editable_cols(c0, c1);
        }
    }
    if let Some((r, c)) = st.active_cell
        && is_data_row(r)
    {
        has_selection = true;
        has_editable |= sh.columns.get(c).is_some_and(|col| col.def.is_editable());
    }
    if st.selection.selected().iter().any(|&r| is_data_row(r)) {
        has_selection = true;
        has_editable |= sh.columns.iter().any(|c| c.def.is_editable());
    }
    SelectionAbilities { has_selection, has_editable }
}

/// The column a context-menu action targets (right-clicked cell first, then the active cell).
fn context_target<'a, T: 'static>(sh: &'a GridShared<T>, st: &GridStoreState) -> Option<&'a ResolvedColumn<T>> {
    let col = st.context_cell.map(|(_, c)| c).or_else(|| st.active_cell.map(|(_, c)| c))?;
    sh.columns.get(col)
}

/// Platform-labelled primary shortcut hint (`Ctrl+C` on Windows, `⌘C` on macOS).
fn primary_shortcut(ch: char, shift: bool) -> String {
    let chord = Chord::new(ChordKey::Char(ch)).with(ChordMod::Primary);
    let chord = if shift { chord.with(ChordMod::Shift) } else { chord };
    chord.label_on(if cfg!(target_os = "macos") { KeyPlatform::Mac } else { KeyPlatform::Windows })
}

/// Builds the right-click `ContextMenu` (AG Grid default context menu layout): clipboard actions
/// with icons and shortcut hints, export and column-chooser groups, then actions scoped to the
/// targeted column (sort / pin / auto-fit / hide) and grid-wide column and group actions. Items
/// that cannot act on the current selection are disabled instead of silently doing nothing.
pub(crate) fn build_grid_context_menu<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
) -> ContextMenu {
    let desktop = cx.locale_ext::<crate::locale::DesktopLocale>();
    let dl = &desktop.data_grid;
    let menu_key = format!("{}-grid-ctx-menu", shared.key);

    let sh_close = Rc::clone(shared);
    let menu = ContextMenu::new(menu_key).min_width(248.0).max_height(600.0).on_open_change_any(Rc::new(move |_, open, _| {
        if !open {
            sh_close.update(|st| {
                st.open_context_menu = None;
            });
        }
    }));

    let st = shared.store.get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let abilities = selection_abilities(shared, &st);
    let target = context_target(shared, &st);
    let can_paste = st.active_cell.is_some()
        && shared.host.read_clipboard_text().is_some_and(|text| !text.is_empty());
    let current_sort = target
        .and_then(|col| st.sorts.iter().find(|s| s.column_id == col.def.id))
        .map(|s| s.order);
    let has_groups = !shared.group_config.columns.is_empty() || shared.tree_parent.is_some();

    macro_rules! action {
        ($key:expr, $label:expr, $icon:expr, $shortcut:expr, $disabled:expr,
         |$sh:ident, $sa:ident, $tx:ident| $body:block) => {{
            let mut item = ContextMenuItem::new($key, $label).icon($icon).disabled($disabled);
            let shortcut: Option<String> = $shortcut;
            if let Some(hint) = shortcut {
                item = item.shortcut(hint);
            }
            let $sh = Rc::clone(shared);
            item.on_press_any(TxHandler::from_erased(move |$sa, $tx| $body))
        }};
    }

    let copy_item = action!("ctx-copy", dl.copy_selection.clone(), &icons::COPY,
        Some(primary_shortcut('c', false)), !abilities.has_selection, |sh, sa, tx| {
            let _ = super::range_selection::perform_copy_with_headers(&sh, false, false, sa, tx);
        });
    let copy_h_item = action!("ctx-copy-h", dl.copy_with_headers.clone(), &icons::COPY,
        Some(primary_shortcut('c', true)), !abilities.has_selection, |sh, sa, tx| {
            let group = sh.copy_group_headers;
            let _ = super::range_selection::perform_copy_with_headers(&sh, true, group, sa, tx);
        });
    let copy_gh_item = action!("ctx-copy-gh", dl.copy_with_group_headers.clone(), &icons::COPY,
        None, !abilities.has_selection, |sh, sa, tx| {
            let _ = super::range_selection::perform_copy_with_headers(&sh, true, true, sa, tx);
        });
    let cut_item = action!("ctx-cut", dl.cut_selection.clone(), &icons::SCISSOR,
        Some(primary_shortcut('x', false)), !abilities.has_editable, |sh, sa, tx| {
            super::range_selection::perform_cut(&sh, sa, tx);
        });
    let paste_item = action!("ctx-paste", dl.paste_selection.clone(), &icons::SNIPPETS,
        Some(primary_shortcut('v', false)), !can_paste, |sh, sa, tx| {
            super::range_selection::perform_paste(&sh, sa, tx);
        });
    let delete_item = action!("ctx-delete", dl.clear_selection.clone(), &icons::DELETE,
        Some(desktop.shortcuts.key_delete.clone()), !abilities.has_editable, |sh, sa, tx| {
            super::range_selection::perform_clear(&sh, sa, tx);
        });
    let find_item = action!("ctx-find", dl.find_title.clone(), &icons::SEARCH,
        Some(primary_shortcut('f', false)), false, |sh, _sa, tx| {
            sh.update(|st| {
                st.find_bar_open = true;
            });
            tx.focus(format!("{}-find-input", sh.key), false);
            tx.instant();
        });

    let (t_csv_h, t_csv_r, t_xlsx, t_pdf) = (
        dl.export_csv_headers.clone(),
        dl.export_csv_rows.clone(),
        dl.export_excel.clone(),
        dl.export_pdf.clone(),
    );
    let export_sub = ContextMenuItem::submenu("ctx-export", dl.export_menu.clone(), vec![
        action!("ctx-export-h", t_csv_h.clone(), &icons::FILE_TEXT, None, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key)
                .unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_csv {
                let csv = super::range_selection::serialize_selection_csv(&sh, &st, true, true);
                cb(sa, &csv, tx);
            } else {
                let sh_b = Rc::clone(&sh);
                super::export_data::save_export_via_host(&sh.host, sa, tx, t_csv_h.clone(), &sh.key, "csv", "CSV", move || {
                    super::export_data::csv_with_utf8_bom(&super::range_selection::serialize_selection_csv(&sh_b, &st, true, true))
                });
            }
        }),
        action!("ctx-export-rows", t_csv_r.clone(), &icons::FILE_TEXT, None, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key)
                .unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_csv {
                let csv = super::range_selection::serialize_selection_csv(&sh, &st, false, false);
                cb(sa, &csv, tx);
            } else {
                let sh_b = Rc::clone(&sh);
                super::export_data::save_export_via_host(&sh.host, sa, tx, t_csv_r.clone(), &sh.key, "csv", "CSV", move || {
                    super::export_data::csv_with_utf8_bom(&super::range_selection::serialize_selection_csv(&sh_b, &st, false, false))
                });
            }
        }),
        action!("ctx-export-xlsx", t_xlsx.clone(), &icons::FILE_EXCEL, None, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key)
                .unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_excel {
                let bytes = super::excel::build_xlsx(&sh, &st, true, true);
                cb(sa, &bytes, tx);
            } else {
                let sh_b = Rc::clone(&sh);
                super::export_data::save_export_via_host(&sh.host, sa, tx, t_xlsx.clone(), &sh.key, "xlsx", "Excel", move || {
                    super::excel::build_xlsx(&sh_b, &st, true, true)
                });
            }
        }),
        action!("ctx-export-pdf", t_pdf.clone(), &icons::FILE_PDF, None, false, |sh, sa, tx| {
            let st = sh.store.get::<GridStoreState>(&sh.scope, &sh.key)
                .unwrap_or_else(|| GridStoreState::new(sh.selection_mode));
            if let Some(cb) = &sh.callbacks.on_export_pdf {
                let bytes = super::pdf::build_pdf(&sh, &st, true, true);
                cb(sa, &bytes, tx);
            } else {
                let sh_b = Rc::clone(&sh);
                super::export_data::save_export_via_host(&sh.host, sa, tx, t_pdf.clone(), &sh.key, "pdf", "PDF", move || {
                    super::pdf::build_pdf(&sh_b, &st, true, true)
                });
            }
        }),
    ]).icon(&icons::TABLE);
    let columns_item = action!("ctx-columns", dl.columns_panel_button.clone(), &icons::APPSTORE,
        None, false, |sh, _sa, tx| {
            sh.update(|st| {
                st.column_panel_open = true;
                st.panel_tab = GridPanelTab::Columns;
            });
            tx.instant();
        });

    // Column-scoped actions (shared with the header column menu).
    let mut column_items: Vec<ContextMenuItem> = Vec::new();
    if let Some(col) = target {
        let col_id = col.def.id.clone();
        if col.def.sortable {
            column_items.extend(super::column_actions::sort_menu_items(shared, &col_id, current_sort, "ctx-sort", dl));
            column_items.push(ContextMenuItem::divider());
        }
        let current_pin = st.pins.get(&col_id).copied().unwrap_or(col.def.fixed);
        column_items.push(super::column_actions::pin_menu_item(shared, &col_id, current_pin, "ctx-pin", dl));
        column_items.push(super::column_actions::autofit_column_item(shared, col, "ctx-autofit-col", dl.auto_fit_column.clone()));
        column_items.push(super::column_actions::hide_column_item(shared, &col_id, "ctx-hide-col", dl.hide_column.clone()));
        let col_title = col.def.title.search_text().unwrap_or(&col_id).to_owned();
        if let Some(gi) = super::row_group_panel::group_menu_item(
            shared, &col_id, &col_title, col.def.enable_row_group, "ctx", dl,
        ) {
            column_items.push(gi);
        }
    }

    let autofit_all_item = action!("ctx-autofit", dl.auto_fit_all_columns.clone(), &icons::COLUMN_WIDTH,
        None, false, |sh, _sa, tx| {
            sh.update(|st| {
                st.column_widths.clear();
            });
            tx.instant();
        });
    let reset_item = action!("ctx-reset", dl.reset_column_widths.clone(), &icons::RELOAD,
        None, false, |sh, _sa, tx| {
            sh.update(|st| {
                st.column_widths.clear();
                st.hidden_columns.clear();
            });
            tx.instant();
        });
    let expand_item = action!("ctx-expand", dl.expand_all_groups.clone(), &icons::MENU_UNFOLD,
        None, false, |sh, _sa, _tx| {
            sh.update(|st| {
                st.expanded_groups.clear();
                st.collapsed_tree.clear();
                st.cached_projection = None;
            });
        });
    let collapse_item = action!("ctx-collapse", dl.collapse_all_groups.clone(), &icons::MENU_FOLD,
        None, false, |sh, _sa, _tx| {
            let keys: Vec<String> = match &sh.display.backing {
                ProjectedBacking::Identity { .. } | ProjectedBacking::FlatIndices(_) => Vec::new(),
                ProjectedBacking::Nodes(nodes) => nodes.iter().filter_map(|n| match n {
                    super::row_model::DisplayRowNode::Group(g) => Some(g.group_key.clone()),
                    super::row_model::DisplayRowNode::Data { tree_parent: Some(_), orig_idx, .. } => {
                        sh.row_key_at(*orig_idx, None)
                    }
                    _ => None,
                }).collect(),
            };
            sh.update(|st| {
                for k in keys {
                    st.expanded_groups.insert(k.clone());
                    st.collapsed_tree.insert(k);
                }
                st.cached_projection = None;
            });
        });

    let mut note_items: Vec<ContextMenuItem> = Vec::new();
    if shared.notes_enabled
        && let Some((dr, vc)) = st.context_cell.or(st.active_cell)
        && shared.display.is_data_row(dr)
        && let Some(orig) = shared.display.orig_index(dr)
        && let Some(col) = shared.columns.get(vc)
        && let Some(row_id) = shared.row_key_at(orig, None)
    {
        let col_id = col.def.id.clone();
        let existing = shared.notes.borrow().get(&row_id).and_then(|m| m.get(&col_id)).cloned();
        let (label, key) = if existing.is_some() {
            (dl.edit_note.clone(), "ctx-note-edit")
        } else {
            (dl.add_note.clone(), "ctx-note-edit")
        };
        let (sh, rid, cid) = (Rc::clone(shared), row_id.clone(), col_id.clone());
        note_items.push(
            ContextMenuItem::new(key, label).icon(&icons::EDIT).on_press_any(TxHandler::from_erased(
                move |_, tx| super::notes::open_note_editor(&sh, &rid, &cid, tx),
            )),
        );
        if let Some(note) = existing
            && !note.read_only
        {
            let (sh, rid, cid) = (Rc::clone(shared), row_id, col_id);
            note_items.push(
                ContextMenuItem::new("ctx-note-remove", dl.note_remove.clone())
                    .icon(&icons::DELETE)
                    .danger(true)
                    .on_press_any(TxHandler::from_erased(move |sa, tx| {
                        sh.update(|st| {
                            st.open_context_menu = None;
                        });
                        super::notes::remove_note_ui(&sh, &rid, &cid, sa, tx);
                    })),
            );
        }
    }

    // Cell-level note actions sit with the other clipboard/cell actions so they stay reachable
    // without scrolling in short windows; grid-wide actions follow below.
    let mut menu = menu
        .item(copy_item)
        .item(copy_h_item)
        .item(copy_gh_item)
        .item(cut_item)
        .item(paste_item)
        .item(delete_item)
        .item(find_item);
    let undo_items = super::undo_redo::build_context_menu_items(
        shared, &st, dl, primary_shortcut('z', false), primary_shortcut('y', false),
    );
    if !undo_items.is_empty() {
        menu = menu.item(ContextMenuItem::divider());
        for item in undo_items {
            menu = menu.item(item);
        }
    }
    if !note_items.is_empty() {
        menu = menu.item(ContextMenuItem::divider());
        for item in note_items {
            menu = menu.item(item);
        }
    }
    let mut menu = menu
        .item(ContextMenuItem::divider())
        .item(export_sub);
    if let Some(chart_item) = super::range_chart::build_chart_context_menu_item(shared, abilities.has_selection, dl) {
        menu = menu.item(chart_item);
    }
    menu = menu.item(columns_item);
    if !column_items.is_empty() {
        menu = menu.item(ContextMenuItem::divider());
        for item in column_items {
            menu = menu.item(item);
        }
    }
    menu = menu
        .item(ContextMenuItem::divider())
        .item(autofit_all_item)
        .item(reset_item);
    if has_groups {
        menu = menu
            .item(ContextMenuItem::divider())
            .item(expand_item)
            .item(collapse_item);
    }
    menu
}

/// Attaches the rich right-click `ContextMenu` onto the grid frame and opens it when a cell
/// secondary press recorded `GridStoreState::open_context_menu`.
pub(crate) fn attach_grid_context_menu<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    frame: El,
    trigger_key: &str,
) -> El {
    // The full menu item tree is only materialized while a secondary press is open, avoiding
    // rebuilding ~20 closures/locale clones on every ordinary grid frame.
    let Some((_, _, _, x, y)) = state.open_context_menu else {
        return frame;
    };
    let menu = build_grid_context_menu(cx, shared);
    let frame = menu.clone().trigger_focus_key(trigger_key).attach_silent(cx, frame);
    menu.push_open(cx, None, [x, y], trigger_key);
    frame
}
