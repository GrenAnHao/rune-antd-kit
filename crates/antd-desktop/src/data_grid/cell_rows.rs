//! Group header rows and master/detail panel rows extracted from `cell_render`.

use std::collections::HashMap;
use std::rc::Rc;

use rune::{Drag, DragHandler, El, Tx, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, RIGHT};
use antd_tokens::theme::AntTheme;

use super::state::RangeDragState;
use super::{GridPalette, GridShared, GridStoreState};

#[allow(clippy::too_many_arguments)]
pub(super) fn build_group_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    display_idx: usize,
    depth: u32,
    group_key: &str,
    group_label: &str,
    expanded: bool,
    child_count: usize,
    agg_values: &HashMap<String, String>,
    total_cols_w: f32,
) -> El {
    if shared.group_config.display_type == super::row_group_panel::GridGroupDisplayType::AlignedColumns {
        let count_suffix = locale_rc
            .ext::<crate::locale::DesktopLocale>()
            .data_grid
            .group_count_suffix
            .clone();
        return build_aligned_summary_row(
            cx,
            shared,
            palette,
            theme_rc,
            display_idx,
            format!("{group_key}"),
            Some((group_key.to_owned(), expanded)),
            depth,
            format!("{group_label} ({child_count} {count_suffix})"),
            agg_values,
            palette.row_selected_bg,
            total_cols_w,
            false,
        );
    }
    build_group_row_inner(
        cx, shared, palette, theme_rc, locale_rc, display_idx, depth, group_key, group_key,
        group_label, expanded, child_count, agg_values, None, total_cols_w,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_group_footer_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    display_idx: usize,
    depth: u32,
    group_key: &str,
    group_label: &str,
    agg_values: &HashMap<String, String>,
    total_cols_w: f32,
) -> El {
    let prefix = &locale_rc.ext::<crate::locale::DesktopLocale>().data_grid.group_total_prefix;
    build_aligned_summary_row(
        cx,
        shared,
        palette,
        theme_rc,
        display_idx,
        format!("grp-total-{group_key}"),
        None,
        depth,
        format!("{prefix} {group_label}"),
        agg_values,
        palette.footer_bg,
        total_cols_w,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_grand_total_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    display_idx: usize,
    agg_values: &HashMap<String, String>,
    total_cols_w: f32,
) -> El {
    let label = locale_rc
        .ext::<crate::locale::DesktopLocale>()
        .data_grid
        .grand_total_label
        .clone();
    build_aligned_summary_row(
        cx,
        shared,
        palette,
        theme_rc,
        display_idx,
        "grand-total".to_owned(),
        None,
        0,
        label,
        agg_values,
        palette.header_bg,
        total_cols_w,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_aligned_summary_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    display_idx: usize,
    row_key_id: String,
    toggle_group_key: Option<(String, bool)>,
    depth: u32,
    label_text: String,
    agg_values: &HashMap<String, String>,
    bg: rune::Color,
    total_cols_w: f32,
    is_total: bool,
) -> El {
    let row_h = if toggle_group_key.is_some() { shared.group_row_height } else { shared.row_height };
    let sys_w = super::header::system_col_width(
        shared.show_row_numbers,
        shared.show_checkbox_col,
        shared.draggable_rows,
    );
    let (active_cell, cell_ranges, range_drag) = shared
        .store
        .read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| {
            (st.active_cell, st.normalized_cell_ranges(), st.range_drag.clone())
        })
        .unwrap_or((None, Vec::new(), RangeDragState::default()));
    let is_multi_selection = shared.cell_selection
        && (cell_ranges.len() > 1
            || cell_ranges.iter().any(|&rect| !super::ranges::rect_is_single(rect)));
    let build_cells = |cols: &[super::ResolvedColumn<T>]| -> Vec<El> {
        cols.iter()
            .map(|col_res| {
                let visual_col = col_res.visual_col;
                let cell_key = format!("{}-{row_key_id}-{}", shared.key, col_res.def.id);
                let is_active = shared.cell_selection && active_cell == Some((display_idx, visual_col));
                let in_range = shared.cell_selection
                    && cell_ranges
                        .iter()
                        .any(|&rect| super::ranges::rect_contains(rect, display_idx, visual_col));
                let fill_preview = super::fill_series::is_in_fill_preview(&range_drag, display_idx, visual_col);
                let mut cell = row()
                    .key(cell_key.clone())
                    .w(col_res.width)
                    .h(row_h)
                    .shrink_by(0.0)
                    .px(shared.cell_pad_x)
                    .center_y()
                    .clip_x()
                    .role("gridcell")
                    .column_index(visual_col)
                    .a11y_selected(is_active || in_range);
                if shared.cell_borders {
                    cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
                }
                if fill_preview {
                    cell = cell.fill(theme_rc.primary.bg);
                } else if in_range && is_multi_selection {
                    cell = cell.fill(theme_rc.primary.base.alpha(0.2));
                }
                if is_active && !is_multi_selection {
                    cell = cell.border(1.0, palette.cell_active_border);
                }
                cell = if visual_col == 0 {
                    let indent = (depth as f32) * 14.0;
                    let mut inner = row()
                        .w_full()
                        .h_full()
                        .pl(indent)
                        .gap(4.0)
                        .center_y();
                    if let Some((ref gk, expanded)) = toggle_group_key {
                        let sh = Rc::clone(shared);
                        let gk_c = gk.clone();
                        inner = inner
                            .key(format!("{}-grp-lbl-{gk}", shared.key))
                            .cursor(rune::Cursor::Pointer)
                            .on_press(TxHandler::from_erased(move |_, _| {
                                sh.update(|st| {
                                    if !st.expanded_groups.remove(&gk_c) {
                                        st.expanded_groups.insert(gk_c.clone());
                                    }
                                    st.cached_projection = None;
                                });
                            }))
                            .child(
                                AntIcon::new(if expanded { &CARET_DOWN } else { &RIGHT })
                                    .size(10.0)
                                    .color(theme_rc.primary.base)
                                    .build(cx),
                            );
                    }
                    let mut font = theme_rc.font_strong();
                    font.size = shared.font_size_sm;
                    inner = inner.child(
                        text(label_text.clone())
                            .font(font)
                            .color(theme_rc.color_text)
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    );
                    cell.child(inner)
                } else {
                    let val = agg_values.get(&col_res.def.id).cloned().unwrap_or_default();
                    cell = match col_res.def.effective_align() {
                        super::GridAlign::Left => cell.justify_start(),
                        super::GridAlign::Center => cell.justify_center(),
                        super::GridAlign::Right => cell.justify_end(),
                    };
                    let mut font = theme_rc.font_tabular(shared.font_size_sm);
                    if is_total {
                        font.weight = 600.0;
                    }
                    cell.child(
                        text(val)
                            .font(font)
                            .color(theme_rc.color_text)
                            .truncate()
                            .min_w(0.0),
                    )
                };
                if is_multi_selection {
                    let mut slot = 0usize;
                    for &rect in &cell_ranges {
                        if !super::ranges::rect_contains(rect, display_idx, visual_col) {
                            continue;
                        }
                        let sides = shared.range_outline_sides(rect, display_idx, visual_col);
                        let outline_key = if slot == 0 {
                            format!("{cell_key}-range-outline")
                        } else {
                            format!("{cell_key}-range-outline-{slot}")
                        };
                        cell = cell.child(
                            el()
                                .key(outline_key)
                                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                                .border_sides(sides, theme_rc.primary.base)
                                .transition(rune::Transition::none())
                                .inert(),
                        );
                        slot += 1;
                    }
                }
                if shared.cell_selection && !(visual_col == 0 && toggle_group_key.is_some()) {
                    let sh = Rc::clone(shared);
                    let sh_drag = Rc::clone(shared);
                    cell = cell
                        .cursor(rune::Cursor::Pointer)
                        .on_press(TxHandler::from_erased(move |sa, tx| {
                            super::editing::handle_cell_click(
                                &sh, display_idx, visual_col, tx.mods(), sa, tx,
                            );
                        }))
                        .on_drag_handler(DragHandler::from_erased(
                            move |_sa, d: &mut Drag, tx: &mut Tx| {
                                super::editing::handle_cell_range_drag(
                                    &sh_drag, display_idx, visual_col, d, tx,
                                );
                            },
                        ));
                }
                cell
            })
            .collect()
    };

    let mut r = row()
        .key(format!("{}-row-{row_key_id}", shared.key))
        .min_w(total_cols_w)
        .w_full()
        .h(row_h)
        .shrink_by(0.0)
        .fill(bg)
        .transition(rune::Transition::none())
        .frame_motion(rune::Anim::INSTANT)
        .role("row")
        .row_index(display_idx)
        .border_sides(
            if is_total { [1.0, 0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0, 0.0] },
            palette.border_color,
        );
    let left_cols = shared.left_columns();
    if sys_w > 0.0 || !left_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-{row_key_id}-left", shared.key))
            .h(row_h)
            .shrink_by(0.0)
            .fill(bg)
            .transition(rune::Transition::none())
            .frame_motion(rune::Anim::INSTANT)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        if shared.allow_h {
            grp = grp.sticky_left(0.0);
        }
        if sys_w > 0.0 {
            grp = grp.child(el().w(sys_w).h(row_h).shrink_by(0.0));
        }
        for c in build_cells(left_cols) {
            grp = grp.child(c);
        }
        r = r.child(grp);
    }
    let center_cols = shared.visible_center_columns();
    if !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty()) {
        let mut grp = row().key(format!("{}-{row_key_id}-center", shared.key)).h(row_h).shrink_by(0.0);
        if shared.virtual_columns && shared.center_lead_w > 0.0 {
            grp = grp.child(el().w(shared.center_lead_w).h(row_h).shrink_by(0.0));
        }
        for c in build_cells(center_cols) {
            grp = grp.child(c);
        }
        if shared.virtual_columns && shared.center_trail_w > 0.0 {
            grp = grp.child(el().w(shared.center_trail_w).h(row_h).shrink_by(0.0));
        }
        r = r.child(grp);
    }
    r = r.child(el().grow(1.0).min_w(0.0).h(row_h));
    let right_cols = shared.right_columns();
    if !right_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-{row_key_id}-right", shared.key))
            .h(row_h)
            .shrink_by(0.0)
            .fill(bg)
            .transition(rune::Transition::none())
            .frame_motion(rune::Anim::INSTANT)
            .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
        if shared.allow_h {
            grp = grp.sticky_right(0.0);
        }
        for c in build_cells(right_cols) {
            grp = grp.child(c);
        }
        r = r.child(grp);
    }
    r
}

/// Renders a lazily fetched server-side group row (`GridInfiniteEntry::Group`).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_server_group_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    display_idx: usize,
    row_key_id: &str,
    group: &super::GridInfiniteGroup,
    expanded: bool,
    total_cols_w: f32,
) -> El {
    let depth = group.path.len().saturating_sub(1) as u32;
    build_group_row_inner(
        cx, shared, palette, theme_rc, locale_rc, display_idx, depth, &group.key, row_key_id,
        &group.label, expanded, group.child_count, &group.agg_values, Some(&group.path),
        total_cols_w,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_group_row_inner<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<antd_tokens::locale::AntLocale>,
    display_idx: usize,
    depth: u32,
    group_key: &str,
    row_key_id: &str,
    group_label: &str,
    expanded: bool,
    child_count: usize,
    agg_values: &HashMap<String, String>,
    server_path: Option<&[String]>,
    total_cols_w: f32,
) -> El {
    let theme = theme_rc;
    let row_h = shared.group_row_height;
    let toggle_group = {
        let sh_click = Rc::clone(shared);
        let gk = group_key.to_owned();
        let server_path_owned = server_path.map(|p| p.to_vec());
        let is_server = server_path_owned.is_some();
        TxHandler::from_erased(move |_, tx| {
            sh_click.update(|st| {
            if let Some(path) = &server_path_owned {
                let open = st.server_group_keys.len() >= path.len()
                    && st.server_group_keys[..path.len()] == path[..];
                if open {
                    st.server_group_keys.truncate(path.len().saturating_sub(1));
                } else {
                    st.server_group_keys = path.clone();
                }
            } else if !st.expanded_groups.remove(&gk) {
                st.expanded_groups.insert(gk.clone());
            }
            st.cached_projection = None;
        });
            if is_server {
                tx.instant();
            }
        })
    };
    let mut r = row()
        .key(format!("{}-row-{row_key_id}", shared.key))
        .min_w(total_cols_w)
        .w_full()
        .h(row_h)
        .shrink_by(0.0)
        .fill(palette.row_selected_bg)
        .hover_fill(palette.row_selected_hover_bg)
        .hover_group_pointer()
        .transition(rune::Transition::none())
        .frame_motion(rune::Anim::INSTANT)
        .role("row")
        .row_index(display_idx)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color)
        .on_press(toggle_group.clone());

    let count_suffix = locale_rc
        .ext::<crate::locale::DesktopLocale>()
        .data_grid
        .group_count_suffix
        .clone();
    let indent = 10.0 + (depth as f32) * 14.0;
    let mut label_cell = row()
        .key(format!("{}-grp-lbl-{group_key}", shared.key))
        .h(row_h)
        .px(indent)
        .gap(6.0)
        .center_y()
        .fill(palette.row_selected_bg)
        .on_press(toggle_group);
    if shared.allow_h {
        label_cell = label_cell.sticky_left(0.0);
    }
    label_cell = label_cell
        .child(
            AntIcon::new(if expanded { &CARET_DOWN } else { &RIGHT })
                .size(11.0)
                .color(theme.primary.base)
                .build(cx),
        )
        .child(
            text(format!("{group_label} ({child_count} {count_suffix})"))
                .font(theme.font_strong())
                .color(theme.color_text),
        );
    for agg in &shared.group_config.aggregations {
        if let Some(val) = agg_values.get(&agg.column_id) {
            let label = shared
                .columns
                .iter()
                .find(|c| c.def.id == agg.column_id)
                .and_then(|c| c.def.title.search_text())
                .unwrap_or(agg.column_id.as_str());
            label_cell = label_cell.child(
                text(format!("{label}: {val}"))
                    .font(theme.font_tabular(shared.font_size_sm))
                    .color(theme.color_text_secondary),
            );
        }
    }
    r = r.child(label_cell);
    r
}

pub(super) fn build_detail_row<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    orig_idx: usize,
    display_idx: usize,
    height: f32,
    total_cols_w: f32,
) -> El {
    let Some(render) = &shared.detail_render else {
        return el().h(height).min_w(total_cols_w).w_full();
    };
    let content = shared
        .rows
        .with_row(orig_idx, |item| render(item, orig_idx, cx))
        .unwrap_or_else(el);
    let mut out = row()
        .key(format!("{}-row-detail-{display_idx}", shared.key))
        .min_w(total_cols_w)
        .w_full()
        .h(height)
        .shrink_by(0.0)
        .fill(palette.row_striped_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], palette.border_color)
        .child(content);
    for ov in cx.drain_overlay_elements() {
        out = out.portal(shared.overlay_target.clone(), ov);
    }
    out
}

