//! Virtual and non-virtual row/group body builder for [`super::Listy`] (`Data Display`).

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use rune::{El, GrowthSpec, StateAccess, Tx, col, el, row};

use antd_primitives::dnd::{
    CollisionDetection, DndContext, DndHandle, DragModifier, SortableContext, SortableDragStyle,
    SortingStrategy, array_move,
};

use super::listy_parts::{
    FlatListyRow, ListyGroupSpec, ListyOrderState, ListyPart, build_drag_handle,
    build_group_segments, claim_scroll_seq, compute_virtual_version, flatten_grouped_rows,
};
use crate::context::UiCtx;
use crate::overlay::OverlayCollector;
use crate::primitives::PartModifiers;
use crate::store::WidgetStore;
use crate::theme::AntTheme;

pub(crate) type RowKeyFn = Rc<dyn Fn(usize) -> Cow<'static, str>>;
pub(crate) type ItemRenderFn = Rc<dyn Fn(usize, &UiCtx) -> El>;

pub(crate) struct ListyRenderCfg {
    pub key: String,
    pub count: usize,
    pub is_virtual: bool,
    pub item_h: f32,
    pub group_hdr_h: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub group_pad_y: f32,
    pub scroll_width: Option<f32>,
    pub row_hoverable: bool,
    pub split: bool,
    pub sticky: bool,
    pub draggable: bool,
    pub drag_handle: bool,
    pub user_version: Option<u64>,
    pub group: Option<ListyGroupSpec>,
    pub on_reorder: Option<ListyReorderFn>,
    pub row_key: RowKeyFn,
    pub item_render: ItemRenderFn,
    pub parts: PartModifiers<ListyPart>,
    pub nonvirt_bottom_req: Option<(String, f32, u64, f32)>,
    pub custom_order: Option<Vec<usize>>,
    pub order_key: String,
    pub scroll_req_key: String,
}

fn make_row_ctx(
    theme_rc: &Rc<AntTheme>,
    locale_rc: &Rc<crate::locale::AntLocale>,
    store: &WidgetStore,
    host: &Rc<dyn crate::host::DesktopHost>,
    scope: &str,
    suffix: &str,
) -> UiCtx {
    let full_scope = if scope.is_empty() {
        suffix.to_owned()
    } else {
        format!("{scope}/{suffix}")
    };
    UiCtx::from_parts(
        Rc::clone(theme_rc),
        Rc::clone(locale_rc),
        Rc::new(RefCell::new(OverlayCollector::new())),
        store.clone(),
        Rc::clone(host),
        full_scope,
    )
}

pub(crate) type ListyReorderFn = Rc<dyn Fn(StateAccess<'_>, usize, usize, &mut Tx)>;

pub(crate) fn build_listy_rows(cx: &UiCtx, cfg: ListyRenderCfg) -> El {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let count = cfg.count;
    let scroll_width = cfg.scroll_width;
    let item_h = cfg.item_h;
    let group_hdr_h = cfg.group_hdr_h;
    let pad_x = cfg.pad_x;
    let pad_y = cfg.pad_y;
    let group_pad_y = cfg.group_pad_y;
    let row_hoverable = cfg.row_hoverable;
    let hover_bg = theme.color_fill_tertiary;
    let split_rows = cfg.split;
    let split_col = theme.color_split;
    let draggable = cfg.draggable;
    let drag_handle = cfg.drag_handle;
    let pb_item = pad_y + if split_rows { 1.0 } else { 0.0 };
    let group_fill = crate::types::alpha_over(theme.color_fill_alter, theme.color_bg_container);
    let sticky_groups = cfg.sticky;

    let user_reorder = cfg.on_reorder;
    let init_order = cfg.custom_order.clone();
    let (st_mv, sc_mv, ok_mv) = (store.clone(), scope.to_owned(), cfg.order_key);
    let emit_reorder: ListyReorderFn =
        Rc::new(move |s, from, to, tx| {
            if let Some(cb) = &user_reorder {
                cb(s, from, to, tx);
            } else {
                let _ = st_mv.update::<ListyOrderState>(
                    &sc_mv,
                    &ok_mv,
                    ListyOrderState::default,
                    |st| {
                        if st.len != count || st.order.len() != count {
                            st.len = count;
                            st.order = init_order.clone().unwrap_or_else(|| (0..count).collect());
                        }
                        array_move(&mut st.order, from, to);
                    },
                );
            }
        });

    let dnd_handle: Option<DndHandle> = if draggable {
        let emit_mv_end = Rc::clone(&emit_reorder);
        Some(
            DndContext::new(format!("{}/dnd", cfg.key))
                .collision_detection(CollisionDetection::ClosestCenterY)
                .modifier(DragModifier::RestrictToVerticalAxis)
                .activation_distance(1.0)
                .on_drag_end_erased(move |s, ev, tx| {
                    let Some(ref over) = ev.over else {
                        return;
                    };
                    if let (Ok(from), Ok(to)) =
                        (ev.active.id.parse::<usize>(), over.id.parse::<usize>())
                        && from != to
                    {
                        emit_mv_end(s, from, to, tx);
                    }
                })
                .open(cx),
        )
    } else {
        None
    };

    let shared_sortable: Option<SortableContext> = if let Some(ref dnd) = dnd_handle
        && count <= 128
    {
        let ids: Vec<String> = (0..count).map(|i| i.to_string()).collect();
        Some(
            dnd.sortable(ids)
                .strategy(SortingStrategy::VerticalList)
                .fallback_item_size(item_h),
        )
    } else {
        None
    };
    let drag_hash = dnd_handle.as_ref().map_or(0, DndHandle::state_version_hash);
    let dnd_active = dnd_handle.as_ref().is_some_and(DndHandle::is_dragging);

    let render_item_el = {
        let rk_fn = Rc::clone(&cfg.row_key);
        let ir_fn = Rc::clone(&cfg.item_render);
        let lkey = cfg.key.clone();
        let srk = cfg.scroll_req_key;
        let theme_snap = theme.clone();
        let theme_rc = Rc::clone(cx.theme_rc());
        let locale_rc = Rc::clone(cx.locale_rc());
        let store_snap = store.clone();
        let host_snap = Rc::clone(cx.host());
        let scope_snap = scope.to_owned();
        let parts_snap = cfg.parts.clone();
        let bottom_req = cfg.nonvirt_bottom_req;
        let dnd_item_handle = dnd_handle.clone();
        let shared_sort = shared_sortable.clone();
        move |display_idx: usize, orig_idx: usize, row_cx_override: Option<&UiCtx>| -> El {
            let row_id = rk_fn(orig_idx);
            let row_key_str = format!("{lkey}/item-{row_id}");
            let owned_cx;
            let item_cx = match row_cx_override {
                Some(c) => c,
                None => {
                    owned_cx = make_row_ctx(
                        &theme_rc,
                        &locale_rc,
                        &store_snap,
                        &host_snap,
                        &scope_snap,
                        &format!("item-{row_id}"),
                    );
                    &owned_cx
                }
            };
            let s_item = dnd_item_handle.as_ref().map(|dnd| {
                let ctx = match &shared_sort {
                    Some(sc) => sc.clone(),
                    None => {
                        let start = display_idx.saturating_sub(32);
                        let end = (display_idx + 33).min(count);
                        let win_ids: Vec<String> = (start..end).map(|i| i.to_string()).collect();
                        dnd.sortable(win_ids)
                            .strategy(SortingStrategy::VerticalList)
                            .fallback_item_size(item_h)
                    }
                };
                ctx.item(&display_idx.to_string())
                    .drag_style(SortableDragStyle::Lift)
            });

            let inner = ir_fn(orig_idx, item_cx);
            let mut item_el = if let Some(ref si) = s_item
                && drag_handle
            {
                let handle = build_drag_handle(
                    item_cx,
                    format!("{lkey}/drag-h-{row_id}"),
                    &theme_snap,
                    si,
                );
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(handle)
                    .child(el().grow(1.0).min_w(0.0).child(si.wrap_content(inner)))
            } else if let Some(ref si) = s_item {
                col()
                    .w_full()
                    .child(si.wrap_content(el().w_full().child(inner.selectable(false))))
            } else {
                col().w_full().child(inner)
            };
            item_el = item_el.key(row_key_str.clone()).px(pad_x).pt(pad_y).pb(pb_item);
            if let Some(sw) = scroll_width {
                item_el = item_el.min_w(sw);
            }
            if row_hoverable && !dnd_active {
                item_el = item_el.hover_fill(hover_bg);
            }
            if split_rows {
                item_el = item_el.border_sides([0.0, 0.0, 1.0, 0.0], split_col);
            }
            if let Some((ref target_k, offset, seq, vp_h)) = bottom_req
                && row_id.as_ref() == target_k.as_str()
            {
                let st_b = store_snap.clone();
                let sc_b = scope_snap.clone();
                let srk_b = srk.clone();
                let el_key_b = row_key_str.clone();
                item_el = item_el.child(
                    el().key(format!("{lkey}/scroll-cmd-b-{seq}"))
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .on_layout_any(move |rect, tx| {
                            if claim_scroll_seq(&st_b, &sc_b, &srk_b, seq) {
                                tx.scroll_key_to(&el_key_b, (vp_h - rect[3] - offset).max(0.0));
                            } else {
                                tx.live_only();
                            }
                        }),
                );
            }
            if let Some(ref si) = s_item {
                item_el = if drag_handle {
                    si.attach_node(item_el, &theme_snap)
                } else {
                    si.attach_draggable_node(item_el, &theme_snap)
                };
            }
            parts_snap.apply_part(ListyPart::Item, item_el, &theme_snap)
        }
    };

    let render_group_hdr_el = {
        let lkey = cfg.key.clone();
        let theme_snap = theme.clone();
        let theme_rc = Rc::clone(cx.theme_rc());
        let locale_rc = Rc::clone(cx.locale_rc());
        let store_snap = store.clone();
        let host_snap = Rc::clone(cx.host());
        let scope_snap = scope.to_owned();
        let parts_snap = cfg.parts;
        move |grp: &ListyGroupSpec,
              group_key: &str,
              item_indices: &[usize],
              hdr_cx_override: Option<&UiCtx>| -> El {
            let owned_cx;
            let hdr_cx = match hdr_cx_override {
                Some(c) => c,
                None => {
                    owned_cx = make_row_ctx(
                        &theme_rc,
                        &locale_rc,
                        &store_snap,
                        &host_snap,
                        &scope_snap,
                        &format!("grp-{group_key}"),
                    );
                    &owned_cx
                }
            };
            let title_el = (grp.title_fn)(group_key, item_indices, hdr_cx);
            let mut gh = row()
                .key(format!("{lkey}/grp-{group_key}"))
                .w_full()
                .px(pad_x)
                .py(group_pad_y)
                .center_y()
                .fill(group_fill)
                .child(title_el);
            if let Some(sw) = scroll_width {
                gh = gh.min_w(sw);
            }
            if sticky_groups {
                gh = gh.sticky_top(0.0);
            }
            parts_snap.apply_part(ListyPart::GroupHeader, gh, &theme_snap)
        }
    };

    let mut rows_col = col().key(format!("{}/rows", cfg.key)).w_full();
    if let Some(sw) = scroll_width {
        rows_col = rows_col.min_w(sw);
    }

    if cfg.is_virtual {
        let version_hash = compute_virtual_version(
            cfg.user_version,
            count,
            cx,
            pad_x,
            pad_y,
            cfg.row_hoverable,
            cfg.split,
            cfg.sticky,
            cfg.draggable,
            cfg.drag_handle,
            cfg.scroll_width,
            cfg.custom_order.as_deref(),
            drag_hash,
        );
        if let Some(ref grp) = cfg.group {
            let segments =
                build_group_segments(cfg.custom_order.as_deref(), count, grp.key_fn.as_ref());
            let (flat_rows, header_indices) = flatten_grouped_rows(segments);
            let flat_rc = Rc::new(flat_rows);
            let flat_k = Rc::clone(&flat_rc);
            let flat_b = Rc::clone(&flat_rc);
            let flat_e = Rc::clone(&flat_rc);
            let rk_virt = Rc::clone(&cfg.row_key);
            let lkey_virt = cfg.key;
            let grp_virt = grp.clone();

            rows_col = rows_col
                .growth(GrowthSpec::default())
                .virtual_rows_erased(
                    flat_rc.len(),
                    item_h,
                    move |_, i| match flat_k.get(i) {
                        Some(FlatListyRow::GroupHeader { group_key, .. }) => {
                            Cow::Owned(format!("{lkey_virt}/grp-{group_key}"))
                        }
                        Some(FlatListyRow::Item { orig_idx, .. }) => {
                            let rk = rk_virt(*orig_idx);
                            Cow::Owned(format!("{lkey_virt}/item-{rk}"))
                        }
                        None => Cow::Owned(format!("{lkey_virt}/empty-{i}")),
                    },
                    move |_, i| match flat_b.get(i) {
                        Some(FlatListyRow::GroupHeader {
                            group_key,
                            item_indices,
                        }) => render_group_hdr_el(&grp_virt, group_key, item_indices, None),
                        Some(FlatListyRow::Item {
                            display_idx,
                            orig_idx,
                        }) => render_item_el(*display_idx, *orig_idx, None),
                        None => el(),
                    },
                )
                .virtual_row_estimates_erased(move |_, i| match flat_e.get(i) {
                    Some(FlatListyRow::GroupHeader { .. }) => Some(group_hdr_h),
                    _ => Some(item_h),
                })
                .virtual_rows_version(version_hash)
                .virtual_row_estimates_version(version_hash);
            if cfg.sticky && !header_indices.is_empty() {
                rows_col = rows_col.virtual_sticky_headers(header_indices);
            }
        } else {
            let rk_virt = Rc::clone(&cfg.row_key);
            let lkey_virt = cfg.key;
            let order_k = cfg.custom_order.clone();
            let order_b = cfg.custom_order;
            rows_col = rows_col
                .growth(GrowthSpec::default())
                .virtual_rows_erased(
                    count,
                    item_h,
                    move |_, i| {
                        let orig = order_k.as_ref().and_then(|o| o.get(i).copied()).unwrap_or(i);
                        let rk = rk_virt(orig);
                        Cow::Owned(format!("{lkey_virt}/item-{rk}"))
                    },
                    move |_, i| {
                        let orig = order_b.as_ref().and_then(|o| o.get(i).copied()).unwrap_or(i);
                        render_item_el(i, orig, None)
                    },
                )
                .virtual_rows_version(version_hash);
        }
        return rows_col;
    }

    if let Some(ref grp) = cfg.group {
        let segments =
            build_group_segments(cfg.custom_order.as_deref(), count, grp.key_fn.as_ref());
        for (group_key, pairs) in segments {
            let item_indices: Vec<usize> = pairs.iter().map(|&(_, o)| o).collect();
            let hdr_el = render_group_hdr_el(grp, &group_key, &item_indices, Some(cx));
            let mut section = col()
                .key(format!("{}/sec-{group_key}", cfg.key))
                .w_full()
                .child(hdr_el);
            for (display_idx, orig_idx) in pairs {
                section = section.child(render_item_el(display_idx, orig_idx, Some(cx)));
            }
            rows_col = rows_col.child(section);
        }
    } else {
        for display_idx in 0..count {
            let orig_idx = cfg
                .custom_order
                .as_ref()
                .and_then(|o| o.get(display_idx).copied())
                .unwrap_or(display_idx);
            rows_col = rows_col.child(render_item_el(display_idx, orig_idx, Some(cx)));
        }
    }
    rows_col
}
