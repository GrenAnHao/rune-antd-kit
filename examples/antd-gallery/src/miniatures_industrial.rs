//! Schematic `140px` miniatures for the **Industrial & SCADA** overview cards.

use antd_rune::prelude::*;
use rune::{Color, El, TextStyle, col, el, row, text};

use crate::miniatures::bar;

#[inline(never)]
pub fn mini_industrial(slug: &str, cx: &UiCtx, theme: &AntTheme) -> El {
    let _ = cx;
    let (pri, bdr2, surf, fill3) = (
        theme.primary.base,
        theme.color_border_secondary,
        theme.color_bg_container,
        theme.color_fill_tertiary,
    );
    match slug {
        "ind-scada-dashboard" => col()
            .w(132.0)
            .h(78.0)
            .padding(6.0)
            .gap(5.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(row().gap(4.0).center_y().child(el().size(6.0, 6.0).radius(3.0).fill(theme.success.base)).child(el().size(6.0, 6.0).radius(3.0).fill(theme.warning.base)).child(bar(44.0, 4.0, theme.error.base.alpha(0.6))))
            .child(
                row()
                    .grow(1.0)
                    .gap(5.0)
                    .child(el().grow(1.0).h_full().radius(3.0).fill(fill3).border(1.0, bdr2))
                    .child(el().w(26.0).h_full().radius(3.0).fill(pri.alpha(0.22)).border(1.0, pri.alpha(0.6))),
            )
            .child(row().gap(3.0).children((0..8).map(|i| el().grow(1.0).h(8.0).radius(2.0).fill(if i % 3 == 0 { theme.success.base } else { fill3 })))),
        "ind-realtime-trend" => col()
            .w(128.0)
            .h(68.0)
            .padding(6.0)
            .gap(5.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                el().w_full()
                    .h(40.0)
                    .radius(3.0)
                    .fill(Color::srgb(0x0D131A))
                    .child(el().pin(Some(0.0), Some(14.0), Some(0.0), None).h(1.0).fill(theme.warning.base.alpha(0.75)))
                    .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).inert().shape(
                        rune::Shape::with_capacity(2)
                            .view_box(116.0, 40.0)
                            .stroke(vec![[2.0, 30.0], [24.0, 18.0], [46.0, 26.0], [72.0, 12.0], [96.0, 22.0], [114.0, 16.0]], 1.8, Color::srgb(0xFA8C16))
                            .stroke(vec![[2.0, 34.0], [32.0, 28.0], [64.0, 30.0], [90.0, 24.0], [114.0, 26.0]], 1.5, Color::srgb(0x52C41A)),
                    )),
            )
            .child(row().gap(6.0).child(bar(28.0, 4.0, Color::srgb(0xFA8C16))).child(bar(28.0, 4.0, Color::srgb(0x52C41A)))),
        "ind-gauges-levels" => row()
            .gap(12.0)
            .center_y()
            .child(
                antd_rune::primitives::ConcentricRing::new(50.0, 6.0, theme.success.base, surf)
                    .child(text("72").font(theme.font_tabular(11.0)).color(theme.color_text))
                    .build(),
            )
            .child(
                el().w(24.0)
                    .h(52.0)
                    .radius(7.0)
                    .fill(fill3)
                    .border(1.0, theme.color_border)
                    .clip_rounded(7.0)
                    .child(el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(34.0).fill(pri))
                    .child(el().pin(Some(0.0), Some(10.0), Some(0.0), None).h(1.5).fill(theme.error.base)),
            ),
        "ind-status-alarms" => col()
            .w(126.0)
            .gap(8.0)
            .child(
                row()
                    .gap(8.0)
                    .justify_center()
                    .children([theme.success.base, theme.info.base, theme.warning.base, theme.error.base].into_iter().map(|c| {
                        el().size(14.0, 14.0).radius(7.0).fill(c)
                    })),
            )
            .child(
                row()
                    .w_full()
                    .h(26.0)
                    .px(8.0)
                    .gap(6.0)
                    .radius(4.0)
                    .fill(theme.error.base.alpha(0.14))
                    .border_sides([1.0, 1.0, 1.0, 3.0], theme.error.base)
                    .center_y()
                    .child(bar(48.0, 4.0, theme.error.base))
                    .child(bar(24.0, 8.0, surf)),
            ),
        "ind-readouts-knobs" => row()
            .gap(10.0)
            .center_y()
            .child(
                el().px(8.0)
                    .py(6.0)
                    .radius(4.0)
                    .fill(Color::srgb(0x0D131A))
                    .child(text("128.4").font(theme.font_tabular(12.0)).color(Color::srgb(0x40F29A))),
            )
            .child(
                antd_rune::primitives::ConcentricRing::new(40.0, 4.0, pri, fill3)
                    .child(el().w(3.0).h(10.0).radius(1.5).fill(pri))
                    .build(),
            ),
        "ind-mechanical-switches" => row()
            .gap(8.0)
            .center_y()
            .child(
                el().w(24.0)
                    .h(48.0)
                    .radius(4.0)
                    .fill(fill3)
                    .border(1.0, bdr2)
                    .child(el().pin(Some(3.0), Some(14.0), Some(3.0), None).h(10.0).radius(2.0).fill(theme.error.base)),
            )
            .child(
                el().w(16.0)
                    .h(48.0)
                    .radius(4.0)
                    .fill(fill3)
                    .border(1.0, bdr2)
                    .child(el().pin(Some(2.0), Some(18.0), Some(2.0), None).h(8.0).radius(2.0).fill(pri)),
            )
            .child(
                antd_rune::primitives::ConcentricRing::new(38.0, 4.0, theme.warning.base, surf)
                    .child(el().w(14.0).h(4.0).radius(2.0).fill(theme.color_text))
                    .build(),
            ),
        "ind-pid-mimics" => row()
            .gap(6.0)
            .center_y()
            .child(
                row()
                    .gap(3.0)
                    .items_end()
                    .h(42.0)
                    .child(el().w(10.0).h(28.0).radius(2.0).fill(theme.success.base))
                    .child(el().w(10.0).h(34.0).radius(2.0).fill(pri))
                    .child(el().w(10.0).h(22.0).radius(2.0).fill(Color::srgb(0xFA8C16))),
            )
            .child(el().w(20.0).h(6.0).radius(3.0).fill(pri.alpha(0.65)))
            .child(
                el().size(28.0, 28.0)
                    .radius(14.0)
                    .fill(theme.success.base.alpha(0.22))
                    .border(1.5, theme.success.base)
                    .center()
                    .child(el().size(8.0, 8.0).radius(4.0).fill(theme.success.base)),
            ),
        "ind-bargraph-thermometer" => row()
            .gap(12.0)
            .items_end()
            .child(
                col()
                    .gap(2.0)
                    .padding(4.0)
                    .radius(4.0)
                    .fill(Color::srgb(0x0D131A))
                    .children([theme.error.base, theme.warning.base, theme.success.base, theme.success.base, theme.success.base].into_iter().map(|c| {
                        el().w(18.0).h(6.0).radius(1.5).fill(c)
                    })),
            )
            .child(
                col()
                    .items_center()
                    .child(el().w(8.0).h(34.0).radius(4.0).fill(fill3).child(el().pin(Some(2.0), None, Some(2.0), Some(0.0)).h(22.0).radius(2.0).fill(Color::srgb(0xF5222D))))
                    .child(el().mt(-4.0).size(16.0, 16.0).radius(8.0).fill(Color::srgb(0xF5222D))),
            ),
        "ind-compass-power" => row()
            .gap(10.0)
            .center_y()
            .child(
                el().size(42.0, 42.0)
                    .radius(21.0)
                    .fill(Color::srgb(0x1677C8))
                    .clip_rounded(21.0)
                    .child(el().pin(Some(0.0), Some(21.0), Some(0.0), Some(0.0)).fill(Color::srgb(0x7C4A22)))
                    .child(el().pin(Some(0.0), Some(20.0), Some(0.0), None).h(2.0).fill(Color::WHITE)),
            )
            .child(
                antd_rune::primitives::ConcentricRing::new(42.0, 5.0, theme.success.base, surf)
                    .child(text("SYNC").font(TextStyle::new(7.5, 700.0)).color(theme.success.base))
                    .build(),
            ),
        _ => row()
            .gap(10.0)
            .center_y()
            .child(
                el().size(44.0, 44.0)
                    .radius(22.0)
                    .fill(Color::srgb(0xFADB14))
                    .center()
                    .child(el().size(28.0, 28.0).radius(14.0).fill(Color::srgb(0xE03131)).center().child(text("S").font(TextStyle::new(10.0, 800.0)).color(Color::WHITE))),
            )
            .child(
                col()
                    .gap(4.0)
                    .child(row().gap(3.0).children([true, false, true, true].into_iter().map(|on| el().size(10.0, 12.0).radius(2.0).fill(if on { theme.success.base } else { fill3 }))))
                    .child(row().gap(3.0).children([false, true, false, true].into_iter().map(|on| el().size(10.0, 12.0).radius(2.0).fill(if on { theme.success.base } else { fill3 })))),
            ),
    }
}
