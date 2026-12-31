//! Schematic `140px` miniatures for all Tier-2 Native Desktop Suites.

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Color, El, TextStyle, col, el, row, text};

use crate::miniatures::bar;

#[inline(never)]
pub fn mini_desktop(slug: &str, cx: &UiCtx, theme: &AntTheme) -> El {
    let (pri, pri_bg, pri_bdr) = (theme.primary.base, theme.primary.bg, theme.primary.border);
    let (fill2, fill3, bdr, bdr2, surf) = (
        theme.color_fill_secondary,
        theme.color_fill_tertiary,
        theme.color_border,
        theme.color_border_secondary,
        theme.color_bg_container,
    );
    match slug {
        "desktop-window-chrome" => col()
            .w(122.0)
            .h(72.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                row()
                    .w_full()
                    .h(18.0)
                    .px(6.0)
                    .fill(fill3)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .gap(3.0)
                            .center_y()
                            .child(el().w(6.0).h(6.0).radius(3.0).fill(theme.error.base))
                            .child(el().w(6.0).h(6.0).radius(3.0).fill(theme.warning.base))
                            .child(el().w(6.0).h(6.0).radius(3.0).fill(theme.success.base)),
                    )
                    .child(bar(42.0, 3.5, theme.color_text_tertiary))
                    .child(el().w(10.0).h(4.0).radius(2.0).fill(pri_bdr)),
            )
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .padding(8.0)
                    .gap(6.0)
                    .child(bar(64.0, 4.5, fill2))
                    .child(bar(94.0, 4.0, fill3))
                    .child(bar(76.0, 4.0, fill3)),
            ),
        "desktop-context-menu" => col()
            .w(106.0)
            .padding(5.0)
            .gap(3.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .child(
                row()
                    .w_full()
                    .h(16.0)
                    .px(6.0)
                    .radius(3.0)
                    .fill(pri_bg)
                    .center_y()
                    .justify_between()
                    .child(bar(44.0, 3.5, pri))
                    .child(text("⌘C").font(TextStyle::new(8.5, 500.0)).color(theme.primary.text)),
            )
            .child(
                row()
                    .w_full()
                    .h(14.0)
                    .px(6.0)
                    .center_y()
                    .justify_between()
                    .child(bar(38.0, 3.5, fill2))
                    .child(AntIcon::new(&icons::RIGHT).size(8.0).color(theme.color_text_tertiary).build(cx)),
            )
            .child(el().w_full().h(1.0).fill(bdr2))
            .child(row().w_full().h(14.0).px(6.0).center_y().child(bar(52.0, 3.5, fill2))),
        "desktop-command-palette" => col()
            .w(122.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, pri_bdr)
            .clip_soft(0.0)
            .child(
                row()
                    .w_full()
                    .h(20.0)
                    .px(6.0)
                    .gap(5.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(AntIcon::new(&icons::SEARCH).size(10.0).color(pri).build(cx))
                            .child(bar(46.0, 3.5, fill2)),
                    )
                    .child(
                        el().px(4.0)
                            .h(12.0)
                            .radius(2.5)
                            .fill(fill3)
                            .center()
                            .child(text("⌘K").font(TextStyle::new(8.0, 600.0)).color(theme.color_text_secondary)),
                    ),
            )
            .child(
                col()
                    .padding(5.0)
                    .gap(4.0)
                    .child(el().w_full().h(14.0).px(5.0).radius(3.0).fill(pri_bg).center_y().child(bar(58.0, 3.5, pri)))
                    .child(el().w_full().h(12.0).px(5.0).center_y().child(bar(48.0, 3.5, fill2))),
            ),
        "desktop-file-picker" => col()
            .w(118.0)
            .h(70.0)
            .padding(8.0)
            .gap(6.0)
            .radius(6.0)
            .fill(fill3)
            .border(1.0, bdr)
            .center()
            .child(AntIcon::new(&icons::FOLDER_OPEN).size(20.0).color(pri).build(cx))
            .child(bar(66.0, 4.0, theme.color_text_tertiary))
            .child(
                row()
                    .gap(4.0)
                    .center_y()
                    .child(el().w(44.0).h(12.0).radius(3.0).fill(surf).border(1.0, bdr2))
                    .child(el().w(24.0).h(12.0).radius(3.0).fill(pri)),
            ),
        "desktop-data-grid" => col()
            .w(124.0)
            .h(72.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                row()
                    .w_full()
                    .h(16.0)
                    .fill(fill3)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .child(el().w(28.0).h_full().fill(pri_bg).border_sides([0.0, 1.0, 0.0, 0.0], pri_bdr).center().child(bar(14.0, 3.0, pri)))
                    .child(el().grow(1.0).h_full().px(6.0).center_y().child(bar(36.0, 3.0, theme.color_text_tertiary)))
                    .child(el().w(24.0).h_full().border_sides([0.0, 0.0, 0.0, 1.0], bdr2).center().child(bar(12.0, 3.0, theme.color_text_tertiary))),
            )
            .children((0..3).map(|i| {
                let row_bg = if i == 1 { pri_bg } else { surf };
                row()
                    .w_full()
                    .grow(1.0)
                    .fill(row_bg)
                    .border_sides([0.0, 0.0, if i < 2 { 1.0 } else { 0.0 }, 0.0], bdr2)
                    .child(el().w(28.0).h_full().border_sides([0.0, 1.0, 0.0, 0.0], bdr2).center().child(bar(14.0, 3.0, if i == 1 { pri } else { fill2 })))
                    .child(el().grow(1.0).h_full().px(6.0).center_y().child(bar(if i == 1 { 48.0 } else { 38.0 }, 3.0, if i == 1 { pri } else { fill2 })))
                    .child(el().w(24.0).h_full().border_sides([0.0, 0.0, 0.0, 1.0], bdr2).center().child(bar(10.0, 3.0, fill2)))
            })),
        "desktop-dock-workspace" => row()
            .w(122.0)
            .h(72.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                col()
                    .w(32.0)
                    .h_full()
                    .fill(fill3)
                    .padding(6.0)
                    .gap(5.0)
                    .child(bar(18.0, 3.5, fill2))
                    .child(bar(14.0, 3.0, fill2))
                    .child(bar(18.0, 3.0, fill2)),
            )
            .child(el().w(2.0).h_full().fill(pri))
            .child(
                col()
                    .grow(1.0)
                    .h_full()
                    .child(
                        row()
                            .w_full()
                            .h(14.0)
                            .px(5.0)
                            .gap(4.0)
                            .fill(fill3)
                            .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                            .center_y()
                            .child(el().w(22.0).h(8.0).radius(2.0).fill(pri))
                            .child(el().w(20.0).h(8.0).radius(2.0).fill(fill2)),
                    )
                    .child(el().w_full().grow(1.0).padding(6.0).child(bar(50.0, 4.0, pri_bdr)))
                    .child(el().w_full().h(20.0).px(6.0).fill(fill3).border_sides([1.0, 0.0, 0.0, 0.0], bdr2).center_y().child(bar(44.0, 3.0, fill2))),
            ),
        "desktop-floating-block" => col()
            .center()
            .gap(6.0)
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(
                        el().px(7.0)
                            .h(18.0)
                            .radius(9.0)
                            .fill(pri_bg)
                            .border(1.0, pri_bdr)
                            .center()
                            .child(text("+1").font(TextStyle::new(10.0, 600.0)).color(pri)),
                    )
                    .child(AntIcon::new(&icons::HEART).size(13.0).color(theme.error.base).build(cx)),
            )
            .child(
                el().w(74.0)
                    .h(24.0)
                    .radius(5.0)
                    .fill(pri)
                    .center()
                    .child(AntIcon::new(&icons::LIKE).size(13.0).color(Color::WHITE).build(cx)),
            ),
        "desktop-property-grid" => col()
            .w(124.0)
            .h(74.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                row()
                    .w_full()
                    .h(15.0)
                    .px(6.0)
                    .gap(4.0)
                    .fill(fill3)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .center_y()
                    .child(AntIcon::new(&icons::SEARCH).size(9.0).color(theme.color_text_tertiary).build(cx))
                    .child(bar(56.0, 3.0, fill2)),
            )
            .children((0..3).map(|i| {
                row()
                    .w_full()
                    .grow(1.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .child(el().w(44.0).h_full().px(5.0).border_sides([0.0, 1.0, 0.0, 0.0], bdr2).center_y().child(bar(28.0, 3.0, if i == 1 { pri } else { fill2 })))
                    .child(
                        el().grow(1.0).h_full().px(5.0).center_y().child(if i == 0 {
                            el().w(18.0).h(8.0).radius(4.0).fill(pri)
                        } else if i == 1 {
                            bar(38.0, 4.0, pri_bdr)
                        } else {
                            el().w(12.0).h(8.0).radius(2.0).fill(theme.warning.base)
                        }),
                    )
            }))
            .child(el().w_full().h(12.0).px(5.0).fill(fill3).center_y().child(bar(72.0, 2.5, theme.color_text_quaternary))),
        "desktop-compare-preview-sliders" => col()
            .center()
            .gap(8.0)
            .child(
                el().w(122.0)
                    .h(48.0)
                    .radius(5.0)
                    .fill(theme.color_bg_layout)
                    .border(1.0, bdr2)
                    .clip_x()
                    .clip_y()
                    .child(el().pin(Some(0.0), Some(0.0), None, Some(0.0)).w(61.0).fill(pri_bg))
                    .child(el().pin(Some(60.0), Some(0.0), None, Some(0.0)).w(2.0).fill(pri))
                    .child(
                        el().pin(Some(54.0), Some(17.0), None, None)
                            .child(ConcentricRing::new(14.0, 2.0, pri, surf).build()),
                    ),
            )
            .child(
                el().w(116.0)
                    .h(12.0)
                    .center_y()
                    .child(el().w_full().h(4.0).radius(2.0).fill(fill2))
                    .child(el().pin(Some(0.0), Some(4.0), None, None).w(48.0).h(4.0).radius(2.0).fill(pri))
                    .child(el().pin(Some(42.0), Some(0.0), None, None).child(ConcentricRing::new(12.0, 2.0, pri, surf).build())),
            ),
        "desktop-time-bar" => row()
            .w(124.0)
            .h(64.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_x()
            .clip_y()
            .child(
                col()
                    .w(28.0)
                    .h_full()
                    .border_sides([0.0, 1.0, 0.0, 0.0], bdr2)
                    .child(el().w_full().h(16.0).fill(fill3).border_sides([0.0, 0.0, 1.0, 0.0], bdr2).px(4.0).center_y().child(bar(14.0, 2.5, theme.color_text_tertiary)))
                    .child(el().w_full().h(16.0).fill(pri_bg).border_sides([0.0, 0.0, 1.0, 0.0], bdr2).px(4.0).center_y().child(bar(18.0, 3.0, pri)))
                    .child(el().w_full().h(16.0).border_sides([0.0, 0.0, 1.0, 0.0], bdr2).px(4.0).center_y().child(bar(16.0, 3.0, fill2)))
                    .child(el().w_full().grow(1.0).px(4.0).center_y().child(bar(18.0, 3.0, fill2))),
            )
            .child(
                col()
                    .grow(1.0)
                    .h_full()
                    .child(
                        row()
                            .w_full()
                            .h(16.0)
                            .px(6.0)
                            .gap(12.0)
                            .fill(fill3)
                            .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                            .items_end()
                            .children([9.0, 4.5, 9.0, 4.5, 9.0].into_iter().map(|h| el().w(1.5).h(h).fill(theme.color_text_tertiary))),
                    )
                    .child(
                        el().w_full()
                            .grow(1.0)
                            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(16.0).fill(pri_bg.alpha(0.45)).border_sides([0.0, 0.0, 1.0, 0.0], bdr2))
                            .child(el().pin(Some(0.0), Some(16.0), Some(0.0), None).h(16.0).border_sides([0.0, 0.0, 1.0, 0.0], bdr2))
                            .child(el().pin(Some(8.0), Some(3.0), None, None).w(32.0).h(10.0).radius(2.0).fill(theme.error.base.alpha(0.42)))
                            .child(el().pin(Some(24.0), Some(19.0), None, None).w(44.0).h(10.0).radius(2.0).fill(pri.alpha(0.42)))
                            .child(el().pin(Some(42.0), Some(35.0), None, None).w(36.0).h(10.0).radius(2.0).fill(theme.success.base.alpha(0.42)))
                            .child(el().pin(Some(52.0), Some(-16.0), None, Some(0.0)).w(2.0).fill(pri)),
                    ),
            ),
        "desktop-magnifier-screenshot" => el()
            .w(122.0)
            .h(72.0)
            .radius(5.0)
            .fill(Color::BLACK.alpha(0.28))
            .border(1.0, bdr)
            .clip_x()
            .clip_y()
            .child(
                el().pin(Some(14.0), Some(12.0), None, None)
                    .size(72.0, 44.0)
                    .fill(surf)
                    .border(1.5, pri)
                    .child(el().pin(Some(-3.0), Some(-3.0), None, None).size(6.0, 6.0).fill(pri))
                    .child(el().pin(None, None, Some(-3.0), Some(-3.0)).size(6.0, 6.0).fill(pri)),
            )
            .child(
                el().pin(Some(80.0), Some(30.0), None, None)
                    .child(
                        ConcentricRing::new(32.0, 2.5, pri, pri_bg)
                            .child(el().w(12.0).h(1.0).fill(pri))
                            .build(),
                    ),
            ),
        "desktop-ribbon" => col()
            .w(124.0)
            .h(74.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                row()
                    .w_full()
                    .h(18.0)
                    .px(6.0)
                    .gap(8.0)
                    .fill(fill3)
                    .border_sides([0.0, 0.0, 1.0, 0.0], bdr2)
                    .items_end()
                    .child(col().gap(3.0).child(bar(22.0, 3.0, pri)).child(el().w(22.0).h(2.0).fill(pri)))
                    .child(col().pb(4.0).child(bar(22.0, 3.0, fill2)))
                    .child(col().pb(4.0).child(bar(18.0, 3.0, fill2))),
            )
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .px(6.0)
                    .py(6.0)
                    .gap(6.0)
                    .center_y()
                    .child(el().w(24.0).h(36.0).radius(3.0).fill(pri_bg).border(1.0, pri_bdr))
                    .child(col().gap(4.0).child(bar(30.0, 6.0, fill2)).child(bar(26.0, 6.0, fill3)).child(bar(32.0, 6.0, fill3)))
                    .child(el().w(1.0).h(38.0).fill(bdr2))
                    .child(el().w(22.0).h(36.0).radius(3.0).fill(fill3)),
            ),
        "desktop-mermaid" => el()
            .w(124.0)
            .h(72.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_x()
            .clip_y()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(4)
                            .view_box(124.0, 72.0)
                            .stroke(vec![[42.0, 36.0], [58.0, 20.0], [74.0, 20.0]], 1.5, pri_bdr)
                            .stroke(vec![[42.0, 36.0], [58.0, 52.0], [74.0, 52.0]], 1.5, bdr),
                    ),
            )
            .child(
                el().pin(Some(10.0), Some(25.0), None, None)
                    .w(34.0)
                    .h(22.0)
                    .radius(4.0)
                    .fill(pri_bg)
                    .border(1.0, pri)
                    .center()
                    .child(bar(18.0, 3.5, pri)),
            )
            .child(
                el().pin(Some(72.0), Some(9.0), None, None)
                    .w(40.0)
                    .h(22.0)
                    .radius(4.0)
                    .fill(theme.success.bg)
                    .border(1.0, theme.success.border)
                    .center()
                    .child(bar(22.0, 3.5, theme.success.base)),
            )
            .child(
                el().pin(Some(72.0), Some(41.0), None, None)
                    .w(40.0)
                    .h(22.0)
                    .radius(4.0)
                    .fill(fill3)
                    .border(1.0, bdr)
                    .center()
                    .child(bar(20.0, 3.5, fill2)),
            ),
        "desktop-markdown" => col()
            .w(124.0)
            .h(72.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .padding(8.0)
            .gap(5.0)
            .child(bar(56.0, 5.0, pri))
            .child(bar(96.0, 3.0, fill2))
            .child(bar(78.0, 3.0, fill3))
            .child(
                el().w_full()
                    .h(20.0)
                    .radius(3.0)
                    .fill(fill3)
                    .border(1.0, bdr2)
                    .px(6.0)
                    .center_y()
                    .child(row().gap(4.0).child(bar(22.0, 3.0, theme.success.base)).child(bar(44.0, 3.0, fill2))),
            )
            .child(
                row()
                    .gap(4.0)
                    .child(bar(28.0, 6.0, pri_bg))
                    .child(bar(28.0, 6.0, fill3)),
            ),
        "signal-dsp-lab" => col()
            .w(128.0)
            .h(68.0)
            .padding(5.0)
            .gap(4.0)
            .radius(5.0)
            .fill(Color::srgb(0x0B1016))
            .border(1.0, Color::srgb(0x243445))
            .child(
                row()
                    .grow(1.0)
                    .gap(4.0)
                    .child(el().grow(1.0).h_full().radius(2.0).fill(Color::srgb(0x132232)).border(1.0, Color::srgb(0xFADB14).alpha(0.5)))
                    .child(el().grow(1.0).h_full().radius(2.0).fill(Color::srgb(0x132232)).border(1.0, Color::srgb(0x36CFC9).alpha(0.5))),
            )
            .child(
                row()
                    .grow(1.0)
                    .gap(4.0)
                    .child(el().grow(1.0).h_full().radius(2.0).fill(Color::srgb(0x21918C).alpha(0.55)))
                    .child(el().grow(1.0).h_full().radius(2.0).fill(Color::srgb(0x162230)).border(1.0, Color::srgb(0x73D13D).alpha(0.5))),
            ),
        "signal-spectrum-fft" => el()
            .w(124.0)
            .h(62.0)
            .radius(5.0)
            .fill(Color::srgb(0x0B1016))
            .border(1.0, Color::srgb(0x243445))
            .clip_x()
            .clip_y()
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(2)
                            .view_box(124.0, 62.0)
                            .stroke(
                                vec![
                                    [4.0, 52.0], [16.0, 50.0], [26.0, 12.0], [34.0, 48.0],
                                    [52.0, 26.0], [60.0, 50.0], [78.0, 34.0], [88.0, 51.0], [120.0, 52.0],
                                ],
                                1.8,
                                Color::srgb(0x36CFC9),
                            )
                            .stroke(
                                vec![
                                    [4.0, 46.0], [26.0, 10.0], [52.0, 22.0], [78.0, 30.0], [120.0, 46.0],
                                ],
                                1.0,
                                Color::srgb(0xFAAD14).alpha(0.8),
                            ),
                    ),
            ),
        "signal-spectrogram" => col()
            .w(124.0)
            .h(62.0)
            .radius(5.0)
            .fill(Color::srgb(0x440154))
            .border(1.0, Color::srgb(0x243445))
            .clip_x()
            .clip_y()
            .children([
                Color::srgb(0x3B528B),
                Color::srgb(0x21918C),
                Color::srgb(0x5EC962),
                Color::srgb(0xFDE725),
            ].into_iter().enumerate().map(|(i, c)| {
                el().w_full().grow(1.0).child(el().w(30.0 + i as f32 * 22.0).h_full().fill(c.alpha(0.78)))
            })),
        "signal-logic-analyzer" => col()
            .w(124.0)
            .h(62.0)
            .padding(6.0)
            .gap(4.0)
            .radius(5.0)
            .fill(Color::srgb(0x0B1016))
            .border(1.0, Color::srgb(0x243445))
            .child(
                row()
                    .gap(3.0)
                    .child(el().w(26.0).h(10.0).radius(2.0).fill(Color::srgb(0x52C41A)))
                    .child(el().w(38.0).h(10.0).radius(2.0).fill(Color::srgb(0xFAAD14)))
                    .child(el().w(36.0).h(10.0).radius(2.0).fill(Color::srgb(0x1677FF))),
            )
            .child(el().w_full().h(1.5).fill(Color::srgb(0xFADB14)))
            .child(el().w_full().h(1.5).fill(Color::srgb(0x36CFC9)))
            .child(el().w_full().h(10.0).radius(2.0).fill(Color::srgb(0x9254DE).alpha(0.5))),
        "signal-bode-rf" => row()
            .w(124.0)
            .h(62.0)
            .padding(5.0)
            .gap(4.0)
            .radius(5.0)
            .fill(Color::srgb(0x0B1016))
            .border(1.0, Color::srgb(0x243445))
            .child(
                el().grow(1.0)
                    .h_full()
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(2)
                            .view_box(54.0, 52.0)
                            .stroke(vec![[2.0, 12.0], [20.0, 14.0], [36.0, 26.0], [52.0, 44.0]], 1.6, Color::srgb(0x36CFC9))
                            .stroke(vec![[2.0, 16.0], [24.0, 24.0], [40.0, 42.0], [52.0, 48.0]], 1.4, Color::srgb(0xFFA940)),
                    ),
            )
            .child(
                el().w(44.0)
                    .h_full()
                    .radius(3.0)
                    .border(1.0, Color::srgb(0x243445))
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(4)
                            .view_box(44.0, 52.0)
                            .rounded_rect([10.0, 12.0, 5.0, 5.0], 2.5, Color::srgb(0x4096FF))
                            .rounded_rect([28.0, 12.0, 5.0, 5.0], 2.5, Color::srgb(0x4096FF))
                            .rounded_rect([10.0, 32.0, 5.0, 5.0], 2.5, Color::srgb(0x4096FF))
                            .rounded_rect([28.0, 32.0, 5.0, 5.0], 2.5, Color::srgb(0x4096FF)),
                    ),
            ),
        "signal-plot-canvas" => el()
            .w(124.0)
            .h(62.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_x()
            .clip_y()
            .child(el().pin(Some(31.0), Some(0.0), None, Some(0.0)).w(1.0).fill(bdr2))
            .child(el().pin(Some(62.0), Some(0.0), None, Some(0.0)).w(1.0).fill(bdr2))
            .child(el().pin(Some(93.0), Some(0.0), None, Some(0.0)).w(1.0).fill(bdr2))
            .child(el().pin(Some(0.0), Some(31.0), Some(0.0), None).h(1.0).fill(bdr2))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(2)
                            .view_box(124.0, 62.0)
                            .stroke(
                                vec![
                                    [4.0, 44.0], [22.0, 20.0], [38.0, 38.0], [56.0, 14.0],
                                    [74.0, 42.0], [92.0, 18.0], [110.0, 34.0], [120.0, 24.0],
                                ],
                                2.0,
                                pri,
                            ),
                    ),
            )
            .child(el().pin(Some(74.0), Some(0.0), None, Some(0.0)).w(1.0).fill(theme.warning.base)),
        "desktop-video-player" => col()
            .w(124.0)
            .h(74.0)
            .radius(6.0)
            .fill(Color::srgb(0x0B0F17))
            .border(1.0, bdr2)
            .clip_soft(0.0)
            .child(
                el().w_full()
                    .grow(1.0)
                    .center()
                    .child(
                        el().w(24.0)
                            .h(24.0)
                            .radius(12.0)
                            .fill(pri)
                            .center()
                            .child(
                                AntIcon::new(&icons::PLAY_CIRCLE)
                                    .size(13.0)
                                    .color(Color::WHITE)
                                    .build(cx),
                            ),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .px(7.0)
                    .py(5.0)
                    .gap(4.0)
                    .fill(Color::srgb(0x111827))
                    .child(
                        row()
                            .w_full()
                            .h(3.0)
                            .radius(1.5)
                            .fill(Color::WHITE.alpha(0.24))
                            .child(el().w(58.0).h(3.0).radius(1.5).fill(pri)),
                    )
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .center_y()
                            .child(
                                row()
                                    .gap(4.0)
                                    .center_y()
                                    .child(bar(14.0, 3.0, Color::WHITE.alpha(0.85)))
                                    .child(bar(18.0, 2.5, Color::WHITE.alpha(0.45))),
                            )
                            .child(
                                row()
                                    .gap(4.0)
                                    .center_y()
                                    .child(bar(10.0, 3.0, pri_bdr))
                                    .child(bar(8.0, 3.0, Color::WHITE.alpha(0.55))),
                            ),
                    ),
            ),
        "signal-audio-waveform" => el()
            .w(124.0)
            .h(62.0)
            .radius(5.0)
            .fill(surf)
            .border(1.0, bdr2)
            .px(8.0)
            .center_y()
            .child(
                row()
                    .w_full()
                    .gap(3.0)
                    .center_y()
                    .justify_center()
                    .children(
                        [10.0, 22.0, 34.0, 18.0, 40.0, 28.0, 44.0, 24.0, 32.0, 16.0, 36.0, 20.0, 12.0, 26.0, 14.0]
                            .into_iter()
                            .enumerate()
                            .map(|(i, h)| {
                                let c = if i < 7 { pri } else { pri_bdr };
                                el().w(3.5).h(h).radius(1.75).fill(c)
                            }),
                    ),
            )
            .child(el().pin(Some(58.0), Some(0.0), None, Some(0.0)).w(2.0).fill(pri)),
        "signal-oscilloscope" => el()
            .w(124.0)
            .h(62.0)
            .radius(5.0)
            .fill(Color::srgb(0x0B1016))
            .border(1.0, Color::srgb(0x243445))
            .clip_x()
            .clip_y()
            .child(el().pin(Some(0.0), Some(31.0), Some(0.0), None).h(1.0).fill(Color::srgb(0x3A4F63).alpha(0.5)))
            .child(el().pin(Some(62.0), Some(0.0), None, Some(0.0)).w(1.0).fill(Color::srgb(0x3A4F63).alpha(0.5)))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .shape(
                        rune::Shape::with_capacity(2)
                            .view_box(124.0, 62.0)
                            .stroke(
                                vec![
                                    [4.0, 32.0], [18.0, 12.0], [34.0, 12.0], [48.0, 50.0],
                                    [64.0, 50.0], [78.0, 12.0], [94.0, 12.0], [108.0, 50.0], [120.0, 32.0],
                                ],
                                1.8,
                                Color::srgb(0xFADB14),
                            )
                            .stroke(
                                vec![
                                    [4.0, 42.0], [22.0, 22.0], [34.0, 42.0], [56.0, 34.0],
                                    [68.0, 22.0], [82.0, 42.0], [104.0, 32.0], [120.0, 38.0],
                                ],
                                1.6,
                                Color::srgb(0x36CFC9),
                            ),
                    ),
            ),
        _ => col()
            .center()
            .gap(6.0)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(el().w(7.0).h(7.0).radius(3.5).fill(PresetColor::Orange.seed()))
                    .child(el().w(8.0).h(5.0).radius(2.0).fill(PresetColor::Magenta.seed()))
                    .child(el().w(6.0).h(6.0).radius(3.0).fill(PresetColor::Cyan.seed()))
                    .child(el().w(8.0).h(5.0).radius(2.0).fill(PresetColor::Gold.seed())),
            )
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .child(el().w(6.0).h(6.0).radius(1.5).fill(PresetColor::Green.seed()))
                    .child(AntIcon::new(&icons::FIRE).size(22.0).color(pri).build(cx))
                    .child(el().w(6.0).h(6.0).radius(3.0).fill(PresetColor::Purple.seed())),
            ),
    }
}
