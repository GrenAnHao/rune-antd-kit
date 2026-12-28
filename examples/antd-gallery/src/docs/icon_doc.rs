//! Dedicated 1:1 Official Ant Design v6.7.3 `Icon 图标` documentation page.

use antd_rune::icons::{self, recolor_two_tone};
use antd_rune::prelude::*;
use rune::{Cursor, El, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::docs::{mutate_doc, read_doc};
use crate::state::GalleryState;

#[derive(Clone)]
struct IconDocState {
    style_filter: String,
    keyword: String,
    show_all: bool,
    two_tone_hex: String,
}

impl Default for IconDocState {
    fn default() -> Self {
        Self {
            style_filter: "All".into(),
            keyword: String::new(),
            show_all: false,
            two_tone_hex: "#EB2F96".into(),
        }
    }
}

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    doc_icon(meta, s, cx)
}

pub fn doc_icon(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let local: IconDocState = read_doc(cx, "state");

    // 1. Basic (`demo/basic.tsx`)
    let d_basic = row()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(AntIcon::new(&icons::HOME).size(16.0).build(cx))
        .child(AntIcon::new(&icons::SETTING_FILLED).size(16.0).build(cx))
        .child(AntIcon::new(&icons::SMILE).size(16.0).build(cx))
        .child(AntIcon::new(&icons::SYNC).size(16.0).spin(true).build(cx))
        .child(AntIcon::new(&icons::SMILE).size(16.0).rotate(180.0).build(cx))
        .child(AntIcon::new(&icons::LOADING).size(16.0).build(cx));

    // 2. Two-Tone (`demo/two-tone.tsx`) — click HeartTwoTone to cycle twoToneColor interactively
    let palette = [("#EB2F96", "#FFF0F6"), ("#1677FF", "#E6F4FF"), ("#52C41A", "#F6FFED"), ("#722ED1", "#F9F0FF")];
    let cur_idx = palette.iter().position(|(p, _)| *p == local.two_tone_hex).unwrap_or(0);
    let next_hex = palette[(cur_idx + 1) % palette.len()].0;
    let (_, cur_sec) = palette[cur_idx];
    let dynamic_heart = recolor_two_tone(
        "dynamic-heart-twotone",
        &icons::HEART_TWO_TONE,
        &local.two_tone_hex,
        cur_sec,
    );
    let green_check = recolor_two_tone(
        "green-check-twotone",
        &icons::CHECK_CIRCLE_TWO_TONE,
        "#52C41A",
        "#F6FFED",
    );
    let d_two_tone = row()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(AntIcon::two_tone(&icons::SMILE_TWO_TONE).size(16.0).build(cx))
        .child(
            el().key("ic-tt-heart")
                .w_fit()
                .h_fit()
                .cursor(Cursor::Pointer)
                .help("Click to cycle twoToneColor")
                .on_press(move |gs: &mut GalleryState| {
                    mutate_doc::<IconDocState>(gs, "icon", "state", |i| {
                        i.two_tone_hex = next_hex.to_owned();
                    });
                })
                .child(AntIcon::two_tone(dynamic_heart).size(16.0).build(cx)),
        )
        .child(AntIcon::two_tone(green_check).size(16.0).build(cx));

    // 3. Custom SVG (`demo/custom.tsx`) — concentric borderless ring avoids circular border aliasing
    let panda_svg = IconSource::svg(
        "custom-panda-badge",
        r##"<svg viewBox="0 0 1024 1024"><circle cx="260" cy="240" r="110" fill="currentColor"/><circle cx="764" cy="240" r="110" fill="currentColor"/><circle cx="512" cy="540" r="320" fill="#FFFFFF" stroke="currentColor" stroke-width="56"/><circle cx="380" cy="490" r="56" fill="currentColor"/><circle cx="644" cy="490" r="56" fill="currentColor"/><ellipse cx="512" cy="610" rx="58" ry="38" fill="currentColor"/></svg>"##,
    );
    let badge_dot_src = IconSource::custom(|ctx, sz, c| {
        let inner_ring = (sz - 3.0).max(2.0);
        let core = (sz * 0.42).max(2.0);
        el().size(sz, sz)
            .radius(sz * 0.5)
            .fill(c)
            .center()
            .child(
                el().size(inner_ring, inner_ring)
                    .radius(inner_ring * 0.5)
                    .fill(ctx.theme().primary.bg)
                    .center()
                    .child(el().size(core, core).radius(core * 0.5).fill(c)),
            )
    });
    let d_custom = row()
        .flex_wrap()
        .gap(10.0)
        .center_y()
        .child(AntIcon::new(&icons::HEART_FILLED).size(16.0).color(hex(0xEB2F96)).build(cx))
        .child(AntIcon::new(panda_svg).size(24.0).color(theme.color_text).build(cx))
        .child(AntIcon::new(badge_dot_src).size(18.0).color(theme.primary.base).build(cx))
        .child(AntIcon::new(&icons::HOME).size(16.0).color(theme.color_text).build(cx));

    // 4. Iconfont & ScriptUrl (`demo/iconfont.tsx`, `demo/scriptUrl.tsx`)
    let iconfont_items = [
        ("icon-tuichu", &icons::LOGOUT, hex(0xFF4D4F)),
        ("icon-globe", &icons::GLOBAL, hex(0x1677FF)),
        ("icon-share", &icons::SHARE_ALT, hex(0x13C2C2)),
    ];
    let d_iconfont = row()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .children(iconfont_items.into_iter().map(|(lbl, ic, c)| {
            el().key(format!("ic-font-{lbl}"))
                .help(lbl)
                .child(AntIcon::new(ic).size(16.0).color(c).build(cx))
        }));

    let script_urls = [
        ("icon-javascript", &icons::CODE, hex(0xFAAD14)),
        ("icon-java", &icons::EXPERIMENT, hex(0xF5222D)),
        ("icon-python", &icons::DATABASE, hex(0x52C41A)),
    ];
    let d_script_url = row()
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .children(script_urls.into_iter().map(|(lbl, ic, c)| {
            el().key(format!("ic-script-{lbl}"))
                .help(lbl)
                .child(AntIcon::new(ic).size(16.0).color(c).build(cx))
        }));

    // 5. Built-in Icon Catalog (`icon-catalog`)
    let source_list: Vec<(&'static str, &'static rune::Icon)> = match local.style_filter.as_str() {
        "Outlined" => icons::outlined_icons().to_vec(),
        "Filled" => icons::filled_icons().to_vec(),
        _ => icons::all_icons(),
    };
    let filtered: Vec<(&'static str, &'static rune::Icon)> = source_list
        .into_iter()
        .filter(|(name, _)| {
            local.keyword.is_empty()
                || name.to_ascii_lowercase().contains(&local.keyword.to_ascii_lowercase())
        })
        .collect();
    let matched_count = filtered.len();
    let display_limit = if local.show_all { matched_count } else { 24.min(matched_count) };
    let d_catalog = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_between()
                .center_y()
                .gap(8.0)
                .child(
                    Segmented::new(
                        "icon-doc-style-seg",
                        vec![
                            SegmentedOption::new("All", format!("All ({})", icons::all_icons().len())),
                            SegmentedOption::new("Outlined", format!("Outlined ({})", icons::outlined_icons().len())),
                            SegmentedOption::new("Filled", format!("Filled ({})", icons::filled_icons().len())),
                        ],
                        local.style_filter,
                    )
                    .on_change(|gs: &mut GalleryState, v, _| {
                        mutate_doc::<IconDocState>(gs, "icon", "state", |i| i.style_filter = v.to_owned());
                    })
                    .build(cx),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(Text::new(format!("{matched_count} icons")).secondary().build(cx))
                        .child(
                            Button::new(if local.show_all { "Collapse" } else { "Expand All" })
                                .key("icon-doc-toggle")
                                .size(ComponentSize::Small)
                                .on_press(|gs: &mut GalleryState| {
                                    mutate_doc::<IconDocState>(gs, "icon", "state", |i| i.show_all = !i.show_all);
                                })
                                .build(cx),
                        ),
                ),
        )
        .child(
            el().w_full()
                .auto_fill_columns(124.0)
                .gaps(10.0, 10.0)
                .instant_changes()
                .instant_entrances()
                .child_exit(rune::Transition::none())
                .transition(rune::Transition::none())
                .frame_motion(rune::Anim::INSTANT)
                .children(
                filtered.into_iter().take(display_limit).map(|(name, ic)| {
                    let copy_name = name;
                    col()
                        .key(format!("ic-doc-tile-{name}"))
                        .role("button")
                        .label(name)
                        .min_w(0.0)
                        .py(12.0)
                        .px(8.0)
                        .gap(6.0)
                        .center()
                        .radius(theme.border_radius)
                        .fill(theme.color_fill_quaternary)
                        .hover_group_pointer()
                        .hover_fill(theme.primary.bg)
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .keyboard_focus_only()
                        .transition(rune::Transition::none())
                        .frame_motion(rune::Anim::INSTANT)
                        .on_press(move |gs: &mut GalleryState, tx: &mut rune::Tx| {
                            tx.copy(format!("icons::{copy_name}"));
                            gs.copied_count += 1;
                            gs.feedback.message.success(format!("已复制: icons::{copy_name}"));
                        })
                        .child(AntIcon::new(ic).size(20.0).color(theme.color_text).group_color(theme.primary.base).build(cx))
                        .child(text(name).w_full().align(rune::Align::Center).font(theme.font_sm()).color(theme.color_text_secondary).truncate())
                }),
            ),
        );

    let mut demos = vec![
        CodeBoxSpec::new("icon-basic", "基本用法 (basic)", "通过 AntIcon::new(&icons::...) 使用内置标准 SVG 图标；LoadingOutlined (&icons::LOADING) 与官方一致默认自动旋转，支持 rotate、spin、双色/自定义图标旋转与 theme.motion。", "AntIcon::new(&icons::SYNC).spin(true).build(cx);\nAntIcon::new(&icons::LOADING).build(cx);", d_basic),
        CodeBoxSpec::new("icon-two-tone", "双色图标与多色 (two-tone)", "使用 AntIcon::two_tone 保留官方多色 SVG 填充色，支持 recolor_two_tone 实时换色。", "AntIcon::two_tone(&icons::HEART_TWO_TONE).size(26.0).build(cx)", d_two_tone),
        CodeBoxSpec::new("icon-custom", "自定义图标 (custom)", "通过 IconSource::svg 与 IconSource::custom 渲染任意运行期 SVG 与元素节点。", "AntIcon::new(IconSource::svg(\"name\", svg_str)).build(cx)", d_custom),
        CodeBoxSpec::new("icon-iconfont", "自定义字库映射 (iconfont)", "为业务 iconfont 命名空间统一映射强类型静态矢量符号。", "AntIcon::new(&icons::LOGOUT).size(20.0).build(cx)", d_iconfont),
        CodeBoxSpec::new("icon-script-url", "多脚本资源集合 (scriptUrl)", "聚合多个远端/本地字体集资产于同一主题图标渲染管线。", "AntIcon::new(&icons::CODE).size(20.0).build(cx)", d_script_url),
        CodeBoxSpec::new("icon-catalog", "官方矢量图标目录", "浏览全部内置官方 Outlined 与 Filled 图标并点击复制标识符。", "icons::all_icons()", d_catalog),
    ];
    demos.extend(crate::docs::icon_brand_demos::icon_brand_boxes(s, cx));

    let apis = vec![
        ApiRow::new("AntIcon::new / two_tone / multicolor", "构造单色或保留原色的双色/多色/渐变 SVG 图标", "impl Into<IconSource>", "-"),
        ApiRow::new("AntIcon::brand / brand_avatar", "按 BrandIconMeta 渲染品牌图标变体或圆形/方形头像徽章", "&BrandIconMeta, BrandIconVariant", "-"),
        ApiRow::new("size / size_preset / small / middle / large", "数值尺寸或 14/20/24px 预设尺寸", "f32 / IconSizePreset", "16.0"),
        ApiRow::new("stroke_width / stroke_scale", "矢量描边粗细（2.0 基准）与倍率缩放", "f32", "2.0 / 1.0"),
        ApiRow::new("avatar / avatar_shape / avatar_icon_scale / avatar_bordered", "头像容器底色、Circle/Square 形状、缩放比例与自适应轮廓环", "Color / IconAvatarShape / f32 / bool", "Circle / 0.65 / auto"),
        ApiRow::new("color / group_color", "图标前景色及悬停组响应色", "Color", "color_text"),
        ApiRow::new("spin / rotate", "1s GPU 旋转动画（LoadingOutlined 默认自动旋转，可 .spin(false) 关闭；遵循 theme.motion）与固定角度；支持单色、双色/多色及自定义图标", "bool / f32", "auto(loading) / 0.0"),
        ApiRow::new("playback / anim_fps", "单色 SMIL 动态 SVG 图标播放控制与采样率", "AnimPlayback / f32", "AUTO / 30.0"),
        ApiRow::new("icons::brand_icons / find_brand_icon / find_model_icon / find_provider_icon", "检索 382 套品牌图标及官方模型/服务商映射", "&[BrandIconMeta]", "-"),
        ApiRow::new("icons::stroke_extra_icons / find_stroke_icon / &icons::STROKE_*", "检索 37 个扩展描边矢量图标", "&[(&str, &Icon)]", "-"),
        ApiRow::new("recolor_two_tone", "运行期替换双色图标主辅色", "IconSource", "-"),
        ApiRow::new("IconSource::svg / custom", "运行期动态 SVG 或自定义元素闭包装载", "IconSource", "-"),
    ];

    let tokens = vec![
        TokenRow::new("color_text", "单色图标默认前景色", "Color", "rgba(0,0,0,0.88)"),
        TokenRow::new("primary.base", "双色图标默认主轮廓色", "Color", "#1677FF"),
    ];

    render_doc_page(meta, s, cx, true, demos, apis, tokens)
}
