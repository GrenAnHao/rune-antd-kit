//! TSV clipboard serialization (`Mod+C`) via [`DesktopHost`](antd_primitives::host::DesktopHost) and
//! localized selection summary / action footer for [`VirtualDataGrid`](super::VirtualDataGrid).

use std::rc::Rc;

use rune::{Cursor, El, Icon, KeyEvent, StateAccess, Tx, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::host::DesktopHost;
use antd_primitives::icons::{AntIcon, APPSTORE, COPY, RELOAD};
use antd_tokens::types::ComponentSize;

use crate::action_button::DesktopActionButton;
use crate::locale::DataGridLocale;

use super::{
    GridColumn, GridPalette, GridRows, GridShared, GridStoreState, selected_cell_count,
    };

/// Returns `true` when `ev` represents the platform primary-modifier copy chord (`Ctrl+C` / `Cmd+C`).
pub fn is_copy_shortcut(ev: &KeyEvent) -> bool {
    if ev.mods.shift || ev.mods.alt {
        return false;
    }
    super::excel_keys::is_primary_char(ev, 'c')
}

/// Serializes `selected_orig_rows` across `columns` as a RFC-style TSV payload using
/// [`rune_headless::format_tsv`] compatible escaping.
pub fn serialize_selection_tsv<T: 'static>(
    columns: &[GridColumn<T>],
    rows: &GridRows<T>,
    selected_orig_rows: &[usize],
) -> String {
    if selected_orig_rows.is_empty() || columns.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let mut rows_written = false;
    let single = columns.len() == 1;
    for &orig_idx in selected_orig_rows {
        rows.with_row(orig_idx, |row| {
            if rows_written {
                out.push('\n');
            }
            rows_written = true;
            for (ci, col) in columns.iter().enumerate() {
                if ci > 0 {
                    out.push('\t');
                }
                let text = col.extract_text(row, orig_idx);
                if single && text.is_empty() {
                    out.push_str("\"\"");
                } else {
                    super::export_data::push_tsv_cell(&mut out, &text);
                }
            }
        });
    }
    out
}

/// Writes a non-empty TSV `tsv` payload through `host.write_clipboard_text(...)`.
pub fn copy_selection_to_host(host: &dyn DesktopHost, tsv: &str) -> bool {
    if tsv.is_empty() {
        return false;
    }
    host.write_clipboard_text(tsv)
}

pub(super) fn serialize_grid_selection_tsv<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
) -> String {
    if shared.columns.is_empty() || shared.display.is_empty() {
        return String::new();
    }
    let tsv = super::range_selection::serialize_selection_tsv_for(shared, state, false, false);
    if !tsv.is_empty() {
        return tsv;
    }
    if shared.cell_selection
        && let Some((r, c)) = state.active_cell
        && let Some(orig_idx) = shared.display.orig_index(r)
        && let Some(col_res) = shared.columns.get(c)
        && let Some(text) = shared
            .rows
            .with_row(orig_idx, |row| col_res.def.extract_text(row, orig_idx))
    {
        if text.is_empty() {
            return "\"\"".to_owned();
        }
        let mut out = String::new();
        super::export_data::push_tsv_cell(&mut out, &text);
        return out;
    }
    String::new()
}

pub(super) fn perform_copy<T: 'static>(
    shared: &Rc<GridShared<T>>,
    sa: StateAccess<'_>,
    tx: &mut Tx,
) -> Option<String> {
    let state = shared
        .store
        .get::<GridStoreState>(&shared.scope, &shared.key)
        .unwrap_or_else(|| GridStoreState::new(shared.selection_mode));
    let tsv = serialize_grid_selection_tsv(shared, &state);
    if tsv.is_empty() {
        return None;
    }
    let _ = copy_selection_to_host(shared.host.as_ref(), &tsv);
    if let Some(cb) = &shared.callbacks.on_copy {
        cb(sa, &tsv, tx);
    }
    flash_copied_cells(shared, tx);
    Some(tsv)
}

/// Acknowledges a completed copy: every copied cell flashes once (AG Grid copy flash).
pub(super) fn flash_copied_cells<T: 'static>(shared: &GridShared<T>, tx: &mut Tx) {
    if let Some(st) = shared.store.get::<GridStoreState>(&shared.scope, &shared.key) {
        st.copy_flash.borrow_mut().fire();
        tx.instant();
    }
}

/// Compact AG Grid-style status-bar icon action (ghost button with tooltip and focus chrome).
fn footer_icon_button(
    cx: &UiCtx,
    key: String,
    icon: &'static Icon,
    label: String,
    disabled: bool,
    on_press: TxHandler,
) -> El {
    let theme = cx.theme();
    let color = if disabled {
        theme.color_text_disabled
    } else {
        theme.color_text_secondary
    };
    let mut btn = row()
        .key(key)
        .role("button")
        .label(label.clone())
        .size(24.0, 24.0)
        .center()
        .shrink_by(0.0)
        .radius(theme.border_radius_xs)
        .child(AntIcon::new(icon).size(14.0).color(color).build(cx));
    if disabled {
        btn = btn.disabled(true).cursor(Cursor::NotAllowed);
    } else {
        btn = btn
            .hover_fill(theme.color_bg_text_hover)
            .press_fill(theme.color_bg_text_active)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .focus_ring(3.0, 1.0, theme.primary.border)
            .help(label)
            .on_press(on_press);
    }
    btn
}

/// Builds the bottom selection status & clipboard/reset action bar.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_grid_footer<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    footer_h: f32,
    copy_enabled: bool,
    copy_label_override: Option<&str>,
    reset_label_override: Option<&str>,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let cell_count = if shared.cell_selection
        && (state.range_count() > 0
            || state.cell_range.is_some()
            || state.selection.selected().len() <= 1)
    {
        selected_cell_count(state)
    } else {
        0
    };
    let row_count = state
        .selection
        .selected()
        .iter()
        .filter(|&&i| i < shared.display.len())
        .count();

    let summary_text = if cell_count > 0 {
        dl.format_selected_cells_count(cell_count)
    } else if row_count > 0 {
        dl.format_selected_rows_count(row_count)
    } else {
        String::new()
    };
    let has_selection = cell_count > 0 || row_count > 0;

    let mut bar = row()
        .key(format!("{}-footer", shared.key))
        .w_full()
        .h(footer_h)
        .shrink_by(0.0)
        .px(shared.cell_pad_x)
        .gap(theme.padding_xs)
        .items_center()
        .clip_x()
        .fill(palette.footer_bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);

    if state.batch_editing {
        let pending = super::batch::batch_pending_count(&state.batch_edits);
        let pending_label = dl
            .batch_pending_template
            .replace("{count}", &pending.to_string());
        bar = bar.child(
            text(pending_label)
                .key(format!("{}-batch-count", shared.key))
                .font(theme.font_tabular(shared.font_size_sm))
                .color(theme.warning.base)
                .truncate(),
        );
        let sh_save = Rc::clone(shared);
        bar = bar.child(
            DesktopActionButton::new(dl.batch_commit.clone())
                .key(format!("{}-batch-save", shared.key))
                .size(ComponentSize::Small)
                .disabled(pending == 0)
                .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                    super::batch::commit_batch_store(
                        &sh_save.store,
                        &sh_save.scope,
                        &sh_save.key,
                        sh_save.selection_mode,
                        sa,
                        tx,
                    );
                    tx.focus(super::grid_focus_key(&sh_save.key), false);
                }))
                .build(cx),
        );
        let sh_cancel = Rc::clone(shared);
        bar = bar.child(
            DesktopActionButton::new(dl.batch_cancel.clone())
                .key(format!("{}-batch-cancel", shared.key))
                .size(ComponentSize::Small)
                .on_press_handler(TxHandler::from_erased(move |_, tx| {
                    sh_cancel.update(|st| {
                        let _ = super::batch::reset_batch_state(st);
                    });
                    tx.focus(super::grid_focus_key(&sh_cancel.key), false);
                    tx.instant();
                }))
                .build(cx),
        );
    }

    let has_summary = !summary_text.is_empty();
    if has_summary {
        bar = bar.child(
            text(summary_text)
                .key(format!("{}-selection-summary", shared.key))
                .font(theme.font_tabular(shared.font_size_sm))
                .color(theme.color_text_secondary)
                .truncate(),
        );
    }

    if let Some(agg) = super::status_bar::compute_selection_agg(shared, state) {
        if has_summary {
            bar = bar.child(
                el()
                    .key(format!("{}-footer-divider", shared.key))
                    .w(1.0)
                    .h(14.0)
                    .shrink_by(0.0)
                    .fill(palette.border_color),
            );
        }
        bar = bar.child(super::status_bar::build_agg_strip(cx, theme, agg, dl));
    }

    bar = bar.child(el().grow(1.0).min_w(0.0));

    let visible_rows = shared.display.data_row_count();
    let row_count_text = super::status_bar::format_row_count(
        visible_rows,
        shared.rows.len(),
        shared.is_infinite,
        &dl.group_count_suffix,
    );
    bar = bar.child(
        text(row_count_text)
            .key(format!("{}-status-rows", shared.key))
            .font(theme.font_tabular(shared.font_size_sm))
            .color(theme.color_text_tertiary)
            .truncate(),
    );

    let sh_btn = Rc::clone(shared);
    bar = bar.child(footer_icon_button(
        cx,
        format!("{}-columns-btn", shared.key),
        &APPSTORE,
        dl.columns_panel_button.clone(),
        false,
        TxHandler::from_erased(move |_, tx| {
            sh_btn.update(|st| st.column_panel_open = !st.column_panel_open);
            tx.instant();
        }),
    ));

    if !state.column_widths.is_empty() {
        let reset_label = reset_label_override
            .unwrap_or(dl.reset_column_widths.as_str())
            .to_owned();
        let sh_reset = Rc::clone(shared);
        bar = bar.child(footer_icon_button(
            cx,
            format!("{}-reset-widths-btn", shared.key),
            &RELOAD,
            reset_label,
            false,
            TxHandler::from_erased(move |_, tx| {
                sh_reset.update(|st| st.column_widths.clear());
                tx.instant();
            }),
        ));
    }

    if copy_enabled {
        let copy_label = copy_label_override
            .unwrap_or(dl.copy_selection.as_str())
            .to_owned();
        let sh_copy = Rc::clone(shared);
        bar = bar.child(footer_icon_button(
            cx,
            format!("{}-copy-btn", shared.key),
            &COPY,
            copy_label,
            !has_selection,
            TxHandler::from_erased(move |sa, tx| {
                perform_copy(&sh_copy, sa, tx);
            }),
        ));
    }

    bar
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, KeyEvent, Mods, PhysicalInput};

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use super::{is_copy_shortcut, serialize_selection_tsv};
    use crate::data_grid::{GridColumn, GridRows, VirtualDataGrid};
    use crate::locale::DesktopLocale;

    #[derive(Clone)]
    struct Row {
        id: String,
        col_a: String,
        col_b: String,
    }

    fn make_rows() -> GridRows<Row> {
        GridRows::from(vec![
            Row { id: "r0".into(), col_a: "Alpha".into(), col_b: "10".into() },
            Row { id: "r1".into(), col_a: "Beta".into(), col_b: "20".into() },
            Row { id: "r2".into(), col_a: "Gamma\tDelta".into(), col_b: "30".into() },
            Row { id: "r3".into(), col_a: "Epsilon".into(), col_b: "40".into() },
        ])
    }

    fn make_cols() -> Vec<GridColumn<Row>> {
        vec![
            GridColumn::text("id", "ID", |r: &Row| r.id.clone()).width(80.0),
            GridColumn::text("a", "Col A", |r: &Row| r.col_a.clone()).width(140.0),
            GridColumn::text("b", "Col B", |r: &Row| r.col_b.clone()).numeric(true).width(100.0),
        ]
    }

    #[test]
    fn tsv_serialization_and_shortcut_detection() {
        assert!(is_copy_shortcut(&KeyEvent { key: Key::Command('c'), mods: Mods::CMD }));
        assert!(is_copy_shortcut(&KeyEvent { key: Key::Text("c".into()), mods: Mods::CTRL }));
        assert!(!is_copy_shortcut(&KeyEvent {
            key: Key::Text("c".into()),
            mods: Mods { ctrl: true, shift: true, ..Mods::NONE },
        }));
        assert!(!is_copy_shortcut(&KeyEvent { key: Key::Text("v".into()), mods: Mods::CTRL }));

        let tsv = serialize_selection_tsv(&make_cols(), &make_rows(), &[0, 2]);
        assert!(tsv.starts_with("r0\tAlpha\t10\n"));
        assert!(tsv.contains("\"Gamma\tDelta\""));
    }

    #[test]
    fn mod_c_copies_selected_rows_and_cell_range_to_headless_host() {
        #[derive(Default)]
        struct State {
            copied: Rc<RefCell<String>>,
        }
        let copied = Rc::new(RefCell::new(String::new()));
        let mut h = RuneTestHarness::with_config(
            State { copied: Rc::clone(&copied) },
            |_, cx| {
                VirtualDataGrid::new("gcb", make_cols(), make_rows(), |r| r.id.clone())
                    .on_copy::<State>(|s, tsv, _| *s.copied.borrow_mut() = tsv.to_owned())
                    .build(cx)
            },
            (460.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);

        h.click_key("gcb-c-r0-a");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
        h.click_key("gcb-c-r1-a");
        h.runtime_mut().physical_input(PhysicalInput::Modifiers(Mods::NONE));
        h.pump_frames(2, 0.016);

        h.press_key_with_mods(Key::Text("c".into()), Mods::CTRL);
        h.pump_frames(2, 0.016);
        assert_eq!(h.host().clipboard_text().as_deref(), Some("r0\tAlpha\t10\nr1\tBeta\t20"));
        assert_eq!(copied.borrow().as_str(), "r0\tAlpha\t10\nr1\tBeta\t20");

        let mut hc = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("gcell", make_cols(), make_rows(), |r| r.id.clone())
                    .cell_selection(true)
                    .build(cx)
            },
            (460.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        hc.pump_frames(2, 0.016);
        hc.click_key("gcell-c-r1-a");
        hc.press_key_with_mods(Key::Right, Mods::SHIFT);
        hc.press_key_with_mods(Key::Command('c'), Mods::CMD);
        hc.pump_frames(2, 0.016);
        assert_eq!(hc.host().clipboard_text().as_deref(), Some("Beta\t20"));
    }

    #[test]
    fn localized_empty_text_selection_summary_and_footer_buttons() {
        let mut h_zh = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("gzh", make_cols(), GridRows::<Row>::from(Vec::new()), |r| r.id.clone())
                    .build(cx)
            },
            (440.0, 280.0),
            ThemeConfig::default(),
            AntLocale::zh_cn(),
        );
        h_zh.pump_frames(2, 0.016);
        let zh_loc = AntLocale::zh_cn();
        let zh_dl = &zh_loc.ext::<DesktopLocale>().data_grid;
        let texts_zh: Vec<String> = h_zh.runtime().elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts_zh.iter().any(|t| t == &zh_dl.empty_text), "missing zh empty text: {texts_zh:?}");

        let mut h_ovr = RuneTestHarness::with_config(
            (),
            |_, cx| {
                VirtualDataGrid::new("govr", make_cols(), GridRows::<Row>::from(Vec::new()), |r| r.id.clone())
                    .empty_text("Nothing here")
                    .build(cx)
            },
            (440.0, 280.0),
            ThemeConfig::default(),
            AntLocale::zh_cn(),
        );
        h_ovr.pump_frames(2, 0.016);
        assert!(h_ovr.runtime().elements().into_iter().filter_map(|e| e.text).any(|t| t == "Nothing here"));

        for (locale, expected_fn) in [
            (AntLocale::en_us(), AntLocale::en_us().ext::<DesktopLocale>().data_grid.format_selected_rows_count(3)),
            (AntLocale::zh_cn(), AntLocale::zh_cn().ext::<DesktopLocale>().data_grid.format_selected_rows_count(3)),
        ] {
            let mut hs = RuneTestHarness::with_config(
                (),
                |_, cx| {
                    VirtualDataGrid::new("gloc", make_cols(), make_rows(), |r| r.id.clone())
                        .selected_indices([0, 1, 2])
                        .build(cx)
                },
                (440.0, 300.0),
                ThemeConfig::default(),
                locale,
            );
            hs.pump_frames(2, 0.016);
            let sum = hs.runtime().elements().into_iter()
                .find(|e| e.key.as_deref() == Some("gloc-selection-summary"))
                .and_then(|e| e.text);
            assert_eq!(sum.as_deref(), Some(expected_fn.as_str()));
        }
    }
}
