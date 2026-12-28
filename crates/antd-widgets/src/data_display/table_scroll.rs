//! Coordinated Header / Body / Summary scroll-frame builder for [`super::Table`], matching
//! official `@rc-component/table` & `@rc-component/table/VirtualTable`:
//! Header and bottom Summary sit outside the vertical body scroller (`scroll-y` / `virtual-body`),
//! share `{key}/scroll-x` for horizontal lockstep, place standard horizontal bars in a bottom
//! `h-gutter` (`Always`), and align virtual/optional bars to the visible body viewport edge.

use std::rc::Rc;

use rune::{El, ScrollPos, ScrollSpec, col};

use crate::data_display::overlay_scrollbar::{
    self, OverlayScrollBarHandles, OverlayScrollBarStyle, ScrollBarConfig, ScrollBarVisibility,
};
use crate::data_display::table_column::TablePart;
use super::table_sticky::TableSticky;
use crate::primitives::PartModifiers;
use crate::store::WidgetStore;
use crate::theme::AntTheme;

pub(crate) struct PreparedTableScroll {
    pub visibility: ScrollBarVisibility,
    pub style: OverlayScrollBarStyle,
    pub allow_v: bool,
    pub allow_h: bool,
    pub gutter_h: bool,
    pub handles: Option<Rc<OverlayScrollBarHandles>>,
}

pub(crate) struct TableScrollFrameArgs<'a> {
    pub key: &'a str,
    pub theme: &'a AntTheme,
    pub show_header: bool,
    pub hdr_el: El,
    pub col_drag_overlay: Option<El>,
    pub top_summaries: Vec<El>,
    pub body_el: El,
    pub bottom_summaries: Vec<El>,
    pub summary_el: Option<El>,
    pub effective_scroll_x: Option<f32>,
    pub total_col_w: f32,
    pub scroll_y: Option<f32>,
    pub auto_height: bool,
    pub virtual_height: Option<f32>,
    pub is_empty: bool,
    pub sticky: Option<TableSticky>,
    pub pad_x: f32,
    pub pad_y: f32,
    pub parts: &'a PartModifiers<TablePart>,
    pub prepared: PreparedTableScroll,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_table_scroll_handles(
    key: &str,
    store: &WidgetStore,
    scope: &str,
    theme: &AntTheme,
    has_x: bool,
    scroll_y: Option<f32>,
    virtual_height: Option<f32>,
    is_empty: bool,
    show_scroll_bar: Option<ScrollBarVisibility>,
) -> PreparedTableScroll {
    let is_virtual = virtual_height.is_some();
    let visibility = show_scroll_bar.unwrap_or(if is_virtual {
        ScrollBarVisibility::Optional
    } else {
        ScrollBarVisibility::Always
    });
    let style = if is_virtual {
        OverlayScrollBarStyle::table_virtual(theme)
    } else {
        OverlayScrollBarStyle::table(theme)
    };
    let allow_v = !is_empty && (is_virtual || scroll_y.is_some());
    let allow_h = has_x;
    let gutter_h = allow_h && visibility == ScrollBarVisibility::Always;
    let with_bars = (allow_v || allow_h) && visibility != ScrollBarVisibility::Never;

    let handles = with_bars.then(|| {
        let h = overlay_scrollbar::get_or_init_handles(store, scope, &format!("{key}/sb"));
        h.configure(ScrollBarConfig {
            visibility,
            allow_v,
            allow_h,
            split_axes: true,
            gutter_h,
            insets: overlay_scrollbar::OverlayScrollBarInsets::ZERO,
            style,
        });
        h
    });

    PreparedTableScroll {
        visibility,
        style,
        allow_v,
        allow_h,
        gutter_h,
        handles,
    }
}

pub(crate) fn build_table_scroll_frame(args: TableScrollFrameArgs<'_>) -> El {
    let key = args.key;
    let theme = args.theme;
    let handles = args.prepared.handles;
    let allow_v = args.prepared.allow_v;
    let allow_h = args.prepared.allow_h;
    let gutter_h = args.prepared.gutter_h;
    let visibility = args.prepared.visibility;
    let style = args.prepared.style;

    let (body_node, v_vp_key) = if args.virtual_height.is_some() && !args.is_empty {
        (args.body_el, Some(format!("{key}/virtual-body")))
    } else if let Some(sy) = args.scroll_y
        && args.virtual_height.is_none()
    {
        let vp_y_key = format!("{key}/scroll-y");
        let mut sy_box = col()
            .key(vp_y_key.clone())
            .w_full()
            .min_h(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(args.body_el);
        sy_box = if args.auto_height {
            sy_box.max_h(sy)
        } else {
            sy_box.h(sy)
        };
        if let Some(ref h) = handles
            && allow_v
        {
            let hs = Rc::clone(h);
            let hl = Rc::clone(h);
            sy_box = sy_box
                .chain_scroll_offset(move |pos: ScrollPos| hs.sync_v(pos))
                .on_layout_any(move |r, tx| {
                    hl.set_body_rect(r);
                    tx.live_only();
                });
        }
        (sy_box, Some(vp_y_key))
    } else {
        (args.body_el, None)
    };

    let mut table_content = col().w_full().gap(0.0);
    if args.show_header {
        table_content = table_content.child(args.hdr_el);
    }
    if !args.top_summaries.is_empty() {
        table_content = table_content.children(args.top_summaries);
    }
    table_content = table_content.child(body_node);
    if !args.bottom_summaries.is_empty() {
        let mut sum_els = args.bottom_summaries;
        if let Some(st_cfg) = args.sticky {
            sum_els = sum_els
                .into_iter()
                .map(|e| e.sticky_bottom(st_cfg.offset_scroll))
                .collect();
        }
        table_content = table_content.children(sum_els);
    }
    if let Some(sum_el) = args.summary_el {
        table_content = table_content.child(args.parts.apply_part(
            TablePart::Summary,
            col()
                .w_full()
                .min_w(0.0)
                .px(args.pad_x)
                .py(args.pad_y)
                .fill(theme.color_fill_alter)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
                .child(sum_el),
            theme,
        ));
    }
    if let Some(overlay) = args.col_drag_overlay {
        table_content = table_content.child(overlay);
    }

    let (scroll_x_or_content, h_vp_key) = if args.effective_scroll_x.is_some() {
        let inner_box = col()
            .key(format!("{key}/scroll-inner"))
            .w_full()
            .child(table_content.w_full().min_w(args.total_col_w));
        let x_key = format!("{key}/scroll-x");
        let mut sx = col()
            .key(x_key.clone())
            .w_full()
            .min_h(0.0)
            .scroll_x()
            .child(inner_box);
        if let Some(ref h) = handles
            && allow_h
        {
            let hx = Rc::clone(h);
            sx = sx.chain_scroll_offset(move |pos: ScrollPos| hx.sync_h(pos));
        }
        (sx, Some(x_key))
    } else {
        (table_content, None)
    };

    let Some(h) = handles else {
        return scroll_x_or_content;
    };

    let h_layout = Rc::clone(&h);
    let h_hover = Rc::clone(&h);
    let mut area = col()
        .key(format!("{key}/scroll-area"))
        .w_full()
        .min_h(0.0)
        .on_layout_any(move |r, tx| {
            h_layout.set_area_rect(r);
            tx.live_only();
        })
        .on_hover_change_any(move |hovered: bool, tx| {
            tx.live_only();
            h_hover.set_area_hovered(hovered);
        })
        .child(scroll_x_or_content);

    if let Some(hx_key) = h_vp_key {
        let h_track = overlay_scrollbar::build_scrollbar_track(
            Rc::clone(&h),
            0,
            key,
            hx_key,
            visibility,
            style,
        );
        if gutter_h {
            let mut gutter = col()
                .key(format!("{key}/h-gutter"))
                .w_full()
                .h(0.0)
                .min_h(0.0)
                .live_height(&h.h_gutter_h)
                .child(h_track);
            if let Some(st_cfg) = args.sticky {
                gutter = gutter
                    .fill(theme.color_bg_container)
                    .sticky_bottom(st_cfg.offset_scroll);
            }
            area = area.child(gutter);
        } else {
            area = area.child(h_track);
        }
    }

    if let Some(vy_key) = v_vp_key
        && allow_v
    {
        area = area.child(overlay_scrollbar::build_scrollbar_track(
            h,
            1,
            key,
            vy_key,
            visibility,
            style,
        ));
    }

    area
}
