//! Ant Design v6 `Listy` (`Data Display`) — 1:1 parity with `@rc-component/listy` &
//! `.ref/ant-design/components/listy`: default non-virtual variable-height mode (`virtual_scroll = false`),
//! opt-in O(1) GPU virtualization (`virtual_rows_erased`), native sticky-push group headers
//! (`virtual_sticky_headers` / `sticky_top`), non-adjacent grouping, bidirectional `scroll_width`,
//! imperative & declarative `scrollTo`, `on_scroll` / `on_scroll_near_bottom` / `on_scroll_end`,
//! drag-sorting with Escape rollback, `Listy` component tokens, and `PartModifiers<ListyPart>`.

#[path = "listy_parts.rs"]
pub mod listy_parts;
#[path = "listy_render.rs"]
mod listy_render;
use super::overlay_scrollbar::{self, OverlayScrollBarStyle, ScrollBarConfig};
pub use super::overlay_scrollbar::ScrollBarVisibility;

pub use listy_parts::{
    ListyGroupSpec, ListyPart, ListyReorderHandler, ListyScrollAlign, ListyScrollHandler,
    ListyScrollTo, array_move,
};

use std::borrow::Cow;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use rune::{El, ScrollPos, ScrollSpec, StateAccess, Tx, col, el};

use listy_parts::{ListyOrderState, ListyScrollState, attach_viewport_scroll_to};
use listy_render::{ItemRenderFn, ListyRenderCfg, RowKeyFn, build_listy_rows};

use crate::context::UiCtx;
use crate::data_display::collapse_desc::Empty;
use crate::primitives::PartModifiers;
use crate::theme::AntTheme;

type ScrollEndAttacher = Box<dyn FnOnce(El) -> El>;

/// Ant Design v6 `Listy` high-performance list with non-virtual default mode, opt-in
/// virtualization (`virtual_scroll`), sticky group headers, horizontal `scroll_width`,
/// imperative `scrollTo`, drag-sorting, infinite scroll, and `PartModifiers<ListyPart>`.
pub struct Listy {
    key: String,
    count: usize,
    virtual_scroll: bool,
    height: Option<f32>,
    item_height: Option<f32>,
    scroll_width: Option<f32>,
    item_padding: Option<(f32, f32)>,
    bordered: bool,
    split: bool,
    row_hoverable: bool,
    show_scroll_bar: ScrollBarVisibility,
    sticky: bool,
    draggable: bool,
    drag_handle: bool,
    user_version: Option<u64>,
    header: Option<El>,
    footer: Option<El>,
    empty_text: Option<String>,
    group: Option<ListyGroupSpec>,
    on_reorder: Option<ListyReorderHandler>,
    on_scroll: Option<ListyScrollHandler>,
    on_scroll_end: Option<ScrollEndAttacher>,
    on_scroll_near_bottom: Option<ScrollEndAttacher>,
    scroll_to: Option<(ListyScrollTo, u64)>,
    row_key: RowKeyFn,
    item_render: ItemRenderFn,
    parts: PartModifiers<ListyPart>,
}

impl Listy {
    /// Creates a `Listy` backed by index callbacks `(row_key, item_render)`.
    ///
    /// Mirrors official Ant Design `Listy`: `virtual_scroll` defaults to `false` and `height`
    /// defaults to `None` (auto-height without internal scroll container).
    pub fn new(
        key: impl Into<String>,
        count: usize,
        row_key: impl Fn(usize) -> Cow<'static, str> + 'static,
        item_render: impl Fn(usize, &UiCtx) -> El + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            count,
            virtual_scroll: false,
            height: None,
            item_height: None,
            scroll_width: None,
            item_padding: None,
            bordered: false,
            split: true,
            row_hoverable: true,
            show_scroll_bar: ScrollBarVisibility::Optional,
            sticky: false,
            draggable: false,
            drag_handle: false,
            user_version: None,
            header: None,
            footer: None,
            empty_text: None,
            group: None,
            on_reorder: None,
            on_scroll: None,
            on_scroll_end: None,
            on_scroll_near_bottom: None,
            scroll_to: None,
            row_key: Rc::new(row_key),
            item_render: Rc::new(item_render),
            parts: PartModifiers::new(),
        }
    }

    /// Creates a `Listy` directly from a shared slice `Rc<[T]>`.
    pub fn from_items<T: 'static>(
        key: impl Into<String>,
        items: Rc<[T]>,
        row_key: impl Fn(&T, usize) -> Cow<'static, str> + 'static,
        item_render: impl Fn(&T, usize, &UiCtx) -> El + 'static,
    ) -> Self {
        let len = items.len();
        let items_k = Rc::clone(&items);
        let items_r = items;
        Self::new(
            key,
            len,
            move |idx| {
                items_k
                    .get(idx)
                    .map_or_else(|| Cow::Owned(format!("item-{idx}")), |it| row_key(it, idx))
            },
            move |idx, cx| {
                items_r
                    .get(idx)
                    .map_or_else(el, |it| item_render(it, idx, cx))
            },
        )
    }

    /// Enables virtualized row rendering when `height` is also configured (official default `false`).
    pub fn virtual_scroll(mut self, enabled: bool) -> Self {
        self.virtual_scroll = enabled;
        self
    }

    /// Sets the scroll container height (`height` prop; when `None`, renders full content without scrolling).
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(40.0));
        self
    }

    /// Overrides the estimated height per item used by virtual windowing (default derived from theme tokens: `47.0`).
    pub fn item_height(mut self, height: f32) -> Self {
        self.item_height = Some(height.max(16.0));
        self
    }

    /// Sets horizontal scroll content width (`Listy.scrollWidth`, `listy/demo/horizontal.tsx`).
    pub fn scroll_width(mut self, width: f32) -> Self {
        self.scroll_width = Some(width.max(120.0));
        self
    }

    /// Overrides default `.ant-listy-item` padding `(block, inline)` (default `12.0, 16.0`).
    pub fn item_padding(mut self, block: f32, inline: f32) -> Self {
        self.item_padding = Some((block.max(0.0), inline.max(0.0)));
        self
    }

    /// Toggles outer container border (default `false`).
    pub fn bordered(mut self, bordered: bool) -> Self {
        self.bordered = bordered;
        self
    }

    /// Toggles 1px `colorSplit` bottom dividers between items (default `true`).
    pub fn split(mut self, split: bool) -> Self {
        self.split = split;
        self
    }

    /// Enables row hover highlight (`colorFillTertiary` / `controlItemBgHover`, default `true`).
    pub fn row_hoverable(mut self, hoverable: bool) -> Self {
        self.row_hoverable = hoverable;
        self
    }

    /// Configures custom overlay vertical/horizontal scrollbar visibility (`Optional` default
    /// mirrors Ant Design `Listy` / `@rc-component/virtual-list`; accepts `bool` or
    /// [`ScrollBarVisibility`]).
    pub fn show_scroll_bar(mut self, show: impl Into<ScrollBarVisibility>) -> Self {
        self.show_scroll_bar = show.into();
        self
    }

    /// Sticks the active group header at the top of the scroll viewport (`listy/demo/group.tsx`).
    pub fn sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    /// Groups items by `key_fn` and renders headers via `title_fn(group_key, item_indices, cx)`.
    pub fn group(
        mut self,
        key_fn: impl Fn(usize) -> String + 'static,
        title_fn: impl Fn(&str, &[usize], &UiCtx) -> El + 'static,
    ) -> Self {
        self.group = Some(ListyGroupSpec::new(key_fn, title_fn));
        self
    }

    /// Groups items by `key_fn` with default text header formatting via `title_text_fn(group_key)`.
    pub fn group_text(
        mut self,
        key_fn: impl Fn(usize) -> String + 'static,
        title_text_fn: impl Fn(&str) -> String + 'static,
    ) -> Self {
        self.group = Some(ListyGroupSpec::text(key_fn, title_text_fn));
        self
    }

    /// Enables drag-and-drop row sorting with `Escape` rollback.
    pub fn draggable(mut self, draggable: bool) -> Self {
        self.draggable = draggable;
        self
    }

    /// Restricts drag initiation to a `HolderOutlined` drag handle at the start of each row.
    pub fn drag_handle(mut self, handle_only: bool) -> Self {
        self.drag_handle = handle_only;
        if handle_only {
            self.draggable = true;
        }
        self
    }

    /// Callback invoked on drag-sort commit `(state, from_idx, to_idx, tx)`.
    pub fn on_reorder<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, usize, &mut Tx) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(move |s: StateAccess<'_>, from, to, tx| {
            f(s.downcast::<S>(), from, to, tx);
        }));
        self
    }

    /// Invalidates cached virtual rows whenever `version` changes (e.g., controlled row edits).
    pub fn version(mut self, version: impl Hash) -> Self {
        let mut h = DefaultHasher::new();
        version.hash(&mut h);
        self.user_version = Some(h.finish());
        self
    }

    /// Attaches a scroll offset observer (`Listy.onScroll`).
    pub fn on_scroll(mut self, f: impl Fn(ScrollPos) + 'static) -> Self {
        self.on_scroll = Some(Rc::new(f));
        self
    }

    /// Fires once each time scrolling reaches the bottom of the viewport.
    pub fn on_scroll_end<S: 'static>(mut self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_scroll_end = Some(Box::new(move |el_in: El| {
            el_in.on_at_bottom_if::<S>(move |s, at| {
                if at {
                    f(s);
                    true
                } else {
                    false
                }
            })
        }));
        self
    }

    /// Fires when remaining scroll tail gap drops to `<= margin` points (`listy/demo/infinite.tsx`).
    pub fn on_scroll_near_bottom<S: 'static>(
        mut self,
        margin: f32,
        f: impl Fn(&mut S) + 'static,
    ) -> Self {
        let m = margin.max(0.0);
        self.on_scroll_near_bottom = Some(Box::new(move |el_in: El| {
            el_in.on_scroll_tail_gap_if::<S>(m, move |s, far| {
                if !far {
                    f(s);
                    true
                } else {
                    false
                }
            })
        }));
        self
    }

    /// Declaratively executes `target` once per monotonically increasing `seq` (`ListyRef.scrollTo`).
    pub fn scroll_to(mut self, target: ListyScrollTo, seq: u64) -> Self {
        self.scroll_to = Some((target, seq));
        self
    }

    /// Imperatively scrolls `list_key` to vertical pixel offset `y` inside an event handler.
    pub fn scroll_to_offset_tx(tx: &mut Tx, list_key: &str, y: f32) {
        tx.scroll_to_y(list_key, y.max(0.0));
    }

    /// Imperatively scrolls `list_key` to item `item_key` inside an event handler.
    ///
    /// Note: pass the viewport element key when `Listy` uses a `header`/`footer` shell, or use
    /// declarative `.scroll_to(...)` for exact `Bottom` offset alignment and shell viewports.
    pub fn scroll_to_item_tx(
        tx: &mut Tx,
        list_key: &str,
        item_key: &str,
        align: ListyScrollAlign,
        offset: f32,
    ) {
        let el_key = format!("{list_key}/item-{item_key}");
        match align {
            ListyScrollAlign::Top => tx.scroll_key_to(el_key, offset),
            ListyScrollAlign::Auto | ListyScrollAlign::Bottom => {
                tx.scroll_into_view_in(list_key, el_key);
            }
        }
    }

    /// Imperatively scrolls `list_key` to group header `group_key` inside an event handler.
    ///
    /// Note: pass the viewport element key when `Listy` uses a `header`/`footer` shell, or use
    /// declarative `.scroll_to(...)` for exact `Bottom` offset alignment and shell viewports.
    pub fn scroll_to_group_tx(
        tx: &mut Tx,
        list_key: &str,
        group_key: &str,
        align: ListyScrollAlign,
        offset: f32,
    ) {
        let el_key = format!("{list_key}/grp-{group_key}");
        match align {
            ListyScrollAlign::Top => tx.scroll_key_to(el_key, offset),
            ListyScrollAlign::Auto | ListyScrollAlign::Bottom => {
                tx.scroll_into_view_in(list_key, el_key);
            }
        }
    }

    /// Optional header banner above the list viewport.
    pub fn header(mut self, hdr: El) -> Self {
        self.header = Some(hdr);
        self
    }

    /// Optional footer banner below the list viewport.
    pub fn footer(mut self, ftr: El) -> Self {
        self.footer = Some(ftr);
        self
    }

    /// Overrides the empty-state description shown when `count == 0`.
    pub fn empty_text(mut self, text: impl Into<String>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    /// Merges semantic sub-part modifiers (`ListyPart`).
    pub fn parts(mut self, parts: PartModifiers<ListyPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Modifies a specific [`ListyPart`] element.
    pub fn map_part(mut self, part: ListyPart, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_part(part, f);
        self
    }

    /// Modifies the root element of [`Listy`].
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let scope = cx.scope();

        let (pad_y, pad_x) = self.item_padding.unwrap_or((
            theme.components.listy_item_padding_block,
            theme.components.listy_item_padding_inline,
        ));
        let group_pad_y = theme.padding_xs;
        let group_hdr_h = theme.line_height_base + group_pad_y * 2.0;
        let default_item_h =
            theme.line_height_base + pad_y * 2.0 + if self.split { 1.0 } else { 0.0 };
        let item_h = self.item_height.unwrap_or(default_item_h);

        let order_key = format!("{}/order", self.key);
        let scroll_key = format!("{}/scroll", self.key);
        let scroll_req_key = format!("{}/scroll-req", self.key);
        let has_shell = self.header.is_some() || self.footer.is_some();
        let vp_key = if has_shell {
            format!("{}/viewport", self.key)
        } else {
            self.key.clone()
        };

        let controlled_reorder = self.on_reorder.is_some();
        let custom_order: Option<Vec<usize>> = if self.draggable && !controlled_reorder {
            Some(
                store
                    .get::<ListyOrderState>(scope, &order_key)
                    .map_or_else(|| (0..self.count).collect(), |st| st.effective(self.count)),
            )
        } else {
            None
        };

        let is_virtual = self.virtual_scroll && self.height.is_some();
        let allow_v = self.height.is_some();
        let allow_h = self.scroll_width.is_some();
        let scrollable = allow_v || allow_h;
        let sb_vis = self.show_scroll_bar;
        let with_bars = scrollable && sb_vis != ScrollBarVisibility::Never;
        let height_on_root = !has_shell && with_bars && self.height.is_some();

        let mut vp = col().key(vp_key.clone()).w_full().min_h(0.0);
        if let Some(h) = self.height {
            vp = if height_on_root {
                if is_virtual { vp.grow(1.0) } else { vp.max_h(h).shrink() }
            } else if is_virtual {
                vp.h(h)
            } else {
                vp.max_h(h)
            };
            vp = if self.scroll_width.is_some() {
                vp.scroll(ScrollSpec { stick_bottom: false }).scroll_xy()
            } else {
                vp.scroll(ScrollSpec { stick_bottom: false })
            };
        } else if self.scroll_width.is_some() {
            vp = vp.scroll_x();
        }
        if !has_shell && !with_bars {
            vp = vp.selection_group(true);
        }

        let nonvirt_bottom_req = if !is_virtual
            && let Some((
                ListyScrollTo::Key {
                    key: ref tk,
                    align: ListyScrollAlign::Bottom,
                    offset,
                },
                seq,
            )) = self.scroll_to
            && let Some(vp_h) = self.height
        {
            Some((tk.clone(), offset, seq, vp_h))
        } else {
            None
        };

        let has_group = self.group.is_some();
        let sticky_active = self.sticky && has_group;
        let sb_handles = with_bars.then(|| {
            let h = overlay_scrollbar::get_or_init_handles(store, scope, &format!("{}/sb", self.key));
            h.configure(ScrollBarConfig {
                visibility: sb_vis,
                allow_v,
                allow_h,
                split_axes: false,
                gutter_h: false,
                insets: overlay_scrollbar::OverlayScrollBarInsets::ZERO,
                style: OverlayScrollBarStyle::listy(theme),
            });
            h
        });
        if scrollable {
            let (st_sc, sc_sc, sk_sc) = (store.clone(), scope.to_owned(), scroll_key.clone());
            let sb_sync = sb_handles.clone();
            let user_scroll = self.on_scroll;
            vp = vp.chain_scroll_offset(move |pos: ScrollPos| {
                st_sc.set(
                    &sc_sc,
                    &sk_sc,
                    ListyScrollState {
                        scroll_y: pos.offset[1],
                        max_y: pos.max[1],
                        viewport_h: pos.viewport[1],
                    },
                );
                if let Some(ref sb) = sb_sync {
                    sb.sync(pos);
                }
                if let Some(ref cb) = user_scroll {
                    cb(pos);
                }
            });
            if let Some(attacher) = self.on_scroll_near_bottom {
                vp = attacher(vp);
            }
            if let Some(attacher) = self.on_scroll_end {
                vp = attacher(vp);
            }
            // Insert sentinel before `rows_col` so `virtual_rows` growth stack remains last child of `vp`.
            if nonvirt_bottom_req.is_none()
                && let Some((target, seq)) = self.scroll_to
            {
                vp = attach_viewport_scroll_to(
                    vp,
                    target,
                    seq,
                    store,
                    scope,
                    &self.key,
                    &vp_key,
                    &scroll_key,
                    &scroll_req_key,
                    sticky_active,
                    group_hdr_h,
                    item_h,
                    self.height.unwrap_or(0.0),
                );
            }
        }

        if self.count == 0 {
            let mut empty = Empty::for_component("Listy").simple(true);
            if let Some(desc) = self.empty_text {
                empty = empty.description(desc);
            }
            vp = vp.center().child(empty.build(cx));
        } else {
            let rows_col = build_listy_rows(
                cx,
                ListyRenderCfg {
                    key: self.key.clone(),
                    count: self.count,
                    is_virtual,
                    item_h,
                    group_hdr_h,
                    pad_x,
                    pad_y,
                    group_pad_y,
                    scroll_width: self.scroll_width,
                    row_hoverable: self.row_hoverable,
                    split: self.split,
                    sticky: self.sticky,
                    draggable: self.draggable,
                    drag_handle: self.drag_handle,
                    user_version: self.user_version,
                    group: self.group,
                    on_reorder: self.on_reorder,
                    row_key: self.row_key,
                    item_render: self.item_render,
                    parts: self.parts.clone(),
                    nonvirt_bottom_req: nonvirt_bottom_req.clone(),
                    custom_order,
                    order_key,
                    scroll_req_key: scroll_req_key.clone(),
                },
            );
            vp = vp.child(rows_col);
        }

        let vp = self.parts.apply_part(ListyPart::Body, vp, theme);
        let body = if let Some(handles) = sb_handles {
            let style = OverlayScrollBarStyle::listy(theme);
            let h_hov = Rc::clone(&handles);
            let mut area = col()
                .key(format!("{}/scroll-area", self.key))
                .w_full()
                .min_h(0.0)
                .on_hover_change_any(move |hovered: bool, tx: &mut rune::Tx| {
                    tx.live_only();
                    h_hov.set_area_hovered(hovered);
                });
            if height_on_root {
                area = if is_virtual { area.grow(1.0) } else { area.shrink() };
            }
            area = area.child(vp);
            if allow_v {
                area = area.child(overlay_scrollbar::build_scrollbar_track(
                    Rc::clone(&handles),
                    1,
                    &self.key,
                    vp_key.clone(),
                    sb_vis,
                    style,
                ));
            }
            if allow_h {
                area = area.child(overlay_scrollbar::build_scrollbar_track(
                    handles,
                    0,
                    &self.key,
                    vp_key,
                    sb_vis,
                    style,
                ));
            }
            area
        } else {
            vp
        };

        if !has_shell {
            let mut out = if with_bars {
                let mut root = col()
                    .key(format!("{}/root", self.key))
                    .w_full()
                    .min_h(0.0)
                    .selection_group(true);
                if let Some(h) = self.height {
                    root = if is_virtual { root.h(h) } else { root.max_h(h) };
                }
                root.child(body)
            } else {
                body
            };
            if self.bordered {
                out = out
                    .fill(theme.color_bg_container)
                    .radius(theme.border_radius_lg)
                    .clip_rounded(theme.border_radius_lg)
                    .border(1.0, theme.color_border_secondary)
                    .border_layout();
            }
            let out = self.parts.apply_part(ListyPart::Root, out, theme);
            return self.parts.apply_root(out, theme);
        }

        let mut shell = col()
            .key(self.key)
            .w_full()
            .selection_group(true)
            .fill(theme.color_bg_container);
        if self.bordered {
            shell = shell
                .radius(theme.border_radius_lg)
                .clip_rounded(theme.border_radius_lg)
                .border(1.0, theme.color_border_secondary)
                .border_layout();
        }
        if let Some(hdr) = self.header {
            let hdr_el = self.parts.apply_part(
                ListyPart::Header,
                el().w_full()
                    .px(pad_x)
                    .py(10.0)
                    .fill(theme.color_fill_alter)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
                    .child(hdr),
                theme,
            );
            shell = shell.child(hdr_el);
        }
        shell = shell.child(body);
        if let Some(ftr) = self.footer {
            let ftr_el = self.parts.apply_part(
                ListyPart::Footer,
                el().w_full()
                    .px(pad_x)
                    .py(8.0)
                    .fill(theme.color_fill_alter)
                    .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
                    .child(ftr),
                theme,
            );
            shell = shell.child(ftr_el);
        }
        let shell = self.parts.apply_part(ListyPart::Root, shell, theme);
        self.parts.apply_root(shell, theme)
    }
}
