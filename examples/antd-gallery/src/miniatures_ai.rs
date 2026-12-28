//! Schematic `140px` miniatures for the **AI & Chat Workbench** overview cards.

use antd_rune::icons::{self, AntIcon};
use antd_rune::prelude::*;
use rune::{El, TextStyle, col, el, row, text};

use crate::miniatures::bar;

#[inline(never)]
pub fn mini_ai(slug: &str, cx: &UiCtx, theme: &AntTheme) -> El {
    let (pri, pri_bg, pri_bdr) = (theme.primary.base, theme.primary.bg, theme.primary.border);
    let (fill2, fill3, bdr2, surf) = (
        theme.color_fill_secondary,
        theme.color_fill_tertiary,
        theme.color_border_secondary,
        theme.color_bg_container,
    );
    match slug {
        "ai-workbench" => row()
            .w(132.0)
            .h(78.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_rounded(6.0)
            .child(
                col()
                    .w(18.0)
                    .h_full()
                    .py(6.0)
                    .gap(5.0)
                    .items_center()
                    .fill(fill3)
                    .border_sides([0.0, 1.0, 0.0, 0.0], bdr2)
                    .child(el().size(8.0, 8.0).radius(4.0).fill(pri))
                    .child(el().size(8.0, 8.0).radius(2.0).fill(fill2))
                    .child(el().size(8.0, 8.0).radius(2.0).fill(fill2)),
            )
            .child(
                col()
                    .w(28.0)
                    .h_full()
                    .padding(5.0)
                    .gap(4.0)
                    .border_sides([0.0, 1.0, 0.0, 0.0], bdr2)
                    .child(bar(18.0, 4.0, fill3))
                    .child(bar(18.0, 3.5, pri_bdr))
                    .child(bar(14.0, 3.5, fill2)),
            )
            .child(
                col()
                    .grow(1.0)
                    .h_full()
                    .padding(6.0)
                    .justify_between()
                    .child(
                        col()
                            .gap(4.0)
                            .child(row().justify_end().child(bar(36.0, 10.0, pri_bg)))
                            .child(bar(48.0, 14.0, fill3)),
                    )
                    .child(el().w_full().h(14.0).radius(4.0).border(1.0, pri_bdr)),
            ),
        "ai-chat" => col()
            .w(122.0)
            .gap(7.0)
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(4.0)
                    .center_y()
                    .child(el().w(62.0).h(18.0).radius(6.0).fill(pri_bg).border(1.0, pri_bdr).center().child(bar(40.0, 3.5, pri)))
                    .child(el().size(14.0, 14.0).radius(7.0).fill(pri_bdr)),
            )
            .child(
                row()
                    .w_full()
                    .gap(4.0)
                    .center_y()
                    .child(el().size(14.0, 14.0).radius(7.0).fill(fill2))
                    .child(el().w(82.0).h(26.0).radius(6.0).fill(fill3).border(1.0, bdr2).padding(5.0).child(col().gap(3.0).child(bar(56.0, 3.0, fill2)).child(bar(38.0, 3.0, fill2)))),
            ),
        "ai-composer" => col()
            .w(124.0)
            .h(62.0)
            .padding(8.0)
            .radius(8.0)
            .fill(surf)
            .border(1.0, pri_bdr)
            .justify_between()
            .child(
                col()
                    .gap(4.0)
                    .child(row().gap(4.0).child(el().w(34.0).h(10.0).radius(3.0).fill(fill3)).child(el().w(26.0).h(10.0).radius(3.0).fill(fill3)))
                    .child(bar(78.0, 3.5, fill2)),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(row().gap(4.0).child(bar(10.0, 10.0, fill3)).child(bar(10.0, 10.0, fill3)))
                    .child(el().size(16.0, 16.0).radius(8.0).fill(pri).center().child(AntIcon::new(&icons::SEND).size(8.0).color(rune::Color::WHITE).build(cx))),
            ),
        "ai-thought-chain" => col()
            .w(122.0)
            .padding(8.0)
            .gap(6.0)
            .radius(6.0)
            .fill(fill3)
            .border(1.0, bdr2)
            .children([
                (theme.success.base, 54.0),
                (pri, 68.0),
                (fill2, 42.0),
            ].into_iter().map(|(c, w)| {
                row()
                    .gap(6.0)
                    .center_y()
                    .child(el().size(10.0, 10.0).radius(5.0).fill(c))
                    .child(bar(w, 4.0, theme.color_text_tertiary))
            })),
        "ai-welcome" => col()
            .w(124.0)
            .gap(6.0)
            .items_center()
            .child(el().size(22.0, 22.0).radius(6.0).fill(pri_bg).border(1.0, pri_bdr).center().child(AntIcon::new(&icons::BULB).size(12.0).color(theme.primary.text).build(cx)))
            .child(bar(62.0, 4.5, theme.color_text_secondary))
            .child(
                row()
                    .w_full()
                    .gap(5.0)
                    .child(el().grow(1.0).h(24.0).radius(4.0).fill(surf).border(1.0, bdr2).center().child(bar(28.0, 3.0, fill2)))
                    .child(el().grow(1.0).h(24.0).radius(4.0).fill(surf).border(1.0, bdr2).center().child(bar(28.0, 3.0, fill2))),
            ),
        "ai-code-snippet" => col()
            .w(124.0)
            .gap(6.0)
            .child(
                col()
                    .w_full()
                    .radius(5.0)
                    .fill(fill3)
                    .border(1.0, bdr2)
                    .child(row().w_full().h(14.0).px(6.0).border_sides([0.0, 0.0, 1.0, 0.0], bdr2).justify_between().center_y().child(bar(22.0, 3.0, pri)).child(AntIcon::new(&icons::COPY).size(8.0).color(theme.color_text_tertiary).build(cx)))
                    .child(col().padding(6.0).gap(3.0).child(bar(74.0, 3.0, fill2)).child(bar(52.0, 3.0, pri_bdr))),
            )
            .child(
                row()
                    .w_full()
                    .h(18.0)
                    .px(6.0)
                    .radius(4.0)
                    .fill(surf)
                    .border(1.0, bdr2)
                    .justify_between()
                    .center_y()
                    .child(text("$ cargo add").font(TextStyle::new(8.0, 500.0).mono()).color(theme.color_text_secondary))
                    .child(AntIcon::new(&icons::CHECK).size(8.0).color(theme.success.text).build(cx)),
            ),
        "ai-workbench-primitives" => col()
            .w(122.0)
            .gap(7.0)
            .items_center()
            .child(
                row()
                    .gap(5.0)
                    .child(el().size(20.0, 20.0).radius(4.0).fill(pri_bg).center().child(AntIcon::new(&icons::SEARCH).size(10.0).color(theme.primary.text).build(cx)))
                    .child(el().size(20.0, 20.0).radius(4.0).fill(fill3).center().child(AntIcon::new(&icons::EDIT).size(10.0).color(theme.color_text_secondary).build(cx)))
                    .child(el().size(20.0, 20.0).radius(4.0).fill(surf).border(1.0, bdr2).center().child(AntIcon::new(&icons::STAR).size(10.0).color(theme.warning.text).build(cx))),
            )
            .child(el().w(96.0).h(16.0).radius(8.0).fill(surf).border(1.0, bdr2).px(6.0).center_y().child(row().gap(4.0).center_y().child(el().w(34.0).h(4.0).radius(2.0).fill(pri)).child(bar(28.0, 3.0, fill2)))),
        _ => row()
            .w(124.0)
            .h(70.0)
            .radius(6.0)
            .fill(surf)
            .border(1.0, bdr2)
            .clip_rounded(6.0)
            .child(
                col()
                    .w(24.0)
                    .h_full()
                    .py(8.0)
                    .gap(6.0)
                    .items_center()
                    .fill(fill3)
                    .border_sides([0.0, 1.0, 0.0, 0.0], bdr2)
                    .child(el().size(10.0, 10.0).radius(3.0).fill(pri))
                    .child(el().size(10.0, 10.0).radius(3.0).fill(fill2)),
            )
            .child(el().grow(1.0).h_full())
            .child(
                col()
                    .w(42.0)
                    .h_full()
                    .padding(6.0)
                    .gap(4.0)
                    .fill(fill3)
                    .border_sides([0.0, 0.0, 0.0, 1.0], bdr2)
                    .child(bar(24.0, 4.0, fill2))
                    .child(bar(28.0, 3.0, pri_bdr)),
            ),
    }
}
