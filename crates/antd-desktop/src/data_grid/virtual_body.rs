//! Virtualized grid body: `El::virtual_rows_erased_key_with`, optional variable row heights for
//! Master/Detail panels, pinned top/bottom summary rows inside the same `scroll_xy` viewport,
//! horizontal column virtualization with hysteresis band, dual-axis `OverlayScrollBar`,
//! viewport-height pinned-column edge shadows, fixed-topology loading overlay, and keyboard nav.

use std::cell::{Cell, RefCell};
use std::f32::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use rune::{Color, El, GrowthSpec, Live, ScrollPos, ScrollSpec, Spring, StateRef, TextStyle, Tx, col, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::overlay::OverlayCollector;
use antd_primitives::primitives::overlay_scrollbar::{
    OverlayScrollBarInsets, OverlayScrollBarStyle, ScrollBarConfig, ScrollBarVisibility,
    build_scrollbar_track, get_or_init_handles,
};

use crate::locale::DataGridLocale;

use super::cell_render::build_virtual_row;
use super::column::ColumnWindow;
use super::empty_view::build_empty_view;
use super::row_model::DisplayRowRef;
use super::{
    DataGridPart, GridAlign, GridPalette, GridPinnedRow, GridShared, GridStoreState,
    ResolvedColumn, grid_viewport_key,
};

/// Precomputed font styles reused across every virtual row and cell built in a pass.
pub(super) struct RowFonts {
    pub base: TextStyle,
    pub base_bold: TextStyle,
    pub tabular: TextStyle,
    pub tabular_bold: TextStyle,
    pub tabular_sm: TextStyle,
}

impl RowFonts {
    fn from_theme(theme: &antd_tokens::theme::AntTheme, font_size: f32, font_size_sm: f32) -> Self {
        let base = theme.font_base();
        let mut base_bold = base.clone();
        base_bold.weight = 600.0;
        let tabular = theme.font_tabular(font_size);
        let mut tabular_bold = tabular.clone();
        tabular_bold.weight = 600.0;
        let tabular_sm = theme.font_tabular(font_size_sm);
        Self {
            base,
            base_bold,
            tabular,
            tabular_bold,
            tabular_sm,
        }
    }
}

struct GroupLabelTrack {
    live: Live<[f32; 2]>,
    last: Cell<[f32; 2]>,
    cell_x0: Cell<f32>,
    cell_w: Cell<f32>,
    label_w: Rc<Cell<f32>>,
    align: Cell<GridAlign>,
}

fn compute_group_label_offset(
    scroll_x: f32,
    cell_x0: f32,
    cell_w: f32,
    label_w: f32,
    align: GridAlign,
) -> [f32; 2] {
    const PAD: f32 = 8.0;
    if label_w <= 0.0 || cell_w - 2.0 * PAD <= label_w {
        return [0.0, 0.0];
    }
    let nat_x = match align {
        GridAlign::Left => PAD,
        GridAlign::Center => ((cell_w - label_w) * 0.5).max(PAD),
        GridAlign::Right => (cell_w - PAD - label_w).max(PAD),
    };
    let min_x = (scroll_x - cell_x0 + PAD).max(PAD);
    let max_x = (cell_w - PAD - label_w).max(PAD);
    let target_x = nat_x.max(min_x).min(max_x);
    let dx = target_x - nat_x;
    if dx.abs() < 0.01 { [0.0, 0.0] } else { [dx, 0.0] }
}

/// Persistent `WidgetStore`-backed `Live` handles syncing viewport edge shadows and the
/// horizontally scrolled center strips of headers, floating filters, and pinned summary rows
/// without nesting `sticky_left`/`sticky_right` inside `sticky_top`/`sticky_bottom`.
pub(crate) struct GridScrollSyncHandles {
    pub top_shadow: Live<f32>,
    last_top_shadow: Cell<f32>,
    pub left_shadow: Live<f32>,
    last_left_shadow: Cell<f32>,
    pub right_shadow: Live<f32>,
    last_right_shadow: Cell<f32>,
    scroll_x: Cell<f32>,
    center_w: Cell<f32>,
    active_strips: Cell<usize>,
    strips: RefCell<Vec<(Live<[f32; 4]>, Cell<[f32; 4]>, f32)>>,
    active_group_labels: Cell<usize>,
    group_labels: RefCell<Vec<GroupLabelTrack>>,
}

#[derive(Clone)]
struct GridScrollSyncStore(Rc<GridScrollSyncHandles>);

impl Default for GridScrollSyncStore {
    fn default() -> Self {
        Self(Rc::new(GridScrollSyncHandles {
            top_shadow: Live::new(0.0_f32),
            last_top_shadow: Cell::new(0.0_f32),
            left_shadow: Live::new(0.0_f32),
            last_left_shadow: Cell::new(0.0_f32),
            right_shadow: Live::new(1.0_f32),
            last_right_shadow: Cell::new(1.0_f32),
            scroll_x: Cell::new(0.0_f32),
            center_w: Cell::new(0.0_f32),
            active_strips: Cell::new(0),
            strips: RefCell::new(Vec::new()),
            active_group_labels: Cell::new(0),
            group_labels: RefCell::new(Vec::new()),
        }))
    }
}

pub(crate) fn get_or_init_sync(
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    sync_key: &str,
) -> Rc<GridScrollSyncHandles> {
    store
        .get_or_insert_with::<GridScrollSyncStore>(scope, sync_key, GridScrollSyncStore::default)
        .0
}

impl GridScrollSyncHandles {
    pub(crate) fn begin_frame(&self, center_w: f32) {
        self.center_w.set(center_w);
        self.active_strips.set(0);
        self.active_group_labels.set(0);
    }

    pub(crate) fn next_group_label(
        &self,
        cell_x0: f32,
        cell_w: f32,
        align: GridAlign,
    ) -> (Live<[f32; 2]>, Rc<Cell<f32>>) {
        let slot = self.active_group_labels.get();
        self.active_group_labels.set(slot + 1);
        let sx = self.scroll_x.get();
        let mut labels = self.group_labels.borrow_mut();
        if slot >= labels.len() {
            let label_w = Rc::new(Cell::new(0.0_f32));
            let want = [0.0, 0.0];
            let live = Live::new(want);
            labels.push(GroupLabelTrack {
                live: live.clone(),
                last: Cell::new(want),
                cell_x0: Cell::new(cell_x0),
                cell_w: Cell::new(cell_w),
                label_w: Rc::clone(&label_w),
                align: Cell::new(align),
            });
            return (live, label_w);
        }
        let t = &labels[slot];
        t.cell_x0.set(cell_x0);
        t.cell_w.set(cell_w);
        t.align.set(align);
        let want = compute_group_label_offset(sx, cell_x0, cell_w, t.label_w.get(), align);
        if t.last.get() != want {
            t.last.set(want);
            t.live.snap(want);
        }
        (t.live.clone(), Rc::clone(&t.label_w))
    }

    pub(crate) fn next_strip(&self, center_w: f32, row_h: f32) -> Live<[f32; 4]> {
        let slot = self.active_strips.get();
        self.active_strips.set(slot + 1);
        let sx = self.scroll_x.get();
        let want = [-sx, 0.0, center_w, row_h];
        let mut strips = self.strips.borrow_mut();
        if slot >= strips.len() {
            strips.push((Live::new(want), Cell::new(want), row_h));
            return strips[slot].0.clone();
        }
        let (ref live, ref last, ref mut h_slot) = strips[slot];
        *h_slot = row_h;
        if last.get() != want {
            last.set(want);
            live.snap(want);
        }
        live.clone()
    }

    fn sync_pos(&self, pos: ScrollPos, has_left: bool, has_right: bool) {
        let want_top = if pos.offset[1] > 0.5 { 1.0 } else { 0.0 };
        if self.last_top_shadow.get() != want_top {
            self.last_top_shadow.set(want_top);
            self.top_shadow.snap(want_top);
        }
        if has_left {
            let want_left = if pos.offset[0] > 0.5 { 1.0 } else { 0.0 };
            if self.last_left_shadow.get() != want_left {
                self.last_left_shadow.set(want_left);
                self.left_shadow.snap(want_left);
            }
        }
        if has_right {
            let want_right = if pos.max[0] > 0.5 && pos.offset[0] < pos.max[0] - 0.5 {
                1.0
            } else {
                0.0
            };
            if self.last_right_shadow.get() != want_right {
                self.last_right_shadow.set(want_right);
                self.right_shadow.snap(want_right);
            }
        }
        let sx = pos.offset[0].max(0.0);
        if (sx - self.scroll_x.get()).abs() > 0.01 {
            self.scroll_x.set(sx);
            let cw = self.center_w.get();
            let count = self.active_strips.get();
            let strips = self.strips.borrow();
            for (live, last, row_h) in strips.iter().take(count) {
                let want = [-sx, 0.0, cw, *row_h];
                if last.get() != want {
                    last.set(want);
                    live.snap(want);
                }
            }
            let l_count = self.active_group_labels.get();
            let labels = self.group_labels.borrow();
            for t in labels.iter().take(l_count) {
                let want = compute_group_label_offset(
                    sx,
                    t.cell_x0.get(),
                    t.cell_w.get(),
                    t.label_w.get(),
                    t.align.get(),
                );
                if t.last.get() != want {
                    t.last.set(want);
                    t.live.snap(want);
                }
            }
        }
    }
}

/// Clips and horizontally tracks a header, floating-filter, or pinned-summary center group
/// against the body viewport's `scroll_x` via a zero-commit `Live<[f32; 4]>`.
pub(crate) fn wrap_center_strip(
    allow_h: bool,
    sync: &GridScrollSyncHandles,
    center_w: f32,
    row_h: f32,
    center_group: El,
    clip_key: String,
) -> El {
    let inner = if allow_h {
        let strip_live = sync.next_strip(center_w, row_h);
        center_group
            .w(center_w)
            .absolute(0.0, 0.0)
            .live_rect(strip_live.smooth(Spring::NONE))
    } else {
        center_group
    };
    el().key(clip_key)
        .grow(1.0)
        .min_w(0.0)
        .h(row_h)
        .clip_x()
        .child(inner)
}

/// Builds the main scrollable body with externally pinned header/summary rows (avoiding nested
/// sticky scopes so Rune preserves `SpatialNode` pure-scroll), loading overlay, and scrollbars.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_virtual_body<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    state: &GridStoreState,
    palette: &GridPalette,
    header_stack: El,
    sync: &Rc<GridScrollSyncHandles>,
    dl: &DataGridLocale,
) -> El {
    let theme = cx.theme();
    let total_cols_w = shared
        .resolved_total_width
        .max(state.col_window.viewport_w)
        .max(120.0);
    let center_w = (shared.resolved_total_width - shared.left_pinned_width - shared.right_pinned_width).max(0.0);
    let has_active_filters = !state.filters.values().all(|v| v.is_empty())
        || !state.floating_filters.values().all(|v| v.trim().is_empty())
        || state.multi_filters.values().any(|g| !g.conditions.is_empty())
        || !state.advanced_filter.trim().is_empty()
        || !state.quick_filter.trim().is_empty();
    let vp_key = grid_viewport_key(&shared.key);

    let style = OverlayScrollBarStyle::desktop_grid(theme);
    let sb_vis = shared.scroll_bar_visibility;
    let allow_h = shared.allow_h;
    let has_left_shadow = allow_h && shared.left_pinned_width > 0.0;
    let has_right_shadow = allow_h && shared.right_pinned_width > 0.0;
    let handles = if sb_vis != ScrollBarVisibility::Never {
        let h = get_or_init_handles(&shared.store, &shared.scope, &format!("{}/sb", shared.key));
        h.configure(ScrollBarConfig {
            visibility: sb_vis,
            allow_v: true,
            allow_h,
            split_axes: false,
            gutter_h: false,
            insets: OverlayScrollBarInsets {
                top: 0.0,
                bottom: 0.0,
                left: shared.left_pinned_width,
                right: shared.right_pinned_width,
            },
            style,
        });
        Some(h)
    } else {
        None
    };

    let col_window = Rc::new(RefCell::new(ColumnWindow {
        anchor_x: shared.col_window_anchor_x,
        live_x: Rc::new(Cell::new(shared.col_window_anchor_x)),
        viewport_w: state.col_window.viewport_w.max(1.0),
        pinned_col: shared.pinned_active_column.clone(),
    }));

    let mut viewport = col()
        .key(vp_key.clone())
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .w_full()
        .scroll(ScrollSpec { stick_bottom: false });
    if allow_h {
        viewport = viewport.scroll_xy();
    } else {
        viewport = viewport.clip_x();
    }

    let sb_sync = handles.clone();
    let cw_scroll = Rc::clone(&col_window);
    let sync_cb = Rc::clone(sync);
    viewport = viewport.chain_scroll_offset(move |pos| {
        if let Some(ref sb) = sb_sync {
            sb.sync(pos);
        }
        cw_scroll.borrow().set_live_x(pos.offset[0]);
        sync_cb.sync_pos(pos, has_left_shadow, has_right_shadow);
    });

    let vp_w_cell = Rc::new(Cell::new(state.col_window.viewport_w));
    let vp_h_cell = Rc::new(Cell::new(state.viewport_h));
    let has_flex = shared.columns.iter().any(|c| c.def.flex.is_some());
    let vp_w_l = Rc::clone(&vp_w_cell);
    let vp_h_l = Rc::clone(&vp_h_cell);
    let sh_lay = Rc::clone(shared);
    viewport = viewport.on_layout_any(move |rect, tx| {
        let prev_w = vp_w_l.get();
        let prev_h = vp_h_l.get();
        let w_changed = rect[2] > 1.0 && (rect[2] - prev_w).abs() > 0.5;
        let h_changed = rect[3] > 1.0 && (rect[3] - prev_h).abs() > 0.5;
        if w_changed {
            vp_w_l.set(rect[2]);
        }
        if h_changed {
            vp_h_l.set(rect[3]);
        }
        let needs_rebuild = w_changed
            && (has_flex
                || sh_lay.virtual_columns
                || rect[2] >= sh_lay.resolved_total_width - 1.0
                || prev_w >= sh_lay.resolved_total_width - 1.0);
        if w_changed || h_changed {
            let apply = |st: &mut GridStoreState| {
                if w_changed { st.col_window.viewport_w = rect[2]; }
                if h_changed { st.viewport_h = rect[3]; }
            };
            if needs_rebuild {
                sh_lay.update(apply);
            } else {
                sh_lay.update_silent(apply);
            }
        }
        if needs_rebuild {
            tx.instant();
        } else {
            tx.live_only();
        }
    });

    // Skip `on_scroll_offset_handler` when every center column is already mounted so vertical
    // scrolling never activates `has_tx_watch` / `animating = true` in Rune.
    if shared.virtual_columns
        && allow_h
        && shared.visible_center_columns().len() < shared.center_columns().len()
    {
        let vp_w_h = Rc::clone(&vp_w_cell);
        let sh_probe = Rc::clone(shared);
        viewport = viewport.on_scroll_offset_handler(move |_sa, pos, tx| {
            let scroll_x = pos.offset[0].max(0.0);
            let vw = if pos.viewport[0] > 1.0 {
                pos.viewport[0]
            } else if vp_w_h.get() > 1.0 {
                vp_w_h.get()
            } else {
                640.0
            };
            // Strictly smaller than `layout_sync::compute_center_window`'s overscan `(vw * 0.6).max(320.0)`
            // so horizontal scrolling never reveals an unmounted column gap before re-anchoring.
            let band = (vw * 0.35).max(160.0);
            let lo = (sh_probe.col_window_anchor_x - band).max(0.0);
            let hi = sh_probe.col_window_anchor_x + vw + band;
            if scroll_x < lo || scroll_x + vw > hi {
                sh_probe.update(|st| {
                    st.col_window.anchor_x = scroll_x;
                });
                tx.instant();
            } else {
                tx.live_only();
            }
        });
    }

    let body_scroll = if shared.display.is_empty() {
        build_empty_view(cx, shared, palette, total_cols_w, has_active_filters)
    } else {
        build_virtual_rows_list(cx, shared, palette, total_cols_w, state.viewport_h)
    }
    .min_w(total_cols_w)
    .w_full();
    viewport = viewport.child(body_scroll);

    let mut body_area = col()
        .key(format!("{}-body-area", shared.key))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .w_full()
        .child(viewport);

    // Viewport-wide/height edge shadow strips replace `.stuck_shadow(...)` so
    // `SpatialTree::flatten_within_populated` keeps its pure-scroll fast path during scrolling.
    body_area = body_area.child(
        el()
            .key(format!("{}-pin-shadow-top", shared.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), None)
            .h(6.0)
            .linear_gradient(PI, [(0.0, palette.pin_shadow_color), (1.0, Color::TRANSPARENT)])
            .live_opacity(&sync.top_shadow)
            .inert(),
    );
    if has_left_shadow {
        body_area = body_area.child(
            el()
                .key(format!("{}-pin-shadow-left", shared.key))
                .pin(Some(shared.left_pinned_width), Some(0.0), None, Some(0.0))
                .w(8.0)
                .linear_gradient(FRAC_PI_2, [(0.0, palette.pin_shadow_color), (1.0, Color::TRANSPARENT)])
                .live_opacity(&sync.left_shadow)
                .inert(),
        );
    }
    if has_right_shadow {
        body_area = body_area.child(
            el()
                .key(format!("{}-pin-shadow-right", shared.key))
                .pin(None, Some(0.0), Some(shared.right_pinned_width), Some(0.0))
                .w(8.0)
                .linear_gradient(FRAC_PI_2, [(0.0, Color::TRANSPARENT), (1.0, palette.pin_shadow_color)])
                .live_opacity(&sync.right_shadow)
                .inert(),
        );
    }

    if shared.loading {
        body_area = body_area.child(
            col()
                .key(format!("{}-loading-overlay", shared.key))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .justify_center()
                .fill(palette.surface_bg.alpha(0.65))
                .inert()
                .child(
                    row()
                        .px(12.0)
                        .py(6.0)
                        .radius(theme.border_radius_sm)
                        .fill(theme.color_bg_elevated)
                        .border(1.0, theme.color_border_secondary)
                        .center_y()
                        .gap(6.0)
                        .child(
                            text(dl.loading_text.clone())
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        ),
                ),
        );
    }

    let handles_hov = handles.clone();
    if let Some(sb) = handles {
        if !shared.display.is_empty() {
            body_area = body_area.child(build_scrollbar_track(
                Rc::clone(&sb),
                1,
                &shared.key,
                vp_key.clone(),
                sb_vis,
                style,
            ));
        }
        if allow_h {
            body_area = body_area.child(build_scrollbar_track(
                sb,
                0,
                &shared.key,
                vp_key,
                sb_vis,
                style,
            ));
        }
    }

    let mut area = col()
        .key(format!("{}-scroll-area", shared.key))
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .w_full()
        .on_hover_change_any(move |hovered: bool, tx: &mut Tx| {
            tx.live_only();
            if let Some(ref sb) = handles_hov {
                sb.set_area_hovered(hovered);
            }
        })
        .child(header_stack);
    if !shared.pinned_top_rows.is_empty() {
        area = area.child(build_pinned_summary_rows(cx, shared, palette, true, sync, center_w));
    }
    area = area.child(body_area);
    if !shared.pinned_bottom_rows.is_empty() {
        area = area.child(build_pinned_summary_rows(cx, shared, palette, false, sync, center_w));
    }
    area
}

fn build_virtual_rows_list<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    total_cols_w: f32,
    viewport_h: f32,
) -> El {
    let key_sh = Rc::clone(shared);
    let row_sh = Rc::clone(shared);
    let pal = *palette;
    let theme_rc = Rc::clone(cx.theme_rc());
    let locale_rc = Rc::clone(cx.locale_rc());
    let base_cx = UiCtx::from_parts(
        Rc::clone(&theme_rc),
        Rc::clone(&locale_rc),
        Rc::new(RefCell::new(OverlayCollector::new())),
        shared.store.clone(),
        Rc::clone(cx.host()),
        Rc::from(shared.scope.as_str()),
    );
    let fonts = RowFonts::from_theme(&theme_rc, shared.font_size, shared.font_size_sm);
    let has_variable_heights = (!shared.effective_group_columns.is_empty()
        && shared.infinite_group_lookup.is_none())
        || shared.detail_render.is_some();
    let key_buf = RefCell::new(String::with_capacity(shared.key.len() + 32));

    // Keep overscan within Rune's `spatial.rs` populated overhang (`0.5 * viewport_h`) so
    // non-commit scroll frames stay on `flatten_within_populated`, use `VirtualFill::Eager`
    // to avoid follow-up fill animation frames, and cap rows under `MAX_SPATIAL_NODES = 256`.
    let target_overscan = 0.5_f32;
    let target_edge = 0.10_f32;
    let (overscan, edge) = if shared.allow_h {
        let sticky_per_row = usize::from(shared.sys_w > 0.0 || !shared.left_columns().is_empty())
            + usize::from(!shared.right_columns().is_empty());
        if sticky_per_row > 0 {
            let vis_rows = (viewport_h.max(300.0) / shared.row_height.max(16.0)).ceil();
            let max_rows = (232 / sticky_per_row).max(24) as f32;
            let max_ov = ((max_rows - vis_rows) / (2.0 * vis_rows)).clamp(0.35, target_overscan);
            let capped_edge = (max_ov * 0.20).min(target_edge).min(max_ov * 0.45);
            (max_ov, capped_edge)
        } else {
            (target_overscan, target_edge)
        }
    } else {
        (target_overscan, target_edge)
    };

    let mut list = col()
        .key(format!("{}-rows", shared.key))
        .min_w(total_cols_w)
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows_erased_key_with(
            shared.display.len(),
            shared.row_height,
            move |_sr, display_idx, emit| {
                let mut buf = key_buf.borrow_mut();
                buf.clear();
                buf.push_str(&key_sh.key);
                buf.push_str("-row-");
                match key_sh.display.node_at(display_idx) {
                    Some(DisplayRowRef::Data { orig_idx, .. }) => {
                        if !key_sh.rows.write_lazy_key(orig_idx, &mut buf) {
                            if let Some(row_id) = key_sh.row_key_at(orig_idx, None) {
                                buf.push_str(&row_id);
                            } else {
                                use std::fmt::Write;
                                let _ = write!(buf, "missing-{display_idx}");
                            }
                        }
                    }
                    Some(DisplayRowRef::Group(g)) => buf.push_str(&g.group_key),
                    Some(DisplayRowRef::GroupFooter(f)) => {
                        buf.push_str("grp-total-");
                        buf.push_str(&f.group_key);
                    }
                    Some(DisplayRowRef::GrandTotal(_)) => buf.push_str("grand-total"),
                    Some(DisplayRowRef::Detail { orig_idx, .. }) => {
                        use std::fmt::Write;
                        let _ = write!(buf, "detail-{orig_idx}");
                    }
                    None => {
                        use std::fmt::Write;
                        let _ = write!(buf, "missing-{display_idx}");
                    }
                }
                emit(&buf);
            },
            move |_sr: StateRef<'_>, display_idx: usize| {
                build_virtual_row(
                    &base_cx, &row_sh, &pal, &theme_rc, &locale_rc, &fonts,
                    display_idx, total_cols_w,
                )
            },
        )
        .virtual_rows_version(shared.projection_hash)
        .virtual_overscan(overscan, edge)
        .virtual_fill(rune::VirtualFill::Eager);

    if has_variable_heights {
        let sh_h = Rc::clone(shared);
        list = list
            .virtual_row_heights_erased(move |_sr, display_idx| -> Option<f32> {
                match sh_h.display.node_at(display_idx)? {
                    DisplayRowRef::Data { .. } | DisplayRowRef::GroupFooter(_) | DisplayRowRef::GrandTotal(_) => Some(sh_h.row_height),
                    DisplayRowRef::Group(_) => Some(sh_h.group_row_height),
                    DisplayRowRef::Detail { height, .. } => Some(height),
                }
            })
            .virtual_row_heights_version((
                shared.projection_hash,
                shared.row_height.to_bits(),
                shared.group_row_height.to_bits(),
            ));
    }
    list
}

fn build_pinned_summary_rows<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    is_top: bool,
    sync: &GridScrollSyncHandles,
    center_w: f32,
) -> El {
    let rows_def = if is_top { &shared.pinned_top_rows } else { &shared.pinned_bottom_rows };
    let row_h = shared.row_height;
    let mut stack = col()
        .key(format!("{}-pinned-{}-rows", shared.key, if is_top { "top" } else { "bottom" }))
        .w_full()
        .shrink_by(0.0)
        .fill(palette.header_bg);
    for (r_idx, prow) in rows_def.iter().enumerate() {
        let row_el = build_summary_row_el(cx, shared, palette, prow, is_top, r_idx, row_h, sync, center_w);
        stack = stack.child(row_el);
    }
    shared.parts.apply_part(DataGridPart::PinnedSummary, stack, cx.theme())
}

#[allow(clippy::too_many_arguments)]
fn build_summary_row_el<T: 'static>(
    cx: &UiCtx,
    shared: &Rc<GridShared<T>>,
    palette: &GridPalette,
    prow: &GridPinnedRow,
    is_top: bool,
    r_idx: usize,
    row_h: f32,
    sync: &GridScrollSyncHandles,
    center_w: f32,
) -> El {
    let theme = cx.theme();
    let sys_w = shared.sys_w;
    let tab_font = theme.font_tabular(shared.font_size);
    let build_cells = |cols: &[ResolvedColumn<T>]| -> Vec<El> {
        cols.iter()
            .map(|col| {
                let txt = prow
                    .cells
                    .get(&col.def.id)
                    .cloned()
                    .unwrap_or_default();
                let mut c = row()
                    .key(format!("{}-prow-{}-{}", shared.key, r_idx, col.def.id))
                    .w(col.width)
                    .h(row_h)
                    .shrink_by(0.0)
                    .px(shared.cell_pad_x)
                    .center_y()
                    .clip_x();
                if shared.cell_borders {
                    c = c.border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
                }
                c = match col.def.effective_align() {
                    GridAlign::Left => c.justify_start(),
                    GridAlign::Center => c.justify_center(),
                    GridAlign::Right => c.justify_end(),
                };
                c.child(
                    text(txt)
                        .font(tab_font.clone())
                        .color(theme.color_text)
                        .truncate()
                        .min_w(0.0),
                )
            })
            .collect()
    };

    let mut row_el = row()
        .key(format!("{}-prow-{r_idx}", shared.key))
        .w_full()
        .h(row_h)
        .shrink_by(0.0)
        .fill(palette.header_bg)
        .border_sides(
            if is_top { [0.0, 0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0] },
            palette.border_color,
        );

    let left_cols = shared.left_columns();
    if sys_w > 0.0 || !left_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-prow-left-{r_idx}", shared.key))
            .h(row_h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([0.0, 1.0, 0.0, 0.0], palette.border_color);
        if sys_w > 0.0 {
            grp = grp.child(el().w(sys_w).h(row_h).shrink_by(0.0));
        }
        for c in build_cells(left_cols) {
            grp = grp.child(c);
        }
        row_el = row_el.child(grp);
    }
    let center_cols = shared.visible_center_columns();
    let mut center_grp = row()
        .key(format!("{}-prow-center-{r_idx}", shared.key))
        .h(row_h)
        .shrink_by(0.0);
    if !center_cols.is_empty() || (shared.virtual_columns && !shared.center_columns().is_empty()) {
        if shared.virtual_columns {
            center_grp = center_grp.child(el().w(shared.center_lead_w).h(row_h).shrink_by(0.0));
        }
        for c in build_cells(center_cols) {
            center_grp = center_grp.child(c);
        }
        if shared.virtual_columns {
            center_grp = center_grp.child(el().w(shared.center_trail_w).h(row_h).shrink_by(0.0));
        }
    }
    row_el = row_el.child(wrap_center_strip(
        shared.allow_h,
        sync,
        center_w,
        row_h,
        center_grp,
        format!("{}-prow-center-clip-{r_idx}", shared.key),
    ));
    let right_cols = shared.right_columns();
    if !right_cols.is_empty() {
        let mut grp = row()
            .key(format!("{}-prow-right-{r_idx}", shared.key))
            .h(row_h)
            .shrink_by(0.0)
            .fill(palette.header_bg)
            .border_sides([1.0, 0.0, 0.0, 0.0], palette.border_color);
        for c in build_cells(right_cols) {
            grp = grp.child(c);
        }
        row_el = row_el.child(grp);
    }
    row_el
}

pub(crate) use super::keyboard::build_grid_key_handler;
