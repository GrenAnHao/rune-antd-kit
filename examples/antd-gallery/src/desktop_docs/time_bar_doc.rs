//! Interactive Desktop Showcase for `TimeBar` (`desktop-time-bar`).

use antd_rune::desktop::{TimeBar, TimeHotspot};
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn doc_time_bar(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    let hotspots = vec![
        TimeHotspot::new("deploy-ok", 10 * 3_600_000 + 900_000, 10 * 3_600_000 + 2_700_000, Color::srgb(0x52C41A))
            .label(if is_zh { "灰度发布" } else { "Canary OK" }),
        TimeHotspot::new("alert-cpu", 11 * 3_600_000, 12 * 3_600_000, Color::srgb(0xFF4D4F))
            .label(if is_zh { "CPU 峰值" } else { "CPU Spike" }),
        TimeHotspot::new("trace-io", 12 * 3_600_000 + 1_800_000, 13 * 3_600_000 + 900_000, Color::srgb(0xFAAD14))
            .label(if is_zh { "慢查询" } else { "Slow I/O" }),
    ];

    let quick_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(if is_zh { "放大至 30 分钟" } else { "Zoom 30m" })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    let mid = st.desktop.tb_selected_ms;
                    st.desktop.tb_window = (mid - 900_000, 1_800_000);
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置 4 小时窗口" } else { "Reset 4h" })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_window = (10 * 3_600_000, 4 * 3_600_000);
                    st.desktop.tb_selected_ms = 11 * 3_600_000 + 1_800_000;
                })
                .build(cx),
        )
        .child(
            Tag::new(format!("{}: {}", if is_zh { "最近点击热区" } else { "Hotspot" }, ds.tb_last_hotspot))
                .color(TagColor::Warning)
                .build(cx),
        );

    let main_tb = TimeBar::new("dtb-main")
        .window_ms(ds.tb_window.0, ds.tb_window.1)
        .selected_ms(ds.tb_selected_ms)
        .bounds_ms(6 * 3_600_000, 22 * 3_600_000)
        .hotspots(hotspots)
        .on_time_change::<GalleryState>(|st, ts, _| st.desktop.tb_selected_ms = ts)
        .on_window_change::<GalleryState>(|st, win, _| st.desktop.tb_window = win)
        .on_hotspot_click::<GalleryState>(|st, hs, _| st.desktop.tb_last_hotspot = hs.id)
        .build(cx);

    let d_ruler = col().w_full().min_w(0.0).gap(10.0).child(quick_controls).child(main_tb);

    // 2. Compact scrub bar constrained to a 2h evening maintenance window (`dtb-bounds-scrub`)
    let compact_tb = TimeBar::new("dtb-compact")
        .default_window_ms(18 * 3_600_000, 2 * 3_600_000)
        .default_selected_ms(19 * 3_600_000)
        .track_height(46.0)
        .hotspots([
            TimeHotspot::new("backup", 18 * 3_600_000 + 1_200_000, 19 * 3_600_000 + 600_000, Color::srgb(0x1677FF))
                .label(if is_zh { "增量快照" } else { "Snapshot" }),
        ])
        .build(cx);
    let d_bounds = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            text(if is_zh { "拖动时间轴平移视窗（按 Escape 撤销平移），或拖动游标手柄寻址。" } else { "Drag the timeline to pan (Escape rolls back), or drag the circular cursor thumb to scrub." })
                .font(theme.font_sm())
                .color(theme.color_text_secondary)
                .wrap(),
        )
        .child(compact_tb);

    let demos = vec![
        CodeBoxSpec::new(
            "dtb-ruler-hotspots",
            if is_zh { "锚点滚轮缩放与语义热区时间轴" } else { "Pointer-Anchored Zoom & Hotspot Ruler" },
            if is_zh {
                "滚轮滚动围绕指针下方时间戳锚点平滑切换秒/分/小时/天粒度；裁剪绘制多段热区色带并支持点击/拖拽游标提交选中时间。"
            } else {
                "Mouse wheel zooms smoothly around the hovered timestamp anchor while clipping multi-segment hotspots and rendering tabular numerals at 0-FPS idle."
            },
            r#"TimeBar::new("timeline")
    .window_ms(start_ms, span_ms)
    .selected_ms(cursor_ms)
    .hotspots([TimeHotspot::new("alert", t0, t1, Color::srgb(0xFF4D4F)).label("Spike")])
    .on_time_change::<AppState>(|s, ts, _| s.cursor = ts)
    .on_window_change::<AppState>(|s, win, _| s.window = win)
    .build(cx)"#,
            d_ruler,
        ),
        CodeBoxSpec::new(
            "dtb-bounds-scrub",
            if is_zh { "有界非受控回放时间条" } else { "Bounded Uncontrolled Scrubbing" },
            if is_zh {
                "内置 WidgetStore 状态托管视窗与游标，无需外部状态也能直接拖拽平移、缩放与 Escape 回滚。"
            } else {
                "Self-managed via WidgetStore for zero-boilerplate pan, zoom, keyboard step, and Escape rollback."
            },
            r#"TimeBar::new("replay")
    .default_window_ms(18 * 3_600_000, 2 * 3_600_000)
    .track_height(46.0)
    .hotspots(events)
    .build(cx)"#,
            d_bounds,
        ),
    ];

    let api_rows = vec![
        ApiRow::new("window_ms / default_window_ms", if is_zh { "可视窗口 (起始ms, 跨度ms)" } else { "Visible (start_ms, span_ms)" }, "(i64, i64)", "(11h, 4h)"),
        ApiRow::new("selected_ms", if is_zh { "当前选中时间游标 (ms)" } else { "Selected cursor timestamp (ms)" }, "i64", "13h"),
        ApiRow::new("bounds_ms", if is_zh { "全局可平移/缩放边界" } else { "Min/max timeline bounds" }, "Option<(i64, i64)>", "None"),
        ApiRow::new("hotspots", if is_zh { "语义热区区间列表" } else { "Time range hotspot bands" }, "Vec<TimeHotspot>", "[]"),
        ApiRow::new("on_hotspot_click::<S>", if is_zh { "点击热区段回调" } else { "Hotspot segment click callback" }, "Fn(&mut S, TimeHotspot, &mut Tx)", "-"),
    ];
    let token_rows = vec![
        TokenRow::new("font_tabular", if is_zh { "刻度与时间码等宽数字排版" } else { "Tabular monospace numerals" }, "TextStyle", "'tnum' 1"),
        TokenRow::new("primary.base", if is_zh { "选中游标与环形手柄颜色" } else { "Cursor line & ring color" }, "Color", "colorPrimary"),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
