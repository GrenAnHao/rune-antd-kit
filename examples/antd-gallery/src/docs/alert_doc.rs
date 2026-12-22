//! Dedicated 1:1 Official Ant Design v6 documentation for `Alert`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

const SLOT_SLUG: &str = "alert";

#[derive(Clone)]
struct AlertDocState {
    alert_custom_closed: bool,
    alert_banner_closed: bool,
    smooth_open: bool,
    boundary_err: Option<String>,
}

impl Default for AlertDocState {
    fn default() -> Self {
        Self {
            alert_custom_closed: false,
            alert_banner_closed: false,
            smooth_open: false,
            boundary_err: None,
        }
    }
}

fn read_demo(cx: &UiCtx) -> AlertDocState {
    read_doc(cx, "state")
}

fn mutate_demo(st: &mut GalleryState, f: impl FnOnce(&mut AlertDocState)) {
    mutate_doc::<AlertDocState>(st, SLOT_SLUG, "state", f);
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let d = read_demo(cx);
    let (custom_closed, banner_closed) = (d.alert_custom_closed, d.alert_banner_closed);

    let d1 = col()
        .gap(16.0)
        .child(Alert::new("Success Text").success().build(cx))
        .child(Alert::new("Info Text").info().build(cx))
        .child(Alert::new("Warning Text").warning().build(cx))
        .child(Alert::new("Error Text").error().build(cx));

    let d2 = Alert::new("Info Text").info().filled().build(cx);

    let d3 = col()
        .gap(16.0)
        .child(Alert::new("Success Text").success().description("Success Description Success Description Success Description").build(cx))
        .child(Alert::new("Info Text").info().description("Info Description Info Description Info Description Info Description").build(cx))
        .child(Alert::new("Warning Text").warning().description("Warning Description Warning Description Warning Description Warning Description").build(cx))
        .child(Alert::new("Error Text").error().description("Error Description Error Description Error Description Error Description").build(cx));

    let d4 = col()
        .gap(12.0)
        .children(s.alert_visible.then(|| {
            Alert::new("Error Description (可关闭警告提示)")
                .key("al-doc-closable")
                .error()
                .show_icon(true)
                .description("带辅助描述时采用 20px 24px 宽内边距与 24px 线性图标，支持文本拖选与右上角关闭。")
                .on_close(|st: &mut GalleryState, _| st.alert_visible = false)
                .build(cx)
        }))
        .children((!s.alert_visible).then(|| {
            Button::new("恢复显示 Alert")
                .key("al-doc-restore")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| st.alert_visible = true)
                .build(cx)
        }))
        .children((!custom_closed).then(|| {
            Alert::new("Custom Close Text · 自定义关闭文字")
                .key("al-doc-close-txt")
                .info()
                .show_icon(true)
                .close_text("Close Now")
                .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.alert_custom_closed = true))
                .build(cx)
        }))
        .children(custom_closed.then(|| {
            Button::new("恢复 Close Now 提示")
                .key("al-doc-restore-txt")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.alert_custom_closed = false))
                .build(cx)
        }));

    let d5 = col()
        .gap(12.0)
        .child(Alert::new("Warning text · Banner 默认 Warning 且带图标").banner(true).build(cx))
        .children((!banner_closed).then(|| {
            Alert::new("Closable Warning Banner · 顶部无圆角通栏公告")
                .key("al-doc-banner-cl")
                .banner(true)
                .on_close(|st: &mut GalleryState, _| mutate_demo(st, |d| d.alert_banner_closed = true))
                .build(cx)
        }))
        .children(banner_closed.then(|| {
            Button::new("恢复 Banner")
                .key("al-doc-banner-restore")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| mutate_demo(st, |d| d.alert_banner_closed = false))
                .build(cx)
        }))
        .child(Alert::new("Warning text without icon").banner(true).show_icon(false).build(cx))
        .child(Alert::new("Error text · 错误通栏公告").error().banner(true).build(cx));

    let d6 = col()
        .gap(12.0)
        .child(
            Alert::new("Success Tips")
                .success()
                .show_icon(true)
                .action(Button::new("UNDO").key("al-doc-undo").text_btn().size(ComponentSize::Small).on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Info, "已撤销上一步操作", tx)).build(cx))
                .build(cx),
        )
        .child(
            Alert::new("Error Text")
                .error()
                .show_icon(true)
                .description("Error Description Error Description Error Description.")
                .action(Button::new("Detail").key("al-doc-action").danger(true).size(ComponentSize::Small).on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Error, "已打开错误详情诊断面板", tx)).build(cx))
                .build(cx),
        )
        .child(
            Alert::new("Custom Icon · 自定义前置图标")
                .info()
                .icon(AntIcon::new(&icons::SMILE).size(16.0).color(theme.primary.base).build(cx))
                .action(Button::new("Done").key("al-doc-done").text_btn().size(ComponentSize::Small).on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Success, "已标记完成", tx)).build(cx))
                .build(cx),
        );

    let mut demos = vec![
        CodeBoxSpec::new("alert-types", "四种样式与图标", "单行模式采用 8px 12px 内边距与 16px 实心图标，严格对应各语义色阶的 step-1 背景与 step-3 描边。", "Alert::new(\"Success Tips\").success().show_icon(true).build(&theme)", d1),
        CodeBoxSpec::new("alert-filled", "无边框 Filled 变体", "Ant Design v6.4 新增 variant=\"filled\"，保留浅色语义背景与圆角但去除外边框。", "Alert::new(\"Info Text\").info().filled().show_icon(true).build(&theme)", d2).ribbon("6.4.0"),
        CodeBoxSpec::new("alert-desc", "含有辅助性文字介绍", "含 description 时切换 20px 24px 宽内边距与 24px 线性轮廓图标，标题升至 16px。", "Alert::new(\"Success Tips\").success().show_icon(true).description(\"Detailed...\").build(&theme)", d3),
        CodeBoxSpec::new("alert-closable", "可关闭的警告提示", "支持默认关闭图标或自定义 close_text，未传 on_close 时自动启用非受控关闭回退。", "Alert::new(\"Error\").error().close_text(\"Close Now\").on_close(...).build(&theme)", d4),
        CodeBoxSpec::new("alert-banner", "顶部公告 Banner", "banner(true) 自动切换无圆角无边框通栏样式，默认 Warning 类型并自动开启图标（可显式 show_icon(false) 关闭）。", "Alert::new(\"Warning text\").banner(true).build(&theme)", d5),
        CodeBoxSpec::new("alert-action", "自定义操作与图标", "通过 action 在右侧放置按钮组，通过 icon 替换默认语义图标。", "Alert::new(\"Error\").error().action(Button::new(\"Detail\").danger(true).build(&theme)).build(&theme)", d6),
    ];
    demos.extend(alert_extra_boxes(cx));

    render_doc_page(
        meta, s, cx, true,
        demos,
        vec![
            ApiRow::new("alert_type / title", "警告语义类型与标题文案", "AlertType (Success | Info | Warning | Error)", "Info (banner: Warning)"),
            ApiRow::new("variant", "样式变体（带边框或无边框填充）", "AlertVariant (Outlined | Filled)", "Outlined"),
            ApiRow::new("description", "警告提示的辅助性文字介绍", "Option<String>", "None"),
            ApiRow::new("show_icon / icon", "是否显示前置图标 / 自定义图标节点", "bool / Option<El>", "false (banner: true)"),
            ApiRow::new("banner", "是否用作顶部无圆角无边框通栏公告", "bool", "false"),
            ApiRow::new("closable / close_text", "是否可关闭（含非受控回退） / 自定义关闭文案", "bool / Option<String>", "false / None"),
            ApiRow::new("action / on_close", "右侧自定义操作区 / 点击关闭回调", "Option<El> / Fn(&mut S, &mut Tx)", "None"),
        ],
        vec![
            TokenRow::new("defaultPadding", "单行警告条内边距", "(f32, f32)", "8px 12px"),
            TokenRow::new("withDescriptionPadding", "含辅助描述时的内边距", "(f32, f32)", "20px 24px"),
            TokenRow::new("withDescriptionIconSize", "含描述时的线性图标尺寸", "f32", "24.0"),
            TokenRow::new("containerBorderRadius", "警告容器圆角", "f32", "borderRadiusLG (8.0)"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Drawer
// ─────────────────────────────────────────────────────────────────────────────

fn alert_extra_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let theme = cx.theme();
    let st = read_demo(cx);
    let smooth_vis = !st.smooth_open;

    let d_basic = Alert::new("Success Text").success().build(cx);
    let d_icon = col()
        .gap(10.0)
        .child(Alert::new("Informational Notes").info().show_icon(true).build(cx))
        .child(
            Alert::new("Success Tips")
                .success()
                .show_icon(true)
                .description("Detailed description and advice about successful copywriting.")
                .build(cx),
        );
    let d_loop = col()
        .gap(10.0)
        .child(
            Alert::loop_banner(
                "al-loop-cyc",
                vec![
                    "Notice 1: Cluster nodes synced cleanly to Ant Design Rune.".into(),
                    "Notice 2: GPU transition loop keeps idle frames at 0 FPS.".into(),
                    "Notice 3: Hover banner at any time to pause rotation.".into(),
                ],
                2.5,
            )
            .build(cx),
        )
        .child(
            Alert::new("I can be a marquee loop banner, pausing cleanly while pointer hovers.")
                .key("al-loop-marq")
                .banner(true)
                .marquee(true)
                .build(cx),
        );

    let d_smooth = col()
        .gap(12.0)
        .child(
            Alert::new("Alert Message Text")
                .key("al-smooth-demo")
                .success()
                .open(smooth_vis)
                .smooth_close(true)
                .on_close(|g: &mut GalleryState, _| {
                    mutate_demo(g, |d| d.smooth_open = true);
                })
                .build(cx),
        )
        .child(text("click the close button to see the effect").font(theme.font_base()).color(theme.color_text))
        .child(
            row().child(
                Switch::new("al-smooth-sw", smooth_vis)
                    .label("Alert visibility")
                    .disabled(smooth_vis)
                    .on_change(|g: &mut GalleryState| {
                        mutate_demo(g, |d| d.smooth_open = !d.smooth_open);
                    })
                    .build(cx),
            ),
        );

    let d_err_boundary = AlertErrorBoundary::new(
        "al-err-bnd",
        st.boundary_err,
        Button::new("Click to throw an error")
            .key("al-throw-btn")
            .danger(true)
            .on_press(|g: &mut GalleryState| {
                mutate_demo(g, |d| {
                    d.boundary_err = Some("Error: An Uncaught Error simulated in demo".into());
                });
            })
            .build(cx),
    )
    .on_reset(|g: &mut GalleryState, _| {
        mutate_demo(g, |d| d.boundary_err = None);
    })
    .build(cx);

    let d_align = col()
        .w(360.0)
        .gap(10.0)
        .child(
            Alert::new("Long alert title wraps to multiple lines when the alert container is narrow enough.")
                .key("al-align-1")
                .info()
                .show_icon(true)
                .closable(true)
                .first_line_aligned(true)
                .build(cx),
        )
        .child(
            Alert::new("Long alert title wraps to multiple lines when the alert container is narrow enough.")
                .key("al-align-2")
                .success()
                .show_icon(true)
                .closable(true)
                .first_line_aligned(true)
                .action(Button::new("Action").key("al-align-act").size(ComponentSize::Small).text_btn().build(cx))
                .build(cx),
        );

    vec![
        CodeBoxSpec::new("alert-basic", "基本提示", "最简单的用法，适用于简短的警告提示。", "Alert::new(\"Success Text\").success().build(cx)", d_basic),
        CodeBoxSpec::new("alert-icon", "带图标展示", "可口的图标让信息类型更加醒目。", "Alert::new(\"Informational Notes\").info().show_icon(true).build(cx)", d_icon),
        CodeBoxSpec::new("alert-loop-banner", "轮播与跑马灯公告", "支持多条消息定时轮播或横幅跑马灯，鼠标悬停自动暂停。", "Alert::loop_banner(\"id\", items, 2.5).build(cx)", d_loop),
        CodeBoxSpec::new("alert-smooth-closed", "平滑关闭与恢复", "通过 smooth_close(true) 保持固定树深，关闭时高度平滑归零裁切。", "Alert::new(\"Text\").smooth_close(true).open(visible).build(cx)", d_smooth),
        CodeBoxSpec::new("alert-error-boundary", "错误边界捕获 (ErrorBoundary)", "捕获异常态并渲染带 Reset 操作的 Error Alert。", "AlertErrorBoundary::new(\"eb\", err, child).on_reset(...).build(cx)", d_err_boundary),
        CodeBoxSpec::new("alert-custom-title-alignment", "多行标题首行对齐", "多行文本自动换行时图标、Action 与关闭按钮保持首行齐平。", "Alert::new(long_title).first_line_aligned(true).build(cx)", d_align),
    ]
}
