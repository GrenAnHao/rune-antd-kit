//! Schematic `140px` miniatures for the Sprint 7 **Data Charts**, **Dev Workbench**, and
//! **Node Flow Canvas** overview cards.

use antd_rune::prelude::*;
use rune::{Color, El, TextStyle, col, el, row, text};

use crate::miniatures::bar;

#[inline(never)]
pub fn mini_sprint7(slug: &str, _cx: &UiCtx, theme: &AntTheme) -> El {
    let (pri, bdr2, surf, fill3) = (
        theme.primary.base,
        theme.color_border_secondary,
        theme.color_bg_container,
        theme.color_fill_tertiary,
    );
    match slug {
        "chart-dashboard" => col()
            .w(128.0)
            .h(74.0)
            .padding(6.0)
            .gap(5.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(row().gap(4.0).children([pri, theme.success.base, theme.warning.base].into_iter().map(|c| el().grow(1.0).h(14.0).radius(3.0).fill(c.alpha(0.28)))))
            .child(
                row().grow(1.0).gap(5.0)
                    .child(el().grow(1.3).h_full().radius(3.0).fill(fill3).child(
                        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                            rune::Shape::with_capacity(1).view_box(66.0, 42.0).stroke(vec![[4.0, 32.0], [20.0, 22.0], [36.0, 26.0], [50.0, 12.0], [62.0, 16.0]], 2.0, pri),
                        ),
                    ))
                    .child(el().w(34.0).h_full().center().child(antd_rune::primitives::ConcentricRing::new(28.0, 5.0, theme.success.base, surf).build())),
            ),
        "chart-line-area" => el()
            .w(126.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                    rune::Shape::with_capacity(2)
                        .view_box(126.0, 64.0)
                        .fill(vec![[8.0, 54.0], [8.0, 44.0], [34.0, 30.0], [60.0, 38.0], [92.0, 16.0], [118.0, 22.0], [118.0, 54.0]], pri.alpha(0.22))
                        .stroke(vec![[8.0, 44.0], [34.0, 30.0], [60.0, 38.0], [92.0, 16.0], [118.0, 22.0]], 2.0, pri),
                ),
            ),
        "chart-bar" => row()
            .w(120.0)
            .h(64.0)
            .padding(8.0)
            .gap(6.0)
            .items_end()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children([(26.0, pri), (44.0, theme.success.base), (34.0, theme.warning.base), (48.0, pri), (30.0, Color::srgb(0x13C2C2))].into_iter().map(|(h, c)| el().grow(1.0).h(h).radius(3.0).fill(c))),
        "chart-pie-donut" => antd_rune::primitives::ConcentricRing::new(56.0, 12.0, pri, surf)
            .child(text("123").font(theme.font_tabular(11.0)).color(theme.color_text))
            .build(),
        "chart-heatmap" => col()
            .gap(3.0)
            .padding(6.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children((0..3).map(|r| {
                row().gap(3.0).children((0..5).map(|c| {
                    let a = 0.2 + ((r * 3 + c * 2) % 7) as f32 * 0.12;
                    el().size(18.0, 14.0).radius(3.0).fill(pri.alpha(a))
                }))
            })),
        "chart-dual-bullet-waterfall" => row()
            .w(124.0)
            .h(64.0)
            .padding(8.0)
            .gap(5.0)
            .items_end()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().grow(1.0).h(26.0).radius(2.0).fill(pri))
            .child(el().grow(1.0).h(38.0).radius(2.0).fill(theme.success.base))
            .child(el().grow(1.0).h(30.0).radius(2.0).fill(theme.warning.base))
            .child(el().grow(1.0).h(44.0).radius(2.0).fill(theme.error.base)),
        "chart-radar-scatter-box" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                    rune::Shape::with_capacity(2)
                        .view_box(124.0, 64.0)
                        .stroke_with(vec![[62.0, 8.0], [88.0, 26.0], [78.0, 54.0], [46.0, 54.0], [36.0, 26.0]], true, 1.2, rune::LineCap::Round, bdr2)
                        .fill(vec![[62.0, 14.0], [82.0, 28.0], [72.0, 48.0], [50.0, 44.0], [42.0, 28.0]], pri.alpha(0.32)),
                ),
            ),
        "chart-rose-funnel-liquid" => row()
            .w(124.0)
            .h(64.0)
            .padding(8.0)
            .gap(8.0)
            .center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(antd_rune::primitives::ConcentricRing::new(38.0, 6.0, Color::srgb(0x13C2C2), surf).build())
            .child(col().gap(3.0).child(bar(44.0, 7.0, pri)).child(bar(34.0, 7.0, theme.success.base)).child(bar(24.0, 7.0, theme.warning.base))),
        "chart-treemap-sankey" => row()
            .w(124.0)
            .h(64.0)
            .padding(5.0)
            .gap(3.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().grow(1.4).h_full().radius(3.0).fill(pri.alpha(0.75)))
            .child(col().grow(1.0).h_full().gap(3.0).child(el().grow(1.0).w_full().radius(3.0).fill(theme.success.base.alpha(0.75))).child(el().grow(1.0).w_full().radius(3.0).fill(theme.warning.base.alpha(0.75)))),
        "chart-stock" => row()
            .w(124.0)
            .h(64.0)
            .padding(8.0)
            .gap(7.0)
            .center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children([(theme.error.base, 24.0_f32), (theme.success.base, 36.0_f32), (theme.error.base, 20.0_f32), (theme.success.base, 40.0_f32), (theme.success.base, 30.0_f32)].into_iter().map(|(c, h)| {
                col().items_center().gap(1.0).child(el().w(1.5).h(8.0).fill(c)).child(el().w(8.0).h((h * 0.55).max(8.0)).radius(1.5).fill(c)).child(el().w(1.5).h(6.0).fill(c))
            })),
        "chart-relation-graph" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().pin(Some(46.0), Some(8.0), None, None).size(32.0, 14.0).radius(3.0).fill(pri.alpha(0.2)).border(1.0, pri))
            .child(el().pin(Some(14.0), Some(40.0), None, None).size(34.0, 14.0).radius(3.0).fill(theme.success.base.alpha(0.2)).border(1.0, theme.success.base))
            .child(el().pin(Some(76.0), Some(40.0), None, None).size(34.0, 14.0).radius(3.0).fill(theme.warning.base.alpha(0.2)).border(1.0, theme.warning.base)),
        "chart-geo-map" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(if theme.dark { Color::srgb(0x111722) } else { Color::srgb(0xEEF4FB) })
            .border(1.0, bdr2)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                    rune::Shape::with_capacity(3)
                        .view_box(124.0, 64.0)
                        .fill(vec![[16.0, 18.0], [42.0, 14.0], [38.0, 34.0], [20.0, 32.0]], pri.alpha(0.55))
                        .fill(vec![[54.0, 12.0], [102.0, 16.0], [98.0, 38.0], [64.0, 42.0], [52.0, 26.0]], theme.success.base.alpha(0.65))
                        .fill(vec![[86.0, 44.0], [108.0, 44.0], [104.0, 56.0], [88.0, 54.0]], theme.warning.base.alpha(0.6)),
                ),
            ),
        "chart-violin-histogram" => row()
            .w(124.0)
            .h(64.0)
            .padding(8.0)
            .gap(10.0)
            .center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().w(18.0).h(44.0).radius(9.0).fill(pri.alpha(0.32)).border(1.5, pri))
            .child(
                row().items_end().gap(3.0).h(42.0)
                    .child(el().w(8.0).h(14.0).radius(2.0).fill(theme.success.base.alpha(0.75)))
                    .child(el().w(8.0).h(28.0).radius(2.0).fill(theme.success.base.alpha(0.85)))
                    .child(el().w(8.0).h(40.0).radius(2.0).fill(theme.success.base))
                    .child(el().w(8.0).h(22.0).radius(2.0).fill(theme.success.base.alpha(0.8)))
                    .child(el().w(8.0).h(12.0).radius(2.0).fill(theme.success.base.alpha(0.7))),
            ),
        "chart-bidirectional-mix" => col()
            .w(124.0)
            .h(64.0)
            .padding(8.0)
            .gap(5.0)
            .justify_center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children([(34.0_f32, 26.0_f32), (24.0, 38.0), (42.0, 18.0)].into_iter().map(|(l, r)| {
                row().w_full().center_y().gap(3.0)
                    .child(row().grow(1.0).justify_end().child(el().w(l).h(8.0).radius(2.0).fill(pri.alpha(0.85))))
                    .child(el().w(2.0).h(10.0).fill(bdr2))
                    .child(row().grow(1.0).justify_start().child(el().w(r).h(8.0).radius(2.0).fill(theme.success.base.alpha(0.85))))
            })),
        "chart-gauge-venn" => row()
            .w(124.0)
            .h(64.0)
            .padding(6.0)
            .gap(8.0)
            .center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(antd_rune::primitives::ConcentricRing::new(40.0, 6.0, pri, surf).build())
            .child(
                el().size(48.0, 34.0)
                    .child(el().pin(Some(2.0), Some(4.0), None, None).size(26.0, 26.0).radius(13.0).fill(pri.alpha(0.42)))
                    .child(el().pin(Some(18.0), Some(4.0), None, None).size(26.0, 26.0).radius(13.0).fill(theme.warning.base.alpha(0.42))),
            ),
        "chart-wordcloud-packing" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().pin(Some(14.0), Some(10.0), None, None).size(38.0, 38.0).radius(19.0).fill(pri.alpha(0.28)).border(1.0, pri.alpha(0.65)))
            .child(el().pin(Some(58.0), Some(12.0), None, None).size(28.0, 28.0).radius(14.0).fill(theme.success.base.alpha(0.32)))
            .child(el().pin(Some(88.0), Some(20.0), None, None).size(24.0, 24.0).radius(12.0).fill(theme.warning.base.alpha(0.35)))
            .child(el().pin(Some(54.0), Some(42.0), None, None).size(16.0, 16.0).radius(8.0).fill(theme.error.base.alpha(0.32))),
        "chart-sunburst-chord" => row()
            .w(124.0)
            .h(64.0)
            .padding(6.0)
            .gap(10.0)
            .center()
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                el().size(44.0, 44.0).center()
                    .child(antd_rune::primitives::ConcentricRing::new(42.0, 6.0, pri, surf).build())
                    .child(antd_rune::primitives::ConcentricRing::new(26.0, 5.0, theme.success.base, surf).build()),
            )
            .child(antd_rune::primitives::ConcentricRing::new(40.0, 4.0, theme.warning.base, surf).build()),
        "chart-tree-graphs" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(el().pin(Some(10.0), Some(30.0), None, None).size(86.0, 3.0).radius(1.5).fill(pri))
            .child(el().pin(Some(94.0), Some(22.0), None, None).size(22.0, 19.0).radius(4.0).fill(pri.alpha(0.24)).border(1.0, pri))
            .child(el().pin(Some(22.0), Some(10.0), None, None).size(24.0, 11.0).radius(3.0).fill(theme.success.base.alpha(0.3)))
            .child(el().pin(Some(52.0), Some(10.0), None, None).size(24.0, 11.0).radius(3.0).fill(theme.warning.base.alpha(0.3)))
            .child(el().pin(Some(32.0), Some(42.0), None, None).size(24.0, 11.0).radius(3.0).fill(theme.error.base.alpha(0.3)))
            .child(el().pin(Some(62.0), Some(42.0), None, None).size(24.0, 11.0).radius(3.0).fill(pri.alpha(0.3))),
        "chart-network-graph" => el()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                    rune::Shape::with_capacity(4)
                        .view_box(124.0, 64.0)
                        .segment([26.0, 22.0], [62.0, 32.0], 1.5, rune::LineCap::Round, bdr2)
                        .segment([62.0, 32.0], [98.0, 18.0], 1.5, rune::LineCap::Round, bdr2)
                        .segment([62.0, 32.0], [92.0, 48.0], 1.5, rune::LineCap::Round, bdr2)
                        .segment([26.0, 22.0], [38.0, 48.0], 1.5, rune::LineCap::Round, bdr2),
                ),
            )
            .child(el().pin(Some(19.0), Some(15.0), None, None).size(14.0, 14.0).radius(7.0).fill(pri))
            .child(el().pin(Some(54.0), Some(24.0), None, None).size(16.0, 16.0).radius(8.0).fill(theme.success.base))
            .child(el().pin(Some(92.0), Some(12.0), None, None).size(12.0, 12.0).radius(6.0).fill(theme.warning.base))
            .child(el().pin(Some(86.0), Some(42.0), None, None).size(12.0, 12.0).radius(6.0).fill(theme.error.base))
            .child(el().pin(Some(32.0), Some(42.0), None, None).size(12.0, 12.0).radius(6.0).fill(pri.alpha(0.7))),
        "chart-interactions" => row()
            .w(128.0)
            .h(64.0)
            .padding(6.0)
            .gap(6.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .center_y()
            .child(
                el().grow(1.0).h_full().radius(3.0).fill(fill3).child(
                    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                        rune::Shape::with_capacity(2)
                            .view_box(54.0, 52.0)
                            .stroke(vec![[4.0, 38.0], [18.0, 26.0], [32.0, 30.0], [50.0, 14.0]], 2.0, pri)
                            .segment([32.0, 8.0], [32.0, 44.0], 1.0, rune::LineCap::Butt, theme.color_text_secondary.alpha(0.55)),
                    ),
                ),
            )
            .child(
                row().grow(1.0).h_full().padding(4.0).gap(3.0).items_end().radius(3.0).fill(fill3)
                    .child(el().grow(1.0).h(16.0).radius(2.0).fill(pri.alpha(0.5)))
                    .child(el().grow(1.0).h(34.0).radius(2.0).fill(pri).border(1.5, theme.warning.base))
                    .child(el().grow(1.0).h(24.0).radius(2.0).fill(theme.success.base.alpha(0.7))),
            ),
        "dev-diff-viewer" => row()
            .w(126.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_rounded(5.0)
            .child(col().grow(1.0).h_full().padding(5.0).gap(4.0).fill(theme.error.base.alpha(0.10)).child(bar(42.0, 4.0, theme.error.base.alpha(0.6))).child(bar(36.0, 4.0, fill3)).child(bar(48.0, 4.0, theme.error.base.alpha(0.6))))
            .child(el().w(1.0).h_full().fill(bdr2))
            .child(col().grow(1.0).h_full().padding(5.0).gap(4.0).fill(theme.success.base.alpha(0.10)).child(bar(46.0, 4.0, theme.success.base.alpha(0.7))).child(bar(36.0, 4.0, fill3)).child(bar(40.0, 4.0, theme.success.base.alpha(0.7)))),
        "dev-log-viewer" => col()
            .w(126.0)
            .h(64.0)
            .padding(7.0)
            .gap(5.0)
            .radius(5.0)
            .fill(Color::srgb(0x141920))
            .children([Color::srgb(0x56D364), Color::srgb(0x79C0FF), Color::srgb(0xE3B341), Color::srgb(0xFF7B72), Color::srgb(0x56D364)].into_iter().map(|c| {
                row().gap(5.0).center_y().child(bar(18.0, 4.0, c)).child(bar(72.0, 4.0, Color::WHITE.alpha(0.28)))
            })),
        "dev-json-tree" => col()
            .w(124.0)
            .padding(7.0)
            .gap(4.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(row().gap(4.0).child(bar(24.0, 4.0, pri)).child(bar(16.0, 4.0, fill3)))
            .child(row().pl(10.0).gap(4.0).child(bar(22.0, 4.0, Color::srgb(0x722ED1))).child(bar(36.0, 4.0, theme.success.base.alpha(0.7))))
            .child(row().pl(10.0).gap(4.0).child(bar(18.0, 4.0, Color::srgb(0xFA8C16))).child(bar(26.0, 4.0, fill3)))
            .child(row().gap(4.0).child(bar(28.0, 4.0, pri)).child(bar(20.0, 4.0, fill3))),
        "dev-kv-editor" => col()
            .w(126.0)
            .padding(6.0)
            .gap(5.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children((0..3).map(|i| {
                row().gap(4.0).center_y()
                    .child(el().size(9.0, 9.0).radius(2.0).fill(pri))
                    .child(bar(34.0, 7.0, fill3))
                    .child(bar(56.0, 7.0, if i == 1 { theme.warning.base.alpha(0.35) } else { fill3 }))
            })),
        "dev-kanban" => row()
            .w(126.0)
            .h(64.0)
            .padding(5.0)
            .gap(4.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .children([(2, fill3), (3, theme.warning.base.alpha(0.18)), (1, fill3)].into_iter().map(|(n, bg)| {
                col().grow(1.0).h_full().padding(4.0).gap(4.0).radius(3.0).fill(bg)
                    .children((0..n).map(|_| el().w_full().h(11.0).radius(2.0).fill(surf).border(1.0, bdr2)))
            })),
        "dev-file-tree" => col()
            .w(122.0)
            .padding(6.0)
            .gap(5.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(row().gap(4.0).child(el().size(8.0, 8.0).radius(2.0).fill(theme.warning.base)).child(bar(42.0, 4.0, theme.color_text_secondary)))
            .child(row().pl(10.0).gap(4.0).child(bar(46.0, 4.0, fill3)).child(text("M").font(TextStyle::new(9.0, 700.0)).color(theme.warning.base)))
            .child(row().pl(10.0).gap(4.0).child(bar(38.0, 4.0, fill3)).child(text("A").font(TextStyle::new(9.0, 700.0)).color(theme.success.base)))
            .child(row().gap(4.0).child(bar(56.0, 4.0, fill3))),
        "dev-terminal" => col()
            .w(126.0)
            .h(64.0)
            .padding(7.0)
            .gap(4.0)
            .radius(5.0)
            .fill(Color::srgb(0x0D1117))
            .border(1.0, bdr2)
            .child(row().gap(4.0).child(text("$").font(TextStyle::new(9.0, 700.0)).color(Color::srgb(0x56D364))).child(bar(52.0, 4.0, Color::WHITE.alpha(0.45))))
            .child(bar(84.0, 4.0, Color::srgb(0x56D364).alpha(0.75)))
            .child(bar(66.0, 4.0, Color::srgb(0x79C0FF).alpha(0.6)))
            .child(row().gap(4.0).child(text("❯").font(TextStyle::new(9.0, 700.0)).color(Color::srgb(0x56D364))).child(el().size(4.0, 8.0).fill(Color::srgb(0x56D364).alpha(0.75)))),
        "dev-diagnostics" => col()
            .w(126.0)
            .h(64.0)
            .padding(6.0)
            .gap(4.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(row().gap(4.0).child(bar(20.0, 6.0, theme.error.base.alpha(0.6))).child(bar(20.0, 6.0, theme.warning.base.alpha(0.6))).child(bar(18.0, 6.0, pri.alpha(0.5))))
            .child(row().gap(4.0).center_y().child(el().size(6.0, 6.0).radius(3.0).fill(theme.error.base)).child(bar(78.0, 4.0, fill3)))
            .child(row().gap(4.0).center_y().child(el().size(6.0, 6.0).radius(3.0).fill(theme.warning.base)).child(bar(64.0, 4.0, fill3)))
            .child(row().gap(4.0).center_y().child(el().size(6.0, 6.0).radius(3.0).fill(pri)).child(bar(70.0, 4.0, fill3))),
        "dev-workbench" => col()
            .w(128.0)
            .h(72.0)
            .padding(4.0)
            .gap(3.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                row().grow(1.0).gap(3.0)
                    .child(el().w(8.0).h_full().radius(2.0).fill(pri.alpha(0.28)))
                    .child(el().w(24.0).h_full().radius(2.0).fill(fill3))
                    .child(
                        col().grow(1.0).h_full().gap(3.0)
                            .child(el().grow(1.2).w_full().radius(2.0).fill(theme.primary.bg))
                            .child(el().grow(1.0).w_full().radius(2.0).fill(Color::srgb(0x141920))),
                    ),
            )
            .child(el().w_full().h(7.0).radius(2.0).fill(fill3)),
        "blockly-workspace" => el()
            .w(130.0)
            .h(70.0)
            .radius(6.0)
            .fill(if theme.dark { Color::srgb(0x141920) } else { Color::srgb(0xF6F8FA) })
            .border(1.0, bdr2)
            .child(
                // Events Hat block (#FFAB19)
                el().pin(Some(12.0), Some(7.0), None, None)
                    .size(72.0, 14.0)
                    .radius(7.0)
                    .fill(Color::srgb(0xFFAB19))
                    .child(el().pin(Some(10.0), Some(4.0), None, None).size(32.0, 5.0).radius(2.5).fill(Color::srgb(0x141414).alpha(0.55))),
            )
            .child(
                // Loops C-block spine + top/bottom arms (#5BA55B)
                el().pin(Some(12.0), Some(20.0), None, None)
                    .size(12.0, 38.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x5BA55B)),
            )
            .child(
                el().pin(Some(12.0), Some(20.0), None, None)
                    .size(86.0, 12.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x5BA55B))
                    .child(el().pin(Some(42.0), Some(2.0), None, None).size(36.0, 8.0).radius(4.0).fill(Color::srgb(0x5B67A5))),
            )
            .child(
                // Nested Logic block (#5B80A5)
                el().pin(Some(28.0), Some(33.0), None, None)
                    .size(86.0, 11.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x5B80A5))
                    .child(el().pin(Some(50.0), Some(2.0), None, None).size(28.0, 7.0).radius(3.5).fill(Color::srgb(0xFFFFFF).alpha(0.8))),
            )
            .child(
                // Nested Hardware/IoT block (#00A4A6)
                el().pin(Some(28.0), Some(45.0), None, None)
                    .size(78.0, 11.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x00A4A6))
                    .child(el().pin(Some(10.0), Some(3.0), None, None).size(38.0, 5.0).radius(2.5).fill(Color::srgb(0xFFFFFF).alpha(0.75))),
            )
            .child(
                el().pin(Some(12.0), Some(56.0), None, None)
                    .size(74.0, 8.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x5BA55B)),
            ),
        _ => el()
            .w(130.0)
            .h(68.0)
            .radius(6.0)
            .fill(if theme.dark { Color::srgb(0x10141A) } else { Color::srgb(0xF6F8FA) })
            .border(1.0, bdr2)
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                    rune::Shape::with_capacity(2)
                        .view_box(130.0, 68.0)
                        .stroke(vec![[38.0, 22.0], [56.0, 22.0], [72.0, 46.0], [92.0, 46.0]], 2.0, pri)
                        .stroke(vec![[38.0, 46.0], [64.0, 46.0], [92.0, 22.0]], 1.5, theme.success.base),
                ),
            )
            .child(el().pin(Some(10.0), Some(12.0), None, None).size(28.0, 20.0).radius(4.0).fill(surf).border(1.5, pri))
            .child(el().pin(Some(10.0), Some(38.0), None, None).size(28.0, 20.0).radius(4.0).fill(surf).border(1.5, theme.success.base))
            .child(el().pin(Some(92.0), Some(12.0), None, None).size(28.0, 20.0).radius(4.0).fill(surf).border(1.5, Color::srgb(0xFA8C16)))
            .child(el().pin(Some(92.0), Some(38.0), None, None).size(28.0, 20.0).radius(4.0).fill(surf).border(1.5, Color::srgb(0x722ED1))),
    }
}
