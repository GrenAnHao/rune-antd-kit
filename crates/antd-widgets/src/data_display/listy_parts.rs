//! Shared types, grouping/flattening helpers, imperative scroll-target definitions,
//! scroll wiring, and drag-sorting gesture primitives for [`super::Listy`] (`Data Display`).

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{El, ScrollPos, StateAccess, Tx, el, text};

pub use antd_primitives::dnd::array_move;
use antd_primitives::dnd::SortableItem;

use crate::context::UiCtx;
use crate::icons::{AntIcon, HOLDER_ICON};
use crate::store::WidgetStore;
use crate::theme::AntTheme;

/// Semantic sub-parts of [`super::Listy`] customizable via `PartModifiers<ListyPart>`.
///
/// Mirrors official Ant Design v6 `Listy` semantic slots (`root`, `item`, `groupHeader`)
/// alongside optional outer chrome (`header`, `body`, `footer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListyPart {
    Root,
    Item,
    GroupHeader,
    Header,
    Body,
    Footer,
}

/// Alignment mode for imperative/declarative [`super::Listy`] scrolling (`'top' | 'bottom' | 'auto'`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListyScrollAlign {
    #[default]
    Auto,
    Top,
    Bottom,
}

/// Target specification matching Ant Design `ListyScrollToConfig`.
#[derive(Clone, Debug, PartialEq)]
pub enum ListyScrollTo {
    /// Scroll vertically to a pixel `scrollTop` offset.
    Offset(f32),
    /// Scroll to an absolute `(left, top)` pixel position.
    Position { top: Option<f32>, left: Option<f32> },
    /// Scroll to the item whose `rowKey` matches `key`.
    Key {
        key: String,
        align: ListyScrollAlign,
        offset: f32,
    },
    /// Scroll to the group header whose group key matches `group_key`.
    GroupKey {
        group_key: String,
        align: ListyScrollAlign,
        offset: f32,
    },
}

impl ListyScrollTo {
    /// Creates a pixel `scrollTop` offset target.
    pub fn offset(y: f32) -> Self {
        Self::Offset(y)
    }

    /// Creates an absolute `{ top, left }` pixel scroll target.
    pub fn position(top: Option<f32>, left: Option<f32>) -> Self {
        Self::Position { top, left }
    }

    /// Creates a row-key scroll target (`{ key, align, offset }`).
    pub fn key(key: impl Into<String>, align: ListyScrollAlign, offset: f32) -> Self {
        Self::Key {
            key: key.into(),
            align,
            offset,
        }
    }

    /// Creates a group-key scroll target (`{ groupKey, align, offset }`).
    pub fn group_key(group_key: impl Into<String>, align: ListyScrollAlign, offset: f32) -> Self {
        Self::GroupKey {
            group_key: group_key.into(),
            align,
            offset,
        }
    }
}

/// Reorder callback invoked on drag-sort commit `(state, from_idx, to_idx, tx)`.
pub type ListyReorderHandler = Rc<dyn Fn(StateAccess<'_>, usize, usize, &mut Tx)>;

/// Native scroll listener matching Ant Design `Listy.onScroll`.
pub type ListyScrollHandler = Rc<dyn Fn(ScrollPos)>;

/// Group title renderer callback for [`ListyGroupSpec`].
pub type ListyGroupTitleFn = Rc<dyn Fn(&str, &[usize], &UiCtx) -> El>;

/// Group specification for [`super::Listy`] (`group.key` and `group.title`).
#[derive(Clone)]
pub struct ListyGroupSpec {
    pub key_fn: Rc<dyn Fn(usize) -> String>,
    pub title_fn: ListyGroupTitleFn,
}

impl ListyGroupSpec {
    /// Creates a group spec matching official `(groupKey, items) => ReactNode`.
    pub fn new(
        key_fn: impl Fn(usize) -> String + 'static,
        title_fn: impl Fn(&str, &[usize], &UiCtx) -> El + 'static,
    ) -> Self {
        Self {
            key_fn: Rc::new(key_fn),
            title_fn: Rc::new(title_fn),
        }
    }

    /// Creates a text-based group spec rendering Ant Design's default group header typography.
    pub fn text(
        key_fn: impl Fn(usize) -> String + 'static,
        title_text_fn: impl Fn(&str) -> String + 'static,
    ) -> Self {
        Self::new(key_fn, move |gk, _, cx| {
            let theme = cx.theme();
            text(title_text_fn(gk))
                .font(theme.font_strong())
                .color(theme.color_text_tertiary)
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListyOrderState {
    pub(crate) len: usize,
    pub(crate) order: Vec<usize>,
}

impl ListyOrderState {
    pub(crate) fn effective(&self, len: usize) -> Vec<usize> {
        if self.len == len && self.order.len() == len {
            self.order.clone()
        } else {
            (0..len).collect()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ListyScrollState {
    pub(crate) scroll_y: f32,
    pub(crate) max_y: f32,
    pub(crate) viewport_h: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListyScrollReqState {
    pub(crate) last_seq: Option<u64>,
}

#[derive(Clone)]
pub(crate) enum FlatListyRow {
    GroupHeader {
        group_key: String,
        item_indices: Rc<[usize]>,
    },
    Item {
        display_idx: usize,
        orig_idx: usize,
    },
}

pub(crate) type GroupSegments = Vec<(String, Vec<(usize, usize)>)>;

/// Collects items into groups in order of first appearance, matching `@rc-component/listy`'s
/// `useGroupSegments` (non-adjacent items sharing the same group key merge into the same group).
pub(crate) fn build_group_segments(
    order: Option<&[usize]>,
    count: usize,
    key_fn: &dyn Fn(usize) -> String,
) -> GroupSegments {
    let mut segments: GroupSegments = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for display_idx in 0..count {
        let orig_idx = order
            .and_then(|o| o.get(display_idx).copied())
            .unwrap_or(display_idx);
        let gkey = key_fn(orig_idx);
        if let Some(&seg_idx) = by_key.get(&gkey) {
            segments[seg_idx].1.push((display_idx, orig_idx));
        } else {
            let seg_idx = segments.len();
            by_key.insert(gkey.clone(), seg_idx);
            segments.push((gkey, vec![(display_idx, orig_idx)]));
        }
    }
    segments
}

/// Flattens grouped segments into virtual rows (`GroupHeader` + `Item`) and returns the sorted
/// header row indices for `El::virtual_sticky_headers` (matching `@rc-component/listy`'s
/// `useFlattenRows`).
pub(crate) fn flatten_grouped_rows(segments: GroupSegments) -> (Vec<FlatListyRow>, Vec<usize>) {
    let total_items: usize = segments.iter().map(|(_, items)| items.len()).sum();
    let mut flat = Vec::with_capacity(segments.len() + total_items);
    let mut header_indices = Vec::with_capacity(segments.len());
    for (group_key, pairs) in segments {
        header_indices.push(flat.len());
        let item_indices: Rc<[usize]> =
            Rc::from(pairs.iter().map(|&(_, orig)| orig).collect::<Vec<_>>());
        flat.push(FlatListyRow::GroupHeader {
            group_key,
            item_indices,
        });
        for (display_idx, orig_idx) in pairs {
            flat.push(FlatListyRow::Item {
                display_idx,
                orig_idx,
            });
        }
    }
    (flat, header_indices)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_virtual_version(
    user_version: Option<u64>,
    count: usize,
    cx: &UiCtx,
    pad_x: f32,
    pad_y: f32,
    row_hoverable: bool,
    split: bool,
    sticky: bool,
    draggable: bool,
    drag_handle: bool,
    scroll_width: Option<f32>,
    custom_order: Option<&[usize]>,
    drag_hash: u64,
) -> u64 {
    let theme = cx.theme();
    let mut vh = DefaultHasher::new();
    user_version.hash(&mut vh);
    count.hash(&mut vh);
    theme.dark.hash(&mut vh);
    format!("{:?}", theme.density).hash(&mut vh);
    [
        theme.primary.base.r.to_bits(),
        theme.primary.base.g.to_bits(),
        theme.primary.base.b.to_bits(),
        theme.primary.base.a.to_bits(),
    ]
    .hash(&mut vh);
    cx.locale().lang_tag().hash(&mut vh);
    pad_x.to_bits().hash(&mut vh);
    pad_y.to_bits().hash(&mut vh);
    row_hoverable.hash(&mut vh);
    split.hash(&mut vh);
    sticky.hash(&mut vh);
    draggable.hash(&mut vh);
    drag_handle.hash(&mut vh);
    scroll_width.map(f32::to_bits).hash(&mut vh);
    custom_order.hash(&mut vh);
    drag_hash.hash(&mut vh);
    vh.finish()
}

pub(crate) fn claim_scroll_seq(
    store: &WidgetStore,
    scope: &str,
    scroll_req_key: &str,
    seq: u64,
) -> bool {
    let mut changed = false;
    store.update::<ListyScrollReqState>(scope, scroll_req_key, ListyScrollReqState::default, |st| {
        if st.last_seq != Some(seq) {
            st.last_seq = Some(seq);
            changed = true;
        }
    });
    changed
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_viewport_scroll_to(
    mut vp: El,
    target: ListyScrollTo,
    seq: u64,
    store: &WidgetStore,
    scope: &str,
    list_key: &str,
    vp_key: &str,
    scroll_key: &str,
    scroll_req_key: &str,
    sticky_active: bool,
    group_hdr_h: f32,
    item_h: f32,
    fallback_vp_h: f32,
) -> El {
    if let ListyScrollTo::Key {
        align: ListyScrollAlign::Auto,
        offset,
        ..
    }
    | ListyScrollTo::GroupKey {
        align: ListyScrollAlign::Auto,
        offset,
        ..
    } = &target
        && *offset > 0.0
    {
        vp = vp.scroll_margin(*offset);
    }
    let st_req = store.clone();
    let sc_req = scope.to_owned();
    let lkey = list_key.to_owned();
    let vpk = vp_key.to_owned();
    let sk_req = scroll_key.to_owned();
    let srk = scroll_req_key.to_owned();
    vp.child(
        el().key(format!("{list_key}/scroll-cmd-{seq}"))
            .pin(Some(0.0), Some(0.0), None, None)
            .size(0.0, 0.0)
            .on_layout_any(move |_, tx| {
                if !claim_scroll_seq(&st_req, &sc_req, &srk, seq) {
                    tx.live_only();
                    return;
                }
                let vp_h = st_req
                    .get::<ListyScrollState>(&sc_req, &sk_req)
                    .map(|s| s.viewport_h)
                    .filter(|&h| h > 0.0)
                    .unwrap_or(fallback_vp_h);
                match &target {
                    ListyScrollTo::Offset(y) => tx.scroll_to_y(&vpk, y.max(0.0)),
                    ListyScrollTo::Position { top, left } => match (*left, *top) {
                        (Some(x), Some(y)) => tx.scroll_to_instant(&vpk, x.max(0.0), y.max(0.0)),
                        (None, Some(y)) => tx.scroll_to_y(&vpk, y.max(0.0)),
                        (Some(x), None) => tx.scroll_to_x(&vpk, x.max(0.0)),
                        (None, None) => {}
                    },
                    ListyScrollTo::Key { key, align, offset } => {
                        let el_key = format!("{lkey}/item-{key}");
                        match align {
                            ListyScrollAlign::Top => {
                                let sticky_pad = if sticky_active { group_hdr_h } else { 0.0 };
                                tx.scroll_key_to(el_key, sticky_pad + *offset);
                            }
                            ListyScrollAlign::Bottom => {
                                tx.scroll_key_to(el_key, (vp_h - item_h - *offset).max(0.0));
                            }
                            ListyScrollAlign::Auto => {
                                tx.scroll_into_view_in(&vpk, el_key);
                            }
                        }
                    }
                    ListyScrollTo::GroupKey {
                        group_key,
                        align,
                        offset,
                    } => {
                        let el_key = format!("{lkey}/grp-{group_key}");
                        match align {
                            ListyScrollAlign::Top => tx.scroll_key_to(el_key, *offset),
                            ListyScrollAlign::Bottom => {
                                tx.scroll_key_to(el_key, (vp_h - group_hdr_h - *offset).max(0.0));
                            }
                            ListyScrollAlign::Auto => {
                                tx.scroll_into_view_in(&vpk, el_key);
                            }
                        }
                    }
                }
            }),
    )
}

pub(crate) fn build_drag_handle(
    cx: &UiCtx,
    key: String,
    theme: &AntTheme,
    sortable_item: &SortableItem,
) -> El {
    let base = el()
        .key(key)
        .role("button")
        .label("Drag to reorder")
        .w(24.0)
        .h(24.0)
        .center()
        .radius(theme.border_radius_sm)
        .hover_fill(theme.color_fill_tertiary)
        .focusable(true)
        .keyboard_focus_only()
        .child(
            AntIcon::new(&HOLDER_ICON)
                .size(14.0)
                .color(theme.color_text)
                .build(cx),
        );
    sortable_item.attach_handle(base)
}
