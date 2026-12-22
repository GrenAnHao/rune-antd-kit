//! Persistent `TableUiState` (`WidgetStore`) and shared Ant Design Table drag-sorting
//! overlay / column-chrome helpers powered by `antd_primitives::dnd`.

use std::rc::Rc;

use rune::{Anim, Color, El, Shadow, StateAccess, Tx, el, text};

use antd_primitives::dnd::{
    CollisionDetection, DndContext, DndHandle, DragModifier, DragOverlay, DragOverlayStyle,
    SortableContext, SortingStrategy, sortable_curve,
};

use crate::context::UiCtx;

use crate::data_display::table_column::TableSortState;
use crate::store::WidgetStore;
use crate::theme::AntTheme;
use crate::types::alpha_over;

pub(crate) type TableReorderHandler = Rc<dyn Fn(StateAccess<'_>, &[String], &mut Tx)>;

/// Persistent uncontrolled UI state stored per `Table` in `WidgetStore`.
#[derive(Clone, Default)]
pub(crate) struct TableUiState {
    pub multi_sorts: Vec<TableSortState>,
    pub seeded_sort: bool,
    pub expanded_keys: Vec<String>,
    pub seeded_expand: bool,
    pub selected_keys: Vec<String>,
    pub seeded_selection: bool,
    pub sel_menu_open: bool,
    pub current_page: usize,
    pub seeded_page: bool,
    pub page_size: usize,
    pub seeded_page_size: bool,
    pub row_order: Option<Vec<String>>,
    pub last_row_sig: u64,
    pub col_order: Option<Vec<String>>,
    pub last_col_sig: u64,
    pub last_scroll_req: Option<(String, u64)>,
}

pub(crate) fn update_table_state<R>(
    store: &WidgetStore,
    scope: &str,
    table_key: &str,
    f: impl FnOnce(&mut TableUiState) -> R,
) -> R {
    let mut out = None;
    store.update::<TableUiState>(scope, table_key, TableUiState::default, |st| {
        out = Some(f(st));
    });
    out.expect("WidgetStore::update always invokes callback")
}

/// Applies Ant Design column drag-sorting source dimming + target edge drop indicator.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_col_drag_cell_chrome(
    mut cell: El,
    table_key: &str,
    col_key: &str,
    is_header: bool,
    base_bg: Color,
    col_sortable: Option<&SortableContext>,
    visible_col_keys: &[String],
    theme: &AntTheme,
) -> El {
    let curve = sortable_curve();
    cell = if theme.motion {
        cell.animated_changes()
            .frame_motion(curve)
            .opacity_motion(Anim::INSTANT)
    } else {
        cell.instant_changes()
            .frame_motion(Anim::INSTANT)
            .opacity_motion(Anim::INSTANT)
    };
    let Some(sc) = col_sortable else {
        return cell;
    };
    let Some(from_idx) = sc.active_index() else {
        return cell;
    };
    let active_key = visible_col_keys.get(from_idx).map(String::as_str);
    if active_key == Some(col_key) {
        let dim_bg = alpha_over(theme.color_fill_secondary, base_bg);
        return cell.fill(dim_bg).opacity(0.5);
    }
    if let Some(target_idx) = sc.over_index()
        && from_idx != target_idx
        && visible_col_keys.get(target_idx).map(String::as_str) == Some(col_key)
    {
        let on_right = target_idx > from_idx;
        let mut bar = el().w(2.0).fill(theme.primary.base).inert().instant_changes();
        if is_header {
            bar = bar.key(format!("{table_key}/col-drop-{col_key}"));
        }
        bar = if on_right {
            bar.pin(None, Some(0.0), Some(0.0), Some(0.0))
        } else {
            bar.pin(Some(0.0), Some(0.0), None, Some(0.0))
        };
        cell = cell.child(bar);
    }
    cell
}

/// Builds the raised `<DragOverlay>` floating header ghost matching `drag-column-sorting.tsx`.
pub(crate) fn build_col_drag_overlay(
    table_key: &str,
    resolve_title: impl FnOnce(&str) -> String,
    col_dnd: &DndHandle,
    pad_x: f32,
    theme: &AntTheme,
) -> Option<El> {
    let origin = col_dnd
        .container_rect()
        .map_or([0.0, 0.0], |r| [r[0], r[1]]);
    DragOverlay::new(col_dnd)
        .key(format!("{table_key}/col-drag-overlay"))
        .style(DragOverlayStyle::Raw)
        .build_inline(origin, theme, |active| {
            let title = resolve_title(&active.id);
            let lift_shadow = Color::BLACK.alpha(if theme.dark { 0.42 } else { 0.14 });
            let bg = alpha_over(theme.color_fill_alter, theme.color_bg_elevated);
            el().w_full()
                .h_full()
                .min_w(48.0)
                .min_h(32.0)
                .px(pad_x)
                .center_y()
                .fill(bg)
                .border(1.0, theme.primary.border)
                .radius(theme.border_radius_sm)
                .box_shadow(Shadow {
                    y: 6.0,
                    blur: 16.0,
                    color: lift_shadow,
                    ..Shadow::default()
                })
                .child(
                    text(title)
                        .font(theme.font_strong())
                        .color(theme.color_text),
                )
        })
}

pub(crate) fn open_table_row_dnd(
    cx: &UiCtx,
    enabled: bool,
    dnd_id: String,
    table_key: &str,
    visible_row_keys: &[String],
    fallback_row_h: f32,
    on_reorder: Option<TableReorderHandler>,
) -> (Option<DndHandle>, Option<SortableContext>) {
    if !enabled {
        return (None, None);
    }
    let st_r = cx.store().clone();
    let sc_r = cx.scope().to_owned();
    let tk_r = table_key.to_owned();
    let vis_r = visible_row_keys.to_vec();
    let dnd = DndContext::new(dnd_id)
        .collision_detection(CollisionDetection::ClosestCenterY)
        .modifier(DragModifier::RestrictToVerticalAxis)
        .activation_distance(1.0)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some(next) = ev.reordered_ids(&vis_r) else {
                return;
            };
            update_table_state(&st_r, &sc_r, &tk_r, |st| {
                st.row_order = Some(next.clone());
            });
            if let Some(cb) = &on_reorder {
                cb(s, &next, tx);
            }
        })
        .open(cx);
    let sortable = dnd
        .sortable(visible_row_keys.to_vec())
        .strategy(SortingStrategy::VerticalList)
        .fallback_item_size(fallback_row_h);
    (Some(dnd), Some(sortable))
}

pub(crate) fn open_table_col_dnd(
    cx: &UiCtx,
    enabled: bool,
    dnd_id: String,
    table_key: &str,
    visible_col_keys: &[String],
    on_reorder: Option<TableReorderHandler>,
) -> (Option<DndHandle>, Option<SortableContext>) {
    if !enabled {
        return (None, None);
    }
    let st_c = cx.store().clone();
    let sc_c = cx.scope().to_owned();
    let tk_c = table_key.to_owned();
    let vis_c = visible_col_keys.to_vec();
    let dnd = DndContext::new(dnd_id)
        .collision_detection(CollisionDetection::ClosestCenterX)
        .modifier(DragModifier::RestrictToHorizontalAxis)
        .activation_distance(1.0)
        .on_drag_end_erased(move |s, ev, tx| {
            let Some(next) = ev.reordered_ids(&vis_c) else {
                return;
            };
            update_table_state(&st_c, &sc_c, &tk_c, |st| {
                st.col_order = Some(next.clone());
            });
            if let Some(cb) = &on_reorder {
                cb(s, &next, tx);
            }
        })
        .open(cx);
    let sortable = dnd
        .sortable(visible_col_keys.to_vec())
        .strategy(SortingStrategy::Disabled);
    (Some(dnd), Some(sortable))
}
