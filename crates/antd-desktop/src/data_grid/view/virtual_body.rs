//! Virtualized grid body: 3-pane Zero-Sticky body (`Left | Center(.scroll_x()) | Right`),
//! variable row heights, pinned top/bottom data & summary rows via `build_row_bands`,
//! horizontal column virtualization with hysteresis, dual-axis `OverlayScrollBar`, edge shadows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::f32::consts::{FRAC_PI_2, PI};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use rune::{Align, Color, Cursor, El, GrowthSpec, Live, ScrollPos, ScrollSpec, Spring, StateRef, TextStyle, Tx, TxHandler, VirtualFill, col, el, row, text};
use antd_primitives::context::UiCtx;
use antd_primitives::overlay::OverlayCollector;
use antd_primitives::primitives::overlay_scrollbar::{BAR_SIZE, OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarConfig, ScrollBarVisibility, build_scrollbar_track, get_or_init_handles};
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::ValidateStatus;
use crate::data_grid::interact::editing::{edit_input_key, edit_key_handler, start_edit_pinned_cell};
use crate::data_grid::model::column::ColumnWindow;
use crate::data_grid::model::row_heights::{RowHeightLayout, sticky_group_rows_at};
use crate::data_grid::model::row_model::DisplayRowRef;
use crate::data_grid::types::{RowBandMode, grid_h_viewport_key};
use crate::data_grid::view::cell_render::{BandLayout, band_key_suffix, build_row_bands, build_virtual_row, effective_cell_text};
use crate::data_grid::view::cell_rows::build_group_row;
use crate::data_grid::view::empty_view::build_empty_view;
use crate::data_grid::view::row_group_panel::GridGroupDisplayType;
use crate::data_grid::{DataGridPart, GridAlign, GridPalette, GridPinnedRow, GridShared, GridStoreState, ResolvedColumn, grid_row_key_prefix, grid_viewport_key};
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::DataGridLocale;

pub(in crate::data_grid) struct RowFonts { pub base: TextStyle, pub base_bold: TextStyle, pub tabular: TextStyle, pub tabular_bold: TextStyle, pub tabular_sm: TextStyle }
impl RowFonts {
    fn from_theme(theme: &AntTheme, font_size: f32, font_size_sm: f32) -> Self {
        let (base, mut base_bold) = (theme.font_base(), theme.font_base()); base_bold.weight = 600.0;
        let (tabular, mut tabular_bold) = (theme.font_tabular(font_size), theme.font_tabular(font_size)); tabular_bold.weight = 600.0;
        Self { base, base_bold, tabular, tabular_bold, tabular_sm: theme.font_tabular(font_size_sm) }
    }
}

struct GroupLabelTrack { live: Live<[f32; 2]>, last: Cell<[f32; 2]>, cell_x0: Cell<f32>, cell_w: Cell<f32>, label_w: Rc<Cell<f32>>, align: Cell<GridAlign> }

fn compute_group_label_offset(scroll_x: f32, cell_x0: f32, cell_w: f32, label_w: f32, align: GridAlign) -> [f32; 2] {
    const PAD: f32 = 8.0;
    if label_w <= 0.0 || cell_w - 2.0 * PAD <= label_w { return [0.0, 0.0]; }
    let nat_x = match align { GridAlign::Left => PAD, GridAlign::Center => ((cell_w - label_w) * 0.5).max(PAD), GridAlign::Right => (cell_w - PAD - label_w).max(PAD) };
    let dx = nat_x.max((scroll_x - cell_x0 + PAD).max(PAD)).min((cell_w - PAD - label_w).max(PAD)) - nat_x;
    if dx.abs() < 0.01 { [0.0, 0.0] } else { [dx, 0.0] }
}

type StripTrack = (Live<[f32; 4]>, Cell<[f32; 4]>, f32);

pub(crate) struct GridScrollSyncHandles {
    pub top_shadow: Live<f32>, last_top_shadow: Cell<f32>,
    pub left_shadow: Live<f32>, last_left_shadow: Cell<f32>,
    pub right_shadow: Live<f32>, last_right_shadow: Cell<f32>,
    pub pinned_left_x: Live<[f32; 2]>, last_pinned_left_x: Cell<[f32; 2]>,
    pub pinned_right_x: Live<[f32; 2]>, last_pinned_right_x: Cell<[f32; 2]>,
    scroll_x: Cell<f32>, max_x: Cell<f32>, center_w: Cell<f32>, active_strips: Cell<usize>,
    last_scroll_y: Cell<f32>, last_viewport_h: Cell<f32>, last_rendered_range: Cell<(usize, usize)>,
    strips: RefCell<Vec<StripTrack>>,
    active_group_labels: Cell<usize>, group_labels: RefCell<Vec<GroupLabelTrack>>,
}

#[derive(Clone)] struct GridScrollSyncStore(Rc<GridScrollSyncHandles>);
impl Default for GridScrollSyncStore {
    fn default() -> Self {
        Self(Rc::new(GridScrollSyncHandles {
            top_shadow: Live::new(0.0), last_top_shadow: Cell::new(0.0),
            left_shadow: Live::new(0.0), last_left_shadow: Cell::new(0.0),
            right_shadow: Live::new(1.0), last_right_shadow: Cell::new(1.0),
            pinned_left_x: Live::new([0.0, 0.0]), last_pinned_left_x: Cell::new([0.0, 0.0]),
            pinned_right_x: Live::new([0.0, 0.0]), last_pinned_right_x: Cell::new([0.0, 0.0]),
            scroll_x: Cell::new(0.0), max_x: Cell::new(0.0), center_w: Cell::new(0.0), active_strips: Cell::new(0),
            last_scroll_y: Cell::new(0.0), last_viewport_h: Cell::new(0.0), last_rendered_range: Cell::new((0, 0)),
            strips: RefCell::new(Vec::new()), active_group_labels: Cell::new(0), group_labels: RefCell::new(Vec::new()),
        }))
    }
}

pub(crate) fn get_or_init_sync(store: &WidgetStore, scope: &str, sync_key: &str) -> Rc<GridScrollSyncHandles> {
    store.get_or_insert_with::<GridScrollSyncStore>(scope, sync_key, GridScrollSyncStore::default).0
}

fn snap_if_changed<T: Copy + PartialEq + rune::live::LiveValue>(live: &Live<T>, last: &Cell<T>, want: T) {
    if last.get() != want { last.set(want); live.snap(want); }
}

impl GridScrollSyncHandles {
    pub(crate) fn begin_frame(&self, center_w: f32) { self.center_w.set(center_w); self.active_strips.set(0); self.active_group_labels.set(0); }

    pub(crate) fn next_group_label(&self, cell_x0: f32, cell_w: f32, align: GridAlign) -> (Live<[f32; 2]>, Rc<Cell<f32>>) {
        let slot = self.active_group_labels.get(); self.active_group_labels.set(slot + 1);
        let mut labels = self.group_labels.borrow_mut();
        if slot >= labels.len() {
            let (label_w, live) = (Rc::new(Cell::new(0.0)), Live::new([0.0, 0.0]));
            labels.push(GroupLabelTrack { live: live.clone(), last: Cell::new([0.0, 0.0]), cell_x0: Cell::new(cell_x0), cell_w: Cell::new(cell_w), label_w: Rc::clone(&label_w), align: Cell::new(align) });
            return (live, label_w);
        }
        let t = &labels[slot];
        t.cell_x0.set(cell_x0); t.cell_w.set(cell_w); t.align.set(align);
        snap_if_changed(&t.live, &t.last, compute_group_label_offset(self.scroll_x.get(), cell_x0, cell_w, t.label_w.get(), align));
        (t.live.clone(), Rc::clone(&t.label_w))
    }

    pub(crate) fn next_strip(&self, center_w: f32, row_h: f32) -> Live<[f32; 4]> {
        let slot = self.active_strips.get(); self.active_strips.set(slot + 1);
        let (want, mut strips) = ([-self.scroll_x.get(), 0.0, center_w, row_h], self.strips.borrow_mut());
        if slot >= strips.len() { strips.push((Live::new(want), Cell::new(want), row_h)); return strips[slot].0.clone(); }
        let (live, last, h_slot) = &mut strips[slot]; *h_slot = row_h;
        snap_if_changed(live, last, want);
        live.clone()
    }

    fn sync_initial_max_x(&self, max_x: f32) {
        let mx = max_x.max(0.0);
        self.max_x.set(mx);
        snap_if_changed(&self.pinned_right_x, &self.last_pinned_right_x, [self.scroll_x.get() - mx, 0.0]);
    }

    pub(crate) fn vertical_pixel_range(&self) -> (f32, f32) {
        let top = self.last_scroll_y.get().max(0.0);
        (top, top + self.last_viewport_h.get().max(0.0))
    }

    pub(crate) fn rendered_range(&self) -> (usize, usize) {
        self.last_rendered_range.get()
    }

    pub(crate) fn note_viewport_metrics(&self, scroll_y: f32, viewport_h: f32, row_h: f32, total: usize) {
        let sy = scroll_y.max(0.0);
        let vh = viewport_h.max(0.0);
        self.last_scroll_y.set(sy);
        if vh > 0.0 { self.last_viewport_h.set(vh); }
        let rh = row_h.max(1.0);
        if total == 0 {
            self.last_rendered_range.set((0, 0));
        } else {
            let first = (sy / rh).floor().max(0.0) as usize;
            let last_excl = (((sy + vh.max(rh)) / rh).ceil() as usize).min(total);
            self.last_rendered_range.set((first.min(last_excl), last_excl));
        }
    }

    fn sync_v(&self, pos: ScrollPos) {
        let sy = pos.offset[1].max(0.0);
        self.last_scroll_y.set(sy);
        if pos.viewport[1] > 0.0 { self.last_viewport_h.set(pos.viewport[1]); }
        snap_if_changed(&self.top_shadow, &self.last_top_shadow, if sy > 0.5 { 1.0 } else { 0.0 });
    }

    fn sync_x(&self, pos: ScrollPos, has_left: bool, has_right: bool) {
        if has_left { snap_if_changed(&self.left_shadow, &self.last_left_shadow, if pos.offset[0] > 0.5 { 1.0 } else { 0.0 }); }
        if has_right { snap_if_changed(&self.right_shadow, &self.last_right_shadow, if pos.max[0] > 0.5 && pos.offset[0] < pos.max[0] - 0.5 { 1.0 } else { 0.0 }); }
        let (sx, mx) = (pos.offset[0].max(0.0), pos.max[0].max(0.0));
        self.max_x.set(mx);
        snap_if_changed(&self.pinned_left_x, &self.last_pinned_left_x, [sx, 0.0]);
        snap_if_changed(&self.pinned_right_x, &self.last_pinned_right_x, [sx - mx, 0.0]);
        if (sx - self.scroll_x.get()).abs() > 0.01 {
            self.scroll_x.set(sx);
            let cw = self.center_w.get();
            for (live, last, row_h) in self.strips.borrow().iter().take(self.active_strips.get()) { snap_if_changed(live, last, [-sx, 0.0, cw, *row_h]); }
            for t in self.group_labels.borrow().iter().take(self.active_group_labels.get()) {
                snap_if_changed(&t.live, &t.last, compute_group_label_offset(sx, t.cell_x0.get(), t.cell_w.get(), t.label_w.get(), t.align.get()));
            }
        }
    }
}

pub(crate) fn wrap_center_strip(allow_h: bool, sync: &GridScrollSyncHandles, center_w: f32, row_h: f32, center_group: El, clip_key: String) -> El {
    let inner = if allow_h { center_group.w(center_w).absolute(0.0, 0.0).live_rect(sync.next_strip(center_w, row_h).smooth(Spring::NONE)) } else { center_group };
    el().key(clip_key).grow(1.0).min_w(0.0).h(row_h).clip_x().child(inner)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_virtual_body<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, state: &GridStoreState, palette: &GridPalette,
    header_stack: El, sync: &Rc<GridScrollSyncHandles>, dl: &DataGridLocale,
) -> El {
    let (theme, vp_key, h_vp_key, sb_vis, allow_h) = (cx.theme(), grid_viewport_key(&shared.key), grid_h_viewport_key(&shared.key), shared.scroll_bar_visibility, shared.allow_h);
    let total_cols_w = shared.resolved_total_width.max(state.col_window.viewport_w).max(120.0);
    let center_w = (shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0);
    let has_active_filters = !state.filters.values().all(Vec::is_empty) || !state.floating_filters.values().all(|v| v.trim().is_empty())
        || state.multi_filters.values().any(|g| !g.conditions.is_empty()) || !state.advanced_filter.trim().is_empty() || !state.quick_filter.trim().is_empty();
    let style = OverlayScrollBarStyle::desktop_grid(theme);
    let (has_left_pane, has_right_pane) = (shared.sys_w > 0.0 || !shared.left_columns().is_empty(), !shared.right_columns().is_empty());
    let has_spanning_rows = shared.is_full_width_row.is_some() || shared.detail_render.is_some()
        || (!shared.effective_group_columns.is_empty() && shared.group_config.display_type == GridGroupDisplayType::FullWidth)
        || (shared.is_infinite && shared.infinite_group_lookup.is_some());
    let use_3pane = allow_h && (has_left_pane || has_right_pane) && !has_spanning_rows && !shared.draggable_rows;
    let (has_left_shadow, has_right_shadow) = (allow_h && shared.left_pinned_width > 0.0, allow_h && shared.right_pinned_width > 0.0);
    let gutter_h = allow_h && state.col_window.viewport_w > 1.0 && sb_vis == ScrollBarVisibility::Always;
    let handles = (sb_vis != ScrollBarVisibility::Never).then(|| {
        let h = get_or_init_handles(&shared.store, &shared.scope, &format!("{}/sb", shared.key));
        h.configure(ScrollBarConfig {
            visibility: sb_vis, allow_v: true, allow_h, split_axes: false, gutter_h,
            insets: OverlayScrollBarInsets { top: 0.0, bottom: 0.0, left: shared.left_pinned_width, right: shared.right_pinned_width }, style,
        });
        h
    });

    let col_window = Rc::new(RefCell::new(ColumnWindow {
        anchor_x: shared.col_window_anchor_x, live_x: Rc::clone(&state.col_window.live_x),
        viewport_w: state.col_window.viewport_w.max(1.0), pinned_col: shared.pinned_active_column.clone(),
    }));
    let mut viewport = col().key(vp_key.clone()).grow(1.0).min_w(0.0).min_h(0.0).w_full().scroll(ScrollSpec { stick_bottom: false });
    viewport = if allow_h && !use_3pane { viewport.scroll_xy() } else { viewport.clip_x() };

    let (sb_sync, cw_scroll, sync_cb, live_scroll_y, metrics_v) = (handles.clone(), Rc::clone(&col_window), Rc::clone(sync), Rc::clone(&state.live_scroll_y), Rc::clone(&state.scroll_metrics));
    let (vp_feed, vp_row_h, vp_total) = (shared.rows.viewport_handle().cloned(), shared.row_height.max(16.0), shared.display.len());
    viewport = viewport.chain_scroll_offset(move |pos| {
        if let Some(ref sb) = sb_sync { if use_3pane { sb.sync_v(pos); } else { sb.sync(pos); } }
        if !use_3pane { cw_scroll.borrow().set_live_x(pos.offset[0]); }
        let sy = pos.offset[1].max(0.0); live_scroll_y.set(sy);
        let mut m = metrics_v.get();
        if pos.viewport[0] > 0.0 { m.viewport_w = pos.viewport[0]; }
        if pos.viewport[1] > 0.0 { m.viewport_h = pos.viewport[1]; }
        m.max_y = pos.max[1].max(0.0);
        m.measured_v = true;
        if !use_3pane {
            if pos.viewport[0] > 0.0 { m.h_viewport_w = pos.viewport[0]; }
            m.max_x = pos.max[0].max(0.0);
            m.measured_h = true;
        }
        metrics_v.set(m);
        sync_cb.note_viewport_metrics(sy, pos.viewport[1], vp_row_h, vp_total);
        if let Some(ref feed) = vp_feed && vp_total > 0 {
            let first = (sy / vp_row_h).floor().max(0.0) as usize;
            let last = (((sy + pos.viewport[1].max(vp_row_h)) / vp_row_h).ceil() as usize).min(vp_total - 1);
            feed.notify_viewport(first.min(last), last);
        }
        sync_cb.sync_v(pos);
        if !use_3pane { sync_cb.sync_x(pos, has_left_shadow, has_right_shadow); }
    });

    let (vp_w_cell, vp_h_cell, has_flex) = (Rc::new(Cell::new(state.col_window.viewport_w)), Rc::new(Cell::new(state.viewport_h)), shared.columns.iter().any(|c| c.def.flex.is_some()));
    sync.note_viewport_metrics(state.live_scroll_y.get(), state.viewport_h.max(300.0), shared.row_height, shared.display.len());
    if !use_3pane { sync.sync_initial_max_x((total_cols_w - state.col_window.viewport_w.max(1.0)).max(0.0)); }
    let row_layout_rc = sync_layout_and_bounds(shared, state, use_3pane);
    let need_col_win_watch = shared.virtual_columns && allow_h && shared.visible_center_columns().len() < shared.center_columns().len();
    let need_sticky_watch = shared.group_row_sticky && !shared.effective_group_columns.is_empty();
    let sticky_group_indices = if need_sticky_watch { sticky_group_rows_at(shared, row_layout_rc.as_deref(), state.live_scroll_y.get()) } else { Vec::new() };
    let (vp_w_l, vp_h_l, sh_lay, sync_lay) = (Rc::clone(&vp_w_cell), Rc::clone(&vp_h_cell), Rc::clone(shared), Rc::clone(sync));
    let (lay_watch, prev_sticky, col_watch_on_vp) = (row_layout_rc.clone(), sticky_group_indices.clone(), !use_3pane && need_col_win_watch);
    viewport = viewport.on_scroll_offset_handler(move |sa, pos, tx| {
        let vw = if pos.drawn[0] > 1.0 { pos.drawn[0] } else { pos.viewport[0] };
        let vh = if pos.drawn[1] > 1.0 { pos.drawn[1] } else { pos.viewport[1] };
        let prev_unmeasured = vp_w_l.get() <= 1.0;
        let (w_chg, h_chg) = (vw > 1.0 && (vw - vp_w_l.get()).abs() > 0.5, vh > 1.0 && (vh - vp_h_l.get()).abs() > 0.5);
        if w_chg { vp_w_l.set(vw); }
        if h_chg { vp_h_l.set(vh); }
        sync_lay.note_viewport_metrics(pos.offset[1], vh, sh_lay.row_height, sh_lay.display.len());
        if vw > 1.0 { sync_lay.sync_initial_max_x((sh_lay.resolved_total_width - vw).max(0.0)); }
        let allow_h_changed = sh_lay.allow_h != (sh_lay.resolved_total_width > vw + 1.0);
        let gutter_h_needed = prev_unmeasured && sh_lay.resolved_total_width > vw + 1.0;
        let mut rebuild = w_chg && (has_flex || sh_lay.virtual_columns || allow_h_changed || gutter_h_needed);
        let (mut new_anchor, mut new_sticky) = (None, None);
        if col_watch_on_vp {
            let (sx, cw_vw) = (pos.offset[0].max(0.0), if vw > 1.0 { vw } else { 640.0 });
            let band = (cw_vw * 0.35).max(160.0);
            if sx < (sh_lay.col_window_anchor_x - band).max(0.0) || sx + cw_vw > sh_lay.col_window_anchor_x + cw_vw + band { new_anchor = Some(sx); }
        }
        if need_sticky_watch {
            let next = sticky_group_rows_at(&sh_lay, lay_watch.as_deref(), pos.offset[1].max(0.0));
            if next != prev_sticky { new_sticky = Some(next); }
        }
        rebuild |= new_anchor.is_some() || new_sticky.is_some();
        if w_chg || h_chg || new_anchor.is_some() || new_sticky.is_some() {
            let apply = |st: &mut GridStoreState| {
                if w_chg { st.col_window.viewport_w = vw; }
                if h_chg { st.viewport_h = vh; }
                if let Some(ax) = new_anchor { st.col_window.anchor_x = ax; }
                if let Some(sg) = new_sticky { st.sticky_group_rows = sg; }
            };
            if rebuild { sh_lay.update(apply); } else { sh_lay.update_silent(apply); }
        }
        if let Some(cb) = &sh_lay.callbacks.on_body_scroll {
            cb(sa, sync_lay.scroll_x.get(), pos.offset[1].max(0.0), tx);
        }
        if rebuild { tx.instant(); } else { tx.live_only(); }
    });

    if shared.display.is_empty() {
        viewport = viewport.child(build_empty_view(cx, shared, palette, total_cols_w, has_active_filters).min_w(total_cols_w).w_full());
    } else if use_3pane {
        let center_total_w = center_w.max((state.col_window.viewport_w - shared.left_pinned_width - shared.right_pinned_width).max(0.0));
        let mut panes = row().key(format!("{}-panes", shared.key)).w_full().min_w(0.0);
        if has_left_pane { panes = panes.child(build_virtual_rows_list(cx, shared, palette, shared.left_pinned_width, state.viewport_h, state.row_heights_rev, row_layout_rc.clone(), RowBandMode::Left, sync).w(shared.left_pinned_width).shrink_by(0.0)); }
        let (sb_h_sync, cw_h_scroll, sync_h_cb, metrics_h) = (handles.clone(), Rc::clone(&col_window), Rc::clone(sync), Rc::clone(&state.scroll_metrics));
        let mut center_h_vp = col().key(h_vp_key.clone()).grow(1.0).min_w(0.0).scroll_x()
            .chain_scroll_offset(move |pos| {
                if let Some(ref sb) = sb_h_sync { sb.sync_h(pos); }
                cw_h_scroll.borrow().set_live_x(pos.offset[0]);
                let mut m = metrics_h.get();
                if pos.viewport[0] > 0.0 { m.h_viewport_w = pos.viewport[0]; }
                m.max_x = pos.max[0].max(0.0);
                m.measured_h = true;
                metrics_h.set(m);
                sync_h_cb.sync_x(pos, has_left_shadow, has_right_shadow);
            })
            .child(build_virtual_rows_list(cx, shared, palette, center_total_w, state.viewport_h, state.row_heights_rev, row_layout_rc.clone(), RowBandMode::Center, sync).min_w(center_total_w).w_full());
        if need_col_win_watch { center_h_vp = attach_scroll_watch(center_h_vp, shared, &vp_w_cell); }
        panes = panes.child(center_h_vp);
        if has_right_pane { panes = panes.child(build_virtual_rows_list(cx, shared, palette, shared.right_pinned_width, state.viewport_h, state.row_heights_rev, row_layout_rc.clone(), RowBandMode::Right, sync).w(shared.right_pinned_width).shrink_by(0.0)); }
        viewport = viewport.child(panes);
    } else {
        viewport = viewport.child(build_virtual_rows_list(cx, shared, palette, total_cols_w, state.viewport_h, state.row_heights_rev, row_layout_rc.clone(), RowBandMode::Full, sync).min_w(total_cols_w).w_full());
    }

    let mut body_area = col().key(format!("{}-body-area", shared.key)).grow(1.0).min_w(0.0).min_h(0.0).w_full().child(viewport);
    if !sticky_group_indices.is_empty() {
        let mut overlay = col().key(format!("{}-sticky-group-overlay", shared.key)).pin(Some(0.0), Some(0.0), Some(0.0), None).w_full().fill(palette.surface_bg);
        let (theme_rc, locale_rc) = (Rc::clone(cx.theme_rc()), Rc::clone(cx.locale_rc()));
        for &gidx in &sticky_group_indices {
            if let Some(DisplayRowRef::Group(g)) = shared.display.node_at(gidx) {
                overlay = overlay.child(build_group_row(cx, shared, palette, &theme_rc, &locale_rc, gidx, g.depth, &format!("sticky-{}", g.group_key), &g.group_label, g.expanded, g.child_count, &g.agg_values, total_cols_w, RowBandMode::Full, None));
            }
        }
        body_area = body_area.child(overlay);
    }
    body_area = body_area.child(el().key(format!("{}-pin-shadow-top", shared.key)).pin(Some(0.0), Some(0.0), Some(0.0), None).h(6.0)
        .linear_gradient(PI, [(0.0, palette.pin_shadow_color), (1.0, Color::TRANSPARENT)]).live_opacity(&sync.top_shadow).inert());
    if has_left_shadow {
        body_area = body_area.child(el().key(format!("{}-pin-shadow-left", shared.key)).pin(Some(shared.left_pinned_width), Some(0.0), None, Some(0.0)).w(8.0)
            .linear_gradient(FRAC_PI_2, [(0.0, palette.pin_shadow_color), (1.0, Color::TRANSPARENT)]).live_opacity(&sync.left_shadow).inert());
    }
    if has_right_shadow {
        body_area = body_area.child(el().key(format!("{}-pin-shadow-right", shared.key)).pin(None, Some(0.0), Some(shared.right_pinned_width), Some(0.0)).w(8.0)
            .linear_gradient(FRAC_PI_2, [(0.0, Color::TRANSPARENT), (1.0, palette.pin_shadow_color)]).live_opacity(&sync.right_shadow).inert());
    }
    if shared.loading {
        body_area = body_area.child(col().key(format!("{}-loading-overlay", shared.key)).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .center().justify_center().fill(palette.surface_bg.alpha(0.65)).inert()
            .child(row().px(12.0).py(6.0).radius(theme.border_radius_sm).fill(theme.color_bg_elevated)
                .border(1.0, theme.color_border_secondary).center_y().gap(6.0)
                .child(text(dl.loading_text.clone()).font(theme.font_sm()).color(theme.color_text_secondary))));
    }
    let handles_hov = handles.clone();
    let h_track_opt = handles.as_ref().filter(|_| allow_h && state.col_window.viewport_w > 1.0).map(|sb| {
        build_scrollbar_track(Rc::clone(sb), 0, &shared.key, if use_3pane { h_vp_key } else { vp_key.clone() }, sb_vis, style)
    });
    if let Some(sb) = handles
        && !shared.display.is_empty()
    {
        body_area = body_area.child(build_scrollbar_track(sb, 1, &shared.key, vp_key, sb_vis, style));
    }
    let h_gutter_track = if gutter_h {
        h_track_opt
    } else {
        if let Some(h_track) = h_track_opt {
            body_area = body_area.child(h_track);
        }
        None
    };
    let mut area = col().key(format!("{}-scroll-area", shared.key)).grow(1.0).min_w(0.0).min_h(0.0).w_full()
        .on_hover_change_any(move |hov: bool, tx: &mut Tx| { tx.live_only(); if let Some(ref sb) = handles_hov { sb.set_area_hovered(hov); } })
        .child(header_stack);
    if !shared.pinned_top_rows.is_empty() { area = area.child(build_pinned_summary_rows(cx, shared, palette, true, sync, center_w)); }
    if !shared.pinned_top_data_orig.is_empty() { area = area.child(build_pinned_data_rows(cx, shared, palette, true, sync, center_w)); }
    area = area.child(body_area);
    if !shared.pinned_bottom_data_orig.is_empty() { area = area.child(build_pinned_data_rows(cx, shared, palette, false, sync, center_w)); }
    if !shared.pinned_bottom_rows.is_empty() { area = area.child(build_pinned_summary_rows(cx, shared, palette, false, sync, center_w)); }
    if shared.is_infinite
        && let Some(totals) = shared.infinite_cache.as_ref().and_then(|c| c.borrow().pinned_bottom_totals().cloned())
        && !totals.is_empty()
    {
        let prow = GridPinnedRow { cells: totals };
        let row_el = build_summary_row_el(cx, shared, palette, &prow, false, shared.pinned_bottom_rows.len(), shared.row_height, sync, center_w);
        area = area.child(shared.parts.apply_part(DataGridPart::PinnedSummary, row_el, cx.theme()));
    }
    if let Some(h_track) = h_gutter_track {
        area = area.child(
            col()
                .key(format!("{}-h-gutter", shared.key))
                .w_full()
                .h(BAR_SIZE + 4.0)
                .shrink_by(0.0)
                .fill(palette.surface_bg)
                .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color)
                .child(el().w_full().h(BAR_SIZE).mt(2.0).child(h_track)),
        );
    }
    area
}

fn sync_layout_and_bounds<T: 'static>(shared: &GridShared<T>, state: &GridStoreState, use_3pane: bool) -> Option<Rc<RowHeightLayout>> {
    let mut h = DefaultHasher::new();
    shared.projection_hash.hash(&mut h); shared.row_height.to_bits().hash(&mut h);
    shared.group_row_height.to_bits().hash(&mut h); shared.detail_height.to_bits().hash(&mut h);
    if shared.has_auto_height_cols {
        for c in &shared.columns { if c.def.auto_height { c.def.id.hash(&mut h); c.width.to_bits().hash(&mut h); } }
    }
    let key = h.finish();
    let row_layout_rc = if let Some((k, cached)) = &state.row_height_cache && *k == key { Some(Rc::clone(cached)) } else {
        let computed = RowHeightLayout::compute(shared).map(Rc::new);
        if let Some(ref rc) = computed { let save = Rc::clone(rc); shared.update_silent(|st| st.row_height_cache = Some((key, save))); }
        else if state.row_height_cache.is_some() { shared.update_silent(|st| st.row_height_cache = None); }
        computed
    };
    let mut x = 0.0_f32;
    let changed = state.h_scroll_split != use_3pane
        || state.last_center_col_bounds.len() != shared.center_columns().len()
        || shared.center_columns().iter().any(|c| { let diff = state.last_center_col_bounds.get(&c.def.id).copied() != Some((x, c.width)); x += c.width; diff });
    if changed {
        let (mut bounds, mut cx) = (HashMap::with_capacity(shared.center_columns().len()), 0.0_f32);
        for c in shared.center_columns() { bounds.insert(c.def.id.clone(), (cx, c.width)); cx += c.width; }
        let cb_rc = Rc::new(bounds);
        shared.update_silent(|st| { st.h_scroll_split = use_3pane; st.last_center_col_bounds = cb_rc; });
    }
    row_layout_rc
}

fn attach_scroll_watch<T: 'static>(el: El, shared: &Rc<GridShared<T>>, vp_w_cell: &Rc<Cell<f32>>) -> El {
    let (sh, vp_w_h) = (Rc::clone(shared), Rc::clone(vp_w_cell));
    el.on_scroll_offset_handler(move |_sa, pos, tx| {
        let sx = pos.offset[0].max(0.0);
        let vw = if pos.viewport[0] > 1.0 { pos.viewport[0] } else if vp_w_h.get() > 1.0 { vp_w_h.get() } else { 640.0 };
        let band = (vw * 0.35).max(160.0);
        if sx < (sh.col_window_anchor_x - band).max(0.0) || sx + vw > sh.col_window_anchor_x + vw + band {
            sh.update(|st| st.col_window.anchor_x = sx);
            tx.instant();
        } else { tx.live_only(); }
    })
}

fn build_pinned_data_rows<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, is_top: bool, sync: &GridScrollSyncHandles, center_w: f32) -> El {
    let (orig_list, tag, row_h, border_sides) = if is_top {
        (&shared.pinned_top_data_orig, "top", shared.row_height, [0.0, 0.0, 1.0, 0.0])
    } else {
        (&shared.pinned_bottom_data_orig, "bottom", shared.row_height, [1.0, 0.0, 0.0, 0.0])
    };
    let batch_non_empty = !shared.batch_edits.borrow().is_empty();
    let editing_pinned = shared.store.read_with::<GridStoreState, _>(&shared.scope, &shared.key, |st| st.editing.clone().filter(|e| e.display_row == usize::MAX)).flatten();
    let mut wrap = col().key(format!("{}-pinned-data-{tag}", shared.key)).w_full().shrink_by(0.0).fill(palette.footer_bg);
    if !is_top {
        wrap = wrap.child(el().w_full().h(1.0).shrink_by(0.0).fill(cx.theme().color_border));
    }
    for &orig_idx in orig_list {
        let Some(row_el) = shared.rows.with_row(orig_idx, |item| {
            let rid = shared.row_key_at(orig_idx, Some(item)).unwrap_or_else(|| orig_idx.to_string());
            let fill_cells = |cols: &[ResolvedColumn<T>], mut grp: El| {
                for col_res in cols {
                    let mut cell = row().key(format!("{}-pd-{tag}-{rid}-{}", shared.key, col_res.def.id))
                        .w(col_res.width).h(row_h).shrink_by(0.0).px(shared.cell_pad_x).center_y().clip_x();
                    if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
                    if let Some(ref edit) = editing_pinned && edit.orig_idx == orig_idx && edit.column_id == col_res.def.id {
                        let field = build_inline_text_input(cx, edit_input_key(&shared.key, &rid, &col_res.def.id), col_res.def.id.clone(), &edit.draft, cx.theme().font_tabular(shared.font_size), None, false, false)
                            .on_input_key_handler(edit_key_handler(Rc::clone(shared)));
                        cell = cell.child(build_inline_chrome(cx, InlineChromeSpec {
                            key: format!("{}-pd-chrome-{tag}-{rid}-{}", shared.key, col_res.def.id), height: (row_h - 6.0).max(20.0),
                            disabled: false, read_only: false, status: edit.error.as_ref().map(|_| ValidateStatus::Error), focused: Some(true),
                        }, field));
                    } else {
                        let (txt, is_err) = effective_cell_text(shared, col_res, item, orig_idx, batch_non_empty);
                        let align = match col_res.def.effective_align() { GridAlign::Left => Align::Start, GridAlign::Center => Align::Center, GridAlign::Right => Align::End };
                        if col_res.def.is_editable_at(item, orig_idx) {
                            let (sh_e, vc) = (Rc::clone(shared), col_res.visual_col);
                            let h = TxHandler::from_erased(move |sa, tx| start_edit_pinned_cell(&sh_e, orig_idx, vc, sa, tx));
                            cell = cell.cursor(Cursor::Pointer);
                            cell = if shared.single_click_edit { cell.on_press(h) } else { cell.on_double_press(h) };
                        }
                        cell = cell.child(text(txt).font(cx.theme().font_tabular(shared.font_size)).color(if is_err { cx.theme().error.base } else { cx.theme().color_text }).align(align).truncate().grow(1.0).min_w(0.0));
                    }
                    grp = grp.child(cell);
                }
                grp
            };
            let r = row().key(format!("{}-pd-row-{tag}-{rid}", shared.key)).w_full().h(row_h).shrink_by(0.0).fill(palette.footer_bg).border_sides(border_sides, palette.border_color);
            build_row_bands(r, shared, palette, row_h, None, BandLayout::PinnedStrip { sync, center_w, clip_key: &format!("{}-pd-center-clip-{tag}-{rid}", shared.key) },
                None, None, None, Vec::new(), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g), |_, _, g| g)
        }) else { continue };
        wrap = wrap.child(row_el);
    }
    if is_top {
        wrap = wrap.child(el().w_full().h(1.0).shrink_by(0.0).fill(cx.theme().color_border));
    }
    wrap
}

#[allow(clippy::too_many_arguments)]
fn build_virtual_rows_list<T: 'static>(
    cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, total_cols_w: f32,
    viewport_h: f32, row_heights_rev: u64, row_layout: Option<Rc<RowHeightLayout>>, band: RowBandMode, sync: &Rc<GridScrollSyncHandles>,
) -> El {
    let (key_sh, row_sh, pal, sync_r) = (Rc::clone(shared), Rc::clone(shared), *palette, Rc::clone(sync));
    let (theme_rc, locale_rc) = (Rc::clone(cx.theme_rc()), Rc::clone(cx.locale_rc()));
    let base_cx = UiCtx::from_parts(Rc::clone(&theme_rc), Rc::clone(&locale_rc), Rc::new(RefCell::new(OverlayCollector::new())), shared.store.clone(), Rc::clone(cx.host()), Rc::from(shared.scope.as_str()));
    let fonts = RowFonts::from_theme(&theme_rc, shared.font_size, shared.font_size_sm);
    let row_prefix = grid_row_key_prefix(&shared.key);
    let (key_buf, band_suffix) = (RefCell::new(String::with_capacity(row_prefix.len() + 24)), band_key_suffix(shared, band));
    let (overscan, edge) = if shared.allow_h && band == RowBandMode::Full {
        let sticky_per_row = usize::from(shared.sys_w > 0.0 || !shared.left_columns().is_empty()) + usize::from(!shared.right_columns().is_empty());
        if let Some(cap) = 232usize.checked_div(sticky_per_row) {
            let vis_rows = (viewport_h.max(300.0) / shared.row_height.max(16.0)).ceil();
            let max_ov = (((cap.max(24) as f32) - vis_rows) / (2.0 * vis_rows)).clamp(0.35, 0.5);
            (max_ov, (max_ov * 0.20).min(0.10).min(max_ov * 0.45))
        } else { (0.5, 0.10) }
    } else { (0.5, 0.10) };

    let mut list = col().key(format!("{}-rows{band_suffix}", shared.key)).min_w(total_cols_w).w_full().growth(GrowthSpec::default())
        .virtual_rows_erased_key_with(shared.display.len(), shared.row_height, move |_sr, di, emit| {
            use std::fmt::Write;
            let mut buf = key_buf.borrow_mut(); buf.clear(); buf.push_str(&row_prefix);
            match key_sh.display.node_at(di) {
                Some(DisplayRowRef::Data { orig_idx, .. }) if !key_sh.rows.write_lazy_key(orig_idx, &mut buf) => {
                    if let Some(id) = key_sh.row_key_at(orig_idx, None) { buf.push_str(&id); } else { let _ = write!(buf, "missing-{di}"); }
                }
                Some(DisplayRowRef::Data { .. }) => {}
                Some(DisplayRowRef::Group(g)) => buf.push_str(&g.group_key),
                Some(DisplayRowRef::GroupFooter(f)) => { buf.push_str("grp-total-"); buf.push_str(&f.group_key); }
                Some(DisplayRowRef::GrandTotal(_)) => buf.push_str("grand-total"),
                Some(DisplayRowRef::Detail { orig_idx, .. }) => { let _ = write!(buf, "detail-{orig_idx}"); }
                Some(DisplayRowRef::FullWidth { orig_idx }) => { let _ = write!(buf, "fw-{orig_idx}"); }
                None => { let _ = write!(buf, "missing-{di}"); }
            }
            if !band_suffix.is_empty() { buf.push_str(band_suffix); }
            emit(&buf);
        }, move |_sr: StateRef<'_>, di: usize| build_virtual_row(&base_cx, &row_sh, &pal, &theme_rc, &locale_rc, &fonts, di, total_cols_w, band, &sync_r))
        .virtual_rows_version(shared.projection_hash).virtual_overscan(overscan, edge).virtual_fill(VirtualFill::Eager);
    if let Some(layout) = row_layout {
        let (fb_h, auto_h) = (shared.row_height, shared.has_auto_height_cols);
        list = list.virtual_row_heights_erased(move |_sr, di| Some(layout.row_height(di, fb_h)))
            .virtual_row_heights_version((shared.projection_hash, shared.row_height.to_bits(), shared.group_row_height.to_bits(), auto_h, row_heights_rev));
    }
    list
}

fn build_pinned_summary_rows<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, is_top: bool, sync: &GridScrollSyncHandles, center_w: f32) -> El {
    let rows_def = if is_top { &shared.pinned_top_rows } else { &shared.pinned_bottom_rows };
    let mut stack = col().key(format!("{}-pinned-{}-rows", shared.key, if is_top { "top" } else { "bottom" })).w_full().shrink_by(0.0).fill(palette.header_bg);
    if !is_top {
        stack = stack.child(el().w_full().h(1.0).shrink_by(0.0).fill(cx.theme().color_border));
    }
    for (r_idx, prow) in rows_def.iter().enumerate() {
        stack = stack.child(build_summary_row_el(cx, shared, palette, prow, is_top, r_idx, shared.row_height, sync, center_w));
    }
    if is_top {
        stack = stack.child(el().w_full().h(1.0).shrink_by(0.0).fill(cx.theme().color_border));
    }
    shared.parts.apply_part(DataGridPart::PinnedSummary, stack, cx.theme())
}

#[allow(clippy::too_many_arguments)]
fn build_summary_row_el<T: 'static>(cx: &UiCtx, shared: &Rc<GridShared<T>>, palette: &GridPalette, prow: &GridPinnedRow, is_top: bool, r_idx: usize, row_h: f32, sync: &GridScrollSyncHandles, center_w: f32) -> El {
    let theme = cx.theme();
    let mut tab_font = theme.font_tabular(shared.font_size);
    tab_font.weight = 600.0;
    let prow_tag = if is_top { "-top" } else { "" };
    let fill_cells = |cols: &[ResolvedColumn<T>], mut grp: El| {
        for c in cols {
            let mut cell = row().key(format!("{}-prow{prow_tag}-{r_idx}-{}", shared.key, c.def.id)).w(c.width).h(row_h).shrink_by(0.0).px(shared.cell_pad_x).center_y().clip_x();
            if shared.cell_borders { cell = cell.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color); }
            cell = match c.def.effective_align() { GridAlign::Left => cell.justify_start(), GridAlign::Center => cell.justify_center(), GridAlign::Right => cell.justify_end() };
            grp = grp.child(cell.child(text(prow.cells.get(&c.def.id).cloned().unwrap_or_default()).font(tab_font).color(theme.color_text).truncate().min_w(0.0)));
        }
        grp
    };
    let row_el = row().key(format!("{}-prow{prow_tag}-{r_idx}", shared.key)).w_full().h(row_h).shrink_by(0.0).fill(palette.header_bg)
        .border_sides(if is_top { [0.0, 0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0] }, palette.border_color);
    build_row_bands(row_el, shared, palette, row_h, Some(palette.header_bg),
        BandLayout::PinnedStrip { sync, center_w, clip_key: &format!("{}-prow{prow_tag}-center-clip-{r_idx}", shared.key) },
        Some(format!("{}-prow{prow_tag}-left-{r_idx}", shared.key)),
        Some(format!("{}-prow{prow_tag}-center-{r_idx}", shared.key)),
        Some(format!("{}-prow{prow_tag}-right-{r_idx}", shared.key)),
        Vec::new(), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g), |c, g| fill_cells(c, g), |_, _, g| g)
}

pub(crate) use crate::data_grid::interact::keyboard::build_grid_key_handler;
