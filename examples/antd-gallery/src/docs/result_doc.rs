//! Dedicated 1:1 Official Ant Design v6 documentation for `Result`.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let (cur, title, sub, primary_lbl) = match s.result_status {
        ResultStatus::Success => ("Success", "Successfully Purchased Cloud Server ECS!", "Order number: 202612128828182881 · Cloud server configuration takes 1-5 minutes.", "Go Console"),
        ResultStatus::Warning => ("Warning", "There are some problems with your operation.", "Please review your quota settings before continuing deployment.", "Go Console"),
        ResultStatus::Error => ("Error", "Submission Failed", "Please check and modify the following information before resubmitting.", "Try Again"),
        ResultStatus::Forbidden403 | ResultStatus::Http403 => ("403", "403", "Sorry, you are not authorized to access this page.", "Back Home"),
        ResultStatus::NotFound404 | ResultStatus::Http404 => ("404", "404", "Sorry, the page you visited does not exist.", "Back Home"),
        ResultStatus::ServerError500 | ResultStatus::Http500 => ("500", "500", "Sorry, something went wrong.", "Back Home"),
        ResultStatus::Info => ("Info", "Your operation has been executed", "Cluster configuration sync has been queued and will finish shortly.", "Go Console"),
    };

    let mut result_card = ResultView::new(s.result_status, title)
        .sub_title(sub)
        .extra(Button::new(primary_lbl).key("res-go-btn").primary().on_press_tx(move |st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Info, format!("Result Action: {primary_lbl}"), tx)).build(cx))
        .extra(Button::new("Buy Again").key("res-buy-btn").on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Success, "已重新发起操作请求", tx)).build(cx));

    if s.result_status == ResultStatus::Error {
        let sel = theme.primary.base.alpha(0.22);
        result_card = result_card
            .child(text("The content you submitted has the following error:").font(theme.font_lg_strong()).color(theme.color_text).selectable(true).selection_color(sel))
            .child(row().gap(8.0).center_y().child(AntIcon::new(&icons::CLOSE_CIRCLE).size(14.0).color(theme.error.base).build(cx)).child(text("Your account has been frozen.").font(theme.font_base()).color(theme.color_text).selectable(true).selection_color(sel)))
            .child(row().gap(8.0).center_y().child(AntIcon::new(&icons::CLOSE_CIRCLE).size(14.0).color(theme.error.base).build(cx)).child(text("Your account is not yet eligible to apply.").font(theme.font_base()).color(theme.color_text).selectable(true).selection_color(sel)));
    }

    let d1 = col()
        .gap(12.0)
        .child(
            Segmented::new(
                "res-status-seg",
                vec![
                    SegmentedOption::new("Success", "Success"),
                    SegmentedOption::new("Info", "Info"),
                    SegmentedOption::new("Warning", "Warning"),
                    SegmentedOption::new("Error", "Error"),
                    SegmentedOption::new("403", "403"),
                    SegmentedOption::new("404", "404"),
                    SegmentedOption::new("500", "500"),
                ],
                cur,
            )
            .on_change(|st: &mut GalleryState, v, _| {
                st.result_status = match v {
                    "Info" => ResultStatus::Info,
                    "Warning" => ResultStatus::Warning,
                    "Error" => ResultStatus::Error,
                    "403" => ResultStatus::Forbidden403,
                    "404" => ResultStatus::NotFound404,
                    "500" => ResultStatus::ServerError500,
                    _ => ResultStatus::Success,
                };
            })
            .build(cx),
        )
        .child(result_card.build(cx));

    let d2 = ResultView::new(ResultStatus::Info, "Great, we have done all the operations!")
        .icon(AntIcon::new(&icons::SMILE).size(72.0).color(theme.primary.base).build(cx))
        .extra(Button::new("Next").key("res-custom-next").primary().on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Success, "进入下一步流程", tx)).build(cx))
        .build(cx);

    let mut res_demos = result_preset_boxes(cx);
    res_demos.push(CodeBoxSpec::new("res-basic", "多状态结果页交互切换与错误明细", "内置 72px 官方实心状态图标与 403/404/500 多色矢量插画，切换 Error 态展示官方底部错误明细卡片。", "ResultView::new(ResultStatus::NotFound404, \"404\")\n    .sub_title(\"Sorry, the page you visited does not exist.\")\n    .extra(Button::new(\"Back Home\").primary().build(&theme))\n    .build(&theme)", d1));
    res_demos.push(CodeBoxSpec::new("res-custom", "自定义 Icon 结果页", "通过 .icon(El) 覆盖默认状态图形，展示自定义 Smile 图标与操作按钮。", "ResultView::new(ResultStatus::Info, \"Great!\")\n    .icon(AntIcon::new(&icons::SMILE).size(72.0).color(theme.primary.base).build(&theme))\n    .build(&theme)", d2));

    render_doc_page(
        meta, s, cx, false,
        res_demos,
        vec![
            ApiRow::new("status", "结果语义或 HTTP 异常状态码", "ResultStatus (Success | Info | Warning | Error | 403 | 404 | 500)", "Info"),
            ApiRow::new("title / sub_title", "24px 主标题与 14px 次级说明（支持拖选）", "String / Option<String>", "-"),
            ApiRow::new("icon", "自定义中心状态图标或插画节点", "Option<El>", "None"),
            ApiRow::new("extra / child", "底部居中操作按钮区 / 错误明细内容区", "Vec<El>", "[]"),
        ],
        vec![
            TokenRow::new("iconFontSize", "结果大图标像素尺寸", "f32", "72.0"),
            TokenRow::new("titleFontSize", "标题字号", "f32", "24.0"),
            TokenRow::new("subtitleFontSize", "副标题字号", "f32", "14.0"),
            TokenRow::new("extraMargin", "操作区顶部间距", "f32", "24.0"),
        ],
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// 9. Skeleton
// ─────────────────────────────────────────────────────────────────────────────

fn result_preset_boxes(cx: &UiCtx) -> Vec<CodeBoxSpec> {
    let mk = |status: ResultStatus, title: &str, sub: &str, btn: &str| {
        ResultView::new(status, title)
            .sub_title(sub)
            .extra(Button::new(btn).primary().build(cx))
            .build(cx)
    };
    vec![
        CodeBoxSpec::new(
            "res-success",
            "Success 成功结果",
            "用于展示一系列操作任务已成功完成。",
            "ResultView::new(ResultStatus::Success, \"Successfully Purchased...\").build(cx)",
            ResultView::new(ResultStatus::Success, "Successfully Purchased Cloud Server ECS!")
                .sub_title("Order number: 2017182818828182881 Cloud server configuration takes 1-5 minutes, please wait.")
                .extra(Button::new("Go Console").key("res-succ-go").primary().on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Info, "Go Console", tx)).build(cx))
                .extra(Button::new("Buy Again").key("res-succ-buy").on_press_tx(|st: &mut GalleryState, tx| st.feedback.message.push_timed(NoticeKind::Success, "Buy Again", tx)).build(cx))
                .build(cx),
        ),
        CodeBoxSpec::new(
            "res-info",
            "Info 提示结果",
            "展示处理结果。",
            "ResultView::new(ResultStatus::Info, \"Your operation has been executed\").build(cx)",
            mk(ResultStatus::Info, "Your operation has been executed", "Cluster sync queued.", "Go Console"),
        ),
        CodeBoxSpec::new(
            "res-warning",
            "Warning 警告结果",
            "警告类型的结果。",
            "ResultView::new(ResultStatus::Warning, \"There are some problems...\").build(cx)",
            mk(ResultStatus::Warning, "There are some problems with your operation.", "Please check your quota.", "Go Console"),
        ),
        CodeBoxSpec::new(
            "res-403",
            "403 无权限",
            "你没有此页面的访问权限。",
            "ResultView::new(ResultStatus::Forbidden403, \"403\").build(cx)",
            mk(ResultStatus::Forbidden403, "403", "Sorry, you are not authorized to access this page.", "Back Home"),
        ),
        CodeBoxSpec::new(
            "res-404",
            "404 页面不存在",
            "此页面未找到。",
            "ResultView::new(ResultStatus::NotFound404, \"404\").build(cx)",
            mk(ResultStatus::NotFound404, "404", "Sorry, the page you visited does not exist.", "Back Home"),
        ),
        CodeBoxSpec::new(
            "res-500",
            "500 服务器错误",
            "服务器发生了错误。",
            "ResultView::new(ResultStatus::ServerError500, \"500\").build(cx)",
            mk(ResultStatus::ServerError500, "500", "Sorry, something went wrong.", "Back Home"),
        ),
    ]
}
