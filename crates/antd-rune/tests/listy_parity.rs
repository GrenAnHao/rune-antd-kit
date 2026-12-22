//! Headless `RuneTestHarness` 1:1 parity suite for Ant Design v6 `Listy` (`Data Display`).
#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::rc::Rc;

use antd_rune::data_display::listy::{
    Listy, ListyPart, ListyScrollAlign, ListyScrollTo, ScrollBarVisibility, array_move,
};
use antd_rune::prelude::*;
use antd_rune::testing::assertions::{assert_no_duplicate_keys, assert_no_sticky_mouse_focus};
use antd_rune::testing::drivers::{click_key, drag_and_cancel_with_escape, drag_key};
use antd_rune::testing::{RuneTestHarness, run_matrix};
use rune::{ElementInfo, Runtime, col, row, text};

fn find_el<S: 'static>(rt: &Runtime<S>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing live element `{key}`"))
}

fn try_el<S: 'static>(rt: &Runtime<S>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
}

#[test]
fn listy_non_virtual_auto_height_exact_row_metrics_and_tokens() {
    let view = |_: &(), cx: &UiCtx| {
        let auto_list = Listy::new(
            "auto",
            3,
            |i| format!("{i}").into(),
            |i, rcx| {
                let th = rcx.theme();
                let label = if i == 1 {
                    "Long wrapped description line that wraps onto multiple lines inside the non-virtual variable-height Listy container"
                } else {
                    "Short item"
                };
                text(label).font(th.font_base()).color(th.color_text).wrap().into()
            },
        )
        .group_text(|i| if i < 2 { "G0".into() } else { "G1".into() }, |gk| gk.to_owned())
        .build(cx);

        let custom_theme = ConfigProvider::new()
            .components(|c| {
                c.listy_item_padding_block = Some(6.0);
                c.listy_item_padding_inline = Some(20.0);
            })
            .resolve();
        let custom_cx = cx.with_theme(custom_theme);
        let tok_list = Listy::new(
            "tok",
            2,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Tok {i}")).font(rcx.theme().font_base()).into(),
        )
        .build(&custom_cx);

        col().w(300.0).gap(12.0).child(auto_list).child(tok_list)
    };

    let mut h = RuneTestHarness::new((), view, (420.0, 560.0));
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());

    let hdr = find_el(h.runtime(), "auto/grp-G0");
    let item0 = find_el(h.runtime(), "auto/item-0");
    let item1 = find_el(h.runtime(), "auto/item-1");
    let tok0 = find_el(h.runtime(), "tok/item-0");

    assert!((hdr.rect[3] - 38.0).abs() < 0.5, "group header height expected 38, got {}", hdr.rect[3]);
    assert!(hdr.border_color.is_none(), "group header should have no border");
    let theme = h.theme();
    let hdr_txt = h
        .runtime()
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some("G0"))
        .expect("missing group header text G0");
    assert_eq!(hdr_txt.text_color, Some(theme.color_text_tertiary), "default group_text should use colorTextTertiary");
    assert!((item0.rect[3] - 47.0).abs() < 0.5, "default item height expected 47, got {}", item0.rect[3]);
    assert!(item1.rect[3] > item0.rect[3] + 15.0, "wrapped item should auto-grow: {} vs {}", item1.rect[3], item0.rect[3]);
    assert!((tok0.rect[3] - 35.0).abs() < 0.5, "overridden padding 6*2 + 22 + 1 = 35, got {}", tok0.rect[3]);
    assert!(!h.runtime().animating());
}

#[test]
fn listy_virtual_10k_bounded_nodes_and_non_adjacent_sticky_groups() {
    let view = |_: &(), cx: &UiCtx| {
        let virt = Listy::new(
            "v10k",
            10_000,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Item {i}")).font(rcx.theme().font_base()).into(),
        )
        .virtual_scroll(true)
        .height(400.0)
        .build(cx);

        // Indices 0 and 2 belong to "A", index 1 belongs to "B": non-adjacent merge preserves first-seen A, B
        let labels = ["A1", "B1", "A2", "B2", "C1", "C2", "D1", "D2", "E1", "E2"];
        let grouped = Listy::new(
            "nonadj",
            labels.len(),
            |i| format!("{i}").into(),
            move |i, rcx| text(labels[i]).font(rcx.theme().font_base()).into(),
        )
        .height(140.0)
        .sticky(true)
        .group_text(
            move |i| labels[i].chars().next().unwrap_or('A').to_string(),
            |gk| format!("Group {gk}"),
        )
        .build(cx);

        col().w(480.0).gap(16.0).child(virt).child(grouped)
    };

    let mut h = RuneTestHarness::new((), view, (560.0, 640.0));
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());

    let v_nodes = h.runtime().elements().into_iter().filter(|e| {
        e.key.as_deref().is_some_and(|k| k.starts_with("v10k/"))
    }).count();
    assert!(v_nodes < 120, "10k virtual Listy mounted {v_nodes} nodes (expected < 120)");

    // Non-adjacent items 0 and 2 both sit under "A", strictly above "grp-B".
    let grp_a = find_el(h.runtime(), "nonadj/grp-A");
    let item0 = find_el(h.runtime(), "nonadj/item-0");
    let item2 = find_el(h.runtime(), "nonadj/item-2");
    let grp_b = find_el(h.runtime(), "nonadj/grp-B");
    let item1 = find_el(h.runtime(), "nonadj/item-1");
    assert!(grp_a.rect[1] < item0.rect[1] && item0.rect[1] < item2.rect[1] && item2.rect[1] < grp_b.rect[1]);
    assert!(grp_b.rect[1] < item1.rect[1]);
    assert!(!h.runtime().animating());
}

#[test]
fn listy_scroll_to_all_modes_repeated_seq_and_scroll_width() {
    #[derive(Clone, Default)]
    struct St {
        seq: u64,
        target: Option<ListyScrollTo>,
        last_scroll_y: Rc<RefCell<f32>>,
        near_bottom_hits: usize,
    }

    let view = |st: &St, cx: &UiCtx| {
        let log = Rc::clone(&st.last_scroll_y);
        let mut main_list = Listy::new(
            "sc",
            120,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Item {i}")).font(rcx.theme().font_base()).into(),
        )
        .virtual_scroll(true)
        .height(220.0)
        .scroll_width(900.0)
        .sticky(true)
        .group_text(|i| format!("G{}", i / 20), |gk| gk.to_owned())
        .on_scroll(move |pos| {
            *log.borrow_mut() = pos.offset[1];
        })
        .on_scroll_near_bottom(80.0, |s: &mut St| {
            s.near_bottom_hits += 1;
        });
        if let Some(ref tgt) = st.target
            && st.seq > 0
        {
            main_list = main_list.scroll_to(tgt.clone(), st.seq);
        }

        // Horizontal-only without `height`
        let h_only = Listy::new(
            "honly",
            3,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Wide {i}")).font(rcx.theme().font_base()).into(),
        )
        .scroll_width(820.0)
        .build(cx);

        let b1 = Button::new("Key100Top")
            .key("b-key100")
            .on_press(|s: &mut St| {
                s.seq += 1;
                s.target = Some(ListyScrollTo::key("100", ListyScrollAlign::Top, 0.0));
            })
            .build(cx);
        let b2 = Button::new("Grp1")
            .key("b-grp1")
            .on_press(|s: &mut St| {
                s.seq += 1;
                s.target = Some(ListyScrollTo::group_key("G1", ListyScrollAlign::Top, 0.0));
            })
            .build(cx);
        let b3 = Button::new("Pos")
            .key("b-pos")
            .on_press(|s: &mut St| {
                s.seq += 1;
                s.target = Some(ListyScrollTo::position(Some(240.0), Some(120.0)));
            })
            .build(cx);
        let b4 = Button::new("Top")
            .key("b-top")
            .on_press(|s: &mut St| {
                s.seq += 1;
                s.target = Some(ListyScrollTo::offset(0.0));
            })
            .build(cx);
        let b5 = Button::new("Bottom")
            .key("b-bot")
            .on_press(|s: &mut St| {
                s.seq += 1;
                s.target = Some(ListyScrollTo::key("119", ListyScrollAlign::Bottom, 0.0));
            })
            .build(cx);

        col()
            .w(500.0)
            .gap(10.0)
            .child(row().gap(6.0).child(b1).child(b2).child(b3).child(b4).child(b5))
            .child(main_list.build(cx))
            .child(h_only)
    };

    let mut h = RuneTestHarness::new(St::default(), view, (560.0, 620.0));
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());

    // Item 100 starts unmounted in virtual viewport
    assert!(try_el(h.runtime(), "sc/item-100").is_none());

    // seq=1 -> jump to unmounted item "100" Top, below sticky header height
    click_key(h.runtime_mut(), "b-key100");
    h.pump_until_idle(1.0 / 60.0, 30);
    let vp = find_el(h.runtime(), "sc");
    let item100 = find_el(h.runtime(), "sc/item-100");
    assert!(
        (item100.rect[1] - (vp.rect[1] + 38.0)).abs() <= 4.0,
        "item100 top {} should sit below 38px sticky header of vp top {}",
        item100.rect[1],
        vp.rect[1]
    );

    // seq=2 -> group "G1" Top
    click_key(h.runtime_mut(), "b-grp1");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(try_el(h.runtime(), "sc/grp-G1").is_some());

    // seq=3 -> position (left=120, top=240)
    click_key(h.runtime_mut(), "b-pos");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(*h.state().last_scroll_y.borrow() > 200.0);

    // seq=4 -> back to offset(0.0)
    click_key(h.runtime_mut(), "b-top");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(*h.state().last_scroll_y.borrow() < 2.0);

    // seq=5 -> bottom triggers near-bottom observer
    click_key(h.runtime_mut(), "b-bot");
    h.pump_until_idle(1.0 / 60.0, 30);
    assert!(h.state().near_bottom_hits >= 1, "expected on_scroll_near_bottom to fire");

    // Horizontal-only viewport keeps wide row width >= 820
    let wrow = find_el(h.runtime(), "honly/item-0");
    assert!(wrow.rect[2] >= 819.5, "horizontal-only row width {}", wrow.rect[2]);
    assert_no_sticky_mouse_focus(h.runtime());
}

#[test]
fn listy_drag_handle_rollback_commit_hoverable_parts_and_empty_i18n() {
    #[derive(Clone)]
    struct St {
        items: Vec<String>,
        hoverable: bool,
    }

    let view = |st: &St, cx: &UiCtx| {
        let items = st.items.clone();
        let drag_l = Listy::new(
            "dl",
            items.len(),
            move |i| items[i].clone().into(),
            {
                let items = st.items.clone();
                move |i, rcx| text(items[i].clone()).font(rcx.theme().font_base()).into()
            },
        )
        .drag_handle(true)
        .row_hoverable(st.hoverable)
        .on_reorder(|s: &mut St, f, t, _| array_move(&mut s.items, f, t))
        .build(cx);

        let styled = Listy::new(
            "sty",
            2,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Member {i}")).font(rcx.theme().font_base()).into(),
        )
        .group(
            |_| "Team".into(),
            |gk, _, rcx| {
                text(gk.to_owned())
                    .font(rcx.theme().font_strong())
                    .color(hex(0x1677FF))
                    .into()
            },
        )
        .map_part(ListyPart::Root, |el_in, _| el_in.border(1.0, hex(0x91CAFF)).border_layout())
        .map_part(ListyPart::GroupHeader, |el_in, _| el_in.fill(hex(0xE6F4FF)))
        .build(cx);

        let custom_empty_cx = ConfigProvider::new()
            .render_empty(|comp, rcx| {
                assert_eq!(comp, "Listy");
                text("Custom Listy Empty")
                    .key("custom-empty")
                    .color(rcx.theme().color_text)
                    .into()
            })
            .apply_to_ctx(cx);
        let empty_l = Listy::new(
            "emp",
            0,
            |i| format!("{i}").into(),
            |_, _| rune::el(),
        )
        .build(&custom_empty_cx);

        col().w(480.0).gap(12.0).child(drag_l).child(styled).child(empty_l)
    };

    let mut h = RuneTestHarness::new(
        St {
            items: vec!["Alpha".into(), "Beta".into(), "Gamma".into()],
            hoverable: true,
        },
        view,
        (560.0, 560.0),
    );
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());

    let row0 = find_el(h.runtime(), "dl/item-Alpha");
    assert!(row0.rect[2] >= 479.0, "drag-handle row must occupy full width: {}", row0.rect[2]);
    let sty_grp = find_el(h.runtime(), "sty/grp-Team");
    assert_eq!(sty_grp.fill, hex(0xE6F4FF), "GroupHeader fill override must apply");
    let sty_grp_txt = h
        .runtime()
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some("Team"))
        .expect("missing styled group title");
    assert_eq!(sty_grp_txt.text_color, Some(hex(0x1677FF)), "custom group title color must apply");
    assert!(try_el(h.runtime(), "custom-empty").is_some());

    // Mid-drag live pointer tracking + smooth sibling slide animation + Escape flyback
    let alpha_y0 = find_el(h.runtime(), "dl/item-Alpha").rect[1];
    let beta_y0 = find_el(h.runtime(), "dl/item-Beta").rect[1];
    let (hx, hy) = antd_rune::testing::drivers::key_center(h.runtime(), "dl/drag-h-Alpha");
    h.runtime_mut().pointer_move(hx, hy);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_down(hx, hy);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx, hy + 48.0);
    h.pump_frames(2, 1.0 / 60.0);
    let alpha_mid = find_el(h.runtime(), "dl/item-Alpha");
    let beta_mid = find_el(h.runtime(), "dl/item-Beta");
    assert!(
        alpha_mid.rect[1] > alpha_y0 + 35.0,
        "Dragged item Alpha must track pointer 1:1 while held: {alpha_y0} -> {}",
        alpha_mid.rect[1]
    );
    assert!(
        beta_mid.rect[1] < beta_y0 - 2.0 && beta_mid.rect[1] > alpha_y0 + 2.0,
        "Sibling Beta should animate smoothly partway toward Alpha's slot: alpha0={alpha_y0}, beta0={beta_y0}, mid={}",
        beta_mid.rect[1]
    );
    h.pump_until_idle(1.0 / 60.0, 30);
    let beta_held = find_el(h.runtime(), "dl/item-Beta").rect[1];
    assert!(
        (beta_held - alpha_y0).abs() < 2.0,
        "Sibling Beta must settle into displaced gap while held: expected ~{alpha_y0}, got {beta_held}"
    );
    let esc = rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    };
    h.runtime_mut().key(esc.clone());
    let _ = h.runtime_mut().key_up(esc);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(hx, hy + 48.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().items, vec!["Alpha", "Beta", "Gamma"]);
    assert!((find_el(h.runtime(), "dl/item-Alpha").rect[1] - alpha_y0).abs() < 1.0);
    assert!((find_el(h.runtime(), "dl/item-Beta").rect[1] - beta_y0).abs() < 1.0);

    // Commit reorder moves Alpha -> Beta cleanly
    drag_key(h.runtime_mut(), "dl/drag-h-Alpha", (0.0, 48.0), 4);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().items, vec!["Beta", "Alpha", "Gamma"]);

    // Theme matrix passes cleanly across Light/Dark x Standard/IdeDense x en-US/zh-CN
    let report = run_matrix(
        (520.0, 480.0),
        || (),
        |_, cx| {
            Listy::new(
                "mx",
                6,
                |i| format!("{i}").into(),
                |i, rcx| text(format!("Row {i}")).font(rcx.theme().font_base()).into(),
            )
            .sticky(true)
            .group_text(|i| format!("G{}", i / 3), |gk| gk.to_owned())
            .build(cx)
        },
        |hm, _| {
            hm.pump_until_idle(1.0 / 60.0, 30);
            assert_no_sticky_mouse_focus(hm.runtime());
            assert!(!hm.runtime().animating());
        },
    );
    assert_eq!(report.variants.len(), 8);
}

#[test]
fn listy_overlay_scrollbars_drag_track_click_escape_and_corner_clearance() {
    #[derive(Clone, Default)]
    struct St {
        last_pos: Rc<RefCell<(f32, f32)>>,
    }

    let view = |st: &St, cx: &UiCtx| {
        let log_v = Rc::clone(&st.last_pos);
        let both = Listy::new(
            "sb",
            40,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Row {i}")).font(rcx.theme().font_base()).into(),
        )
        .virtual_scroll(true)
        .height(200.0)
        .scroll_width(900.0)
        .on_scroll(move |pos| {
            *log_v.borrow_mut() = (pos.offset[0], pos.offset[1]);
        })
        .build(cx);

        let no_overflow = Listy::new(
            "nof",
            2,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Short {i}")).font(rcx.theme().font_base()).into(),
        )
        .height(200.0)
        .build(cx);

        let hidden = Listy::new(
            "hid",
            20,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Hid {i}")).font(rcx.theme().font_base()).into(),
        )
        .height(160.0)
        .show_scroll_bar(false)
        .build(cx);

        let bordered_l = Listy::new(
            "brd",
            12,
            |i| format!("{i}").into(),
            |i, rcx| text(format!("Brd {i}")).font(rcx.theme().font_base()).into(),
        )
        .height(160.0)
        .bordered(true)
        .show_scroll_bar(ScrollBarVisibility::Always)
        .build(cx);

        col()
            .w(400.0)
            .gap(12.0)
            .child(both)
            .child(no_overflow)
            .child(hidden)
            .child(bordered_l)
    };

    let mut h = RuneTestHarness::new(St::default(), view, (460.0, 800.0));
    h.runtime_mut().check_live_only(false);
    h.pump_until_idle(1.0 / 60.0, 60);
    assert_no_duplicate_keys(h.runtime());
    assert!(!h.runtime().animating());
    assert!(h.runtime().next_wake().is_none());

    // 1. Optional default (`sb`) starts hidden at idle with exact 8px + corner-clearance geometry,
    //    then reveals cleanly on hover with zero view commits.
    let area = find_el(h.runtime(), "sb/scroll-area");
    let vp = find_el(h.runtime(), "sb");
    let v_bar = find_el(h.runtime(), "sb/v-scrollbar");
    let v_thumb = find_el(h.runtime(), "sb/v-scrollbar-thumb");
    let h_bar = find_el(h.runtime(), "sb/h-scrollbar");
    assert!((v_bar.rect[2] - 8.0).abs() < 0.5, "v-scrollbar width {}", v_bar.rect[2]);
    assert!((v_bar.rect[3] - (vp.rect[3] - 8.0)).abs() < 0.5, "corner clearance v_len {} vs {}", v_bar.rect[3], vp.rect[3] - 8.0);
    assert!(v_thumb.rect[3] >= 20.0);
    assert!(v_bar.opacity <= 0.01 && h_bar.opacity <= 0.01, "Optional bars should stay hidden at rest: v={}, h={}", v_bar.opacity, h_bar.opacity);
    assert!((h_bar.rect[3] - 8.0).abs() < 0.5 && (h_bar.rect[2] - (vp.rect[2] - 8.0)).abs() < 0.5);

    // 2. Non-overflowing hides scrollbar (`0` opacity); `show_scroll_bar(false)` omits bars;
    //    `ScrollBarVisibility::Always` (`brd`) stays visible at rest & preserves outer height.
    let nof_bar = find_el(h.runtime(), "nof/v-scrollbar");
    assert!(nof_bar.opacity <= 0.01 && nof_bar.rect[3] <= 0.5);
    assert!(try_el(h.runtime(), "hid/v-scrollbar").is_none());
    let brd_root = find_el(h.runtime(), "brd/root");
    let brd_vp = find_el(h.runtime(), "brd");
    let brd_bar = find_el(h.runtime(), "brd/v-scrollbar");
    assert!(
        (brd_root.rect[3] - 160.0).abs() < 0.5,
        "brd/root outer height {} vs 160.0",
        brd_root.rect[3]
    );
    assert!(
        (brd_vp.rect[3] - 158.0).abs() < 0.5,
        "brd inner viewport height {} vs 158.0",
        brd_vp.rect[3]
    );
    assert!(
        (brd_bar.rect[3] - 158.0).abs() < 0.5 && brd_bar.opacity > 0.99,
        "brd/v-scrollbar height {} op={} vs 158.0",
        brd_bar.rect[3],
        brd_bar.opacity
    );

    // 3. Hover reveals `sb` bars with 0 commits; track click below thumb jumps once without
    //    entering drag mode on subsequent pointer_move.
    let commits_before = h.runtime().present_view_commits();
    h.runtime_mut().pointer_move(area.rect[0] + 40.0, area.rect[1] + 40.0);
    h.pump_frames(15, 1.0 / 60.0);
    assert!(find_el(h.runtime(), "sb/v-scrollbar").opacity > 0.99);
    assert!(find_el(h.runtime(), "sb/h-scrollbar").opacity > 0.99);

    let click_x = v_bar.rect[0] + 4.0;
    let click_y = v_bar.rect[1] + v_bar.rect[3] * 0.75;
    h.runtime_mut().pointer_move(click_x, click_y);
    h.pump_frames(2, 1.0 / 60.0);
    h.runtime_mut().pointer_down(click_x, click_y);
    h.pump_frames(2, 1.0 / 60.0);
    let y_after_down = h.state().last_pos.borrow().1;
    assert!(y_after_down > 50.0, "track click should jump scroll y: {y_after_down}");
    h.runtime_mut().pointer_move(click_x, click_y + 28.0);
    h.pump_frames(2, 1.0 / 60.0);
    let y_after_move = h.state().last_pos.borrow().1;
    assert!(
        (y_after_move - y_after_down).abs() < 1.0,
        "track click must NOT drag on move while pressed: {y_after_down} -> {y_after_move}"
    );
    h.runtime_mut().pointer_up(click_x, click_y + 28.0);
    h.pump_frames(15, 1.0 / 60.0);

    // 4. Thumb drag with Escape rollback keeps saved offset, then committed drag moves y & x
    let before_drag = h.state().last_pos.borrow().1;
    drag_and_cancel_with_escape(h.runtime_mut(), "sb/v-scrollbar-thumb", (0.0, -40.0), 4);
    assert!((h.state().last_pos.borrow().1 - before_drag).abs() < 1.0, "Escape cancel should roll back scroll y");

    drag_key(h.runtime_mut(), "sb/v-scrollbar-thumb", (0.0, -35.0), 4);
    assert!(h.state().last_pos.borrow().1 < before_drag - 10.0, "v thumb drag up should decrease scroll y");

    drag_key(h.runtime_mut(), "sb/h-scrollbar-thumb", (80.0, 0.0), 4);
    assert!(h.state().last_pos.borrow().0 > 50.0, "h thumb drag should increase scroll x: {:?}", *h.state().last_pos.borrow());

    // 5. Leaving scroll area fades bars out past 3s hold; wheel scroll without hover reveals briefly then auto-hides
    h.runtime_mut().pointer_move(area.rect[0] + 10.0, area.rect[1] + area.rect[3] + 5.0);
    h.pump_frames(2, 1.0 / 60.0);
    for _ in 0..22 {
        let _ = h.step(0.2);
    }
    assert!(find_el(h.runtime(), "sb/v-scrollbar").opacity <= 0.01);
    assert!(find_el(h.runtime(), "sb/h-scrollbar").opacity <= 0.01);

    h.runtime_mut().wheel_xy(area.rect[0] + 60.0, area.rect[1] + 60.0, 0.0, -60.0);
    h.pump_frames(12, 1.0 / 60.0);
    assert!(find_el(h.runtime(), "sb/v-scrollbar").opacity > 0.5, "wheel scroll should temporarily reveal v-scrollbar");
    for _ in 0..22 {
        let _ = h.step(0.2);
    }
    assert!(find_el(h.runtime(), "sb/v-scrollbar").opacity <= 0.01, "3s hold must auto-hide v-scrollbar");

    let commits_after = h.runtime().present_view_commits();
    assert_eq!(commits_after, commits_before, "scrollbar track/thumb interactions must cause zero view commits");
    assert_no_sticky_mouse_focus(h.runtime());
    for _ in 0..30 {
        if !h.runtime().animating() && h.runtime().next_wake().is_none() {
            break;
        }
        let _ = h.step(1.0 / 60.0);
    }
    assert!(!h.runtime().animating());
    assert!(
        h.runtime().next_wake().is_none(),
        "expected next_wake == None, got {:?}",
        h.runtime().next_wake()
    );
}

#[test]
fn listy_whole_row_drag_sorting_cursor_animation_rollback_and_commit() {
    struct St {
        items: Vec<String>,
    }

    let view = |st: &St, cx: &UiCtx| {
        let items = st.items.clone();
        Listy::new(
            "dlw",
            items.len(),
            move |i| items[i].clone().into(),
            {
                let items = st.items.clone();
                move |i, rcx| {
                    text(items[i].clone())
                        .font(rcx.theme().font_base())
                        .selectable(true)
                        .into()
                }
            },
        )
        .draggable(true)
        .on_reorder(|s: &mut St, f, t, _| array_move(&mut s.items, f, t))
        .build(cx)
    };

    let mut h = RuneTestHarness::new(
        St {
            items: vec!["Alpha".into(), "Beta".into(), "Gamma".into()],
        },
        view,
        (520.0, 400.0),
    );
    h.pump_until_idle(1.0 / 60.0, 60);

    let alpha_y0 = find_el(h.runtime(), "dlw/item-Alpha").rect[1];
    let beta_y0 = find_el(h.runtime(), "dlw/item-Beta").rect[1];
    let txt_rect = h
        .runtime()
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some("Alpha"))
        .expect("missing Alpha text")
        .rect;
    let (hx, hy) = (txt_rect[0] + txt_rect[2] * 0.5, txt_rect[1] + txt_rect[3] * 0.5);

    h.runtime_mut().pointer_move(hx, hy);
    h.pump_frames(1, 1.0 / 60.0);
    assert_eq!(h.runtime().cursor(), rune::Cursor::Grab);

    h.runtime_mut().pointer_down(hx, hy);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_move(hx, hy + 48.0);
    h.pump_frames(2, 1.0 / 60.0);
    assert_eq!(h.runtime().cursor(), rune::Cursor::Grabbing);

    let alpha_mid = find_el(h.runtime(), "dlw/item-Alpha");
    let beta_mid = find_el(h.runtime(), "dlw/item-Beta");
    assert!(alpha_mid.raised, "Dragged whole Listy item must raise()");
    assert!(
        alpha_mid.rect[1] > alpha_y0 + 35.0,
        "Dragged item Alpha must track pointer 1:1: {alpha_y0} -> {}",
        alpha_mid.rect[1]
    );
    assert!(
        beta_mid.rect[1] < beta_y0 - 2.0 && beta_mid.rect[1] > alpha_y0 + 2.0,
        "Sibling Beta must ease smoothly partway toward Alpha's slot: alpha0={alpha_y0}, beta0={beta_y0}, mid={}",
        beta_mid.rect[1]
    );

    h.pump_until_idle(1.0 / 60.0, 30);
    let beta_held = find_el(h.runtime(), "dlw/item-Beta").rect[1];
    assert!(
        (beta_held - alpha_y0).abs() < 2.0,
        "Sibling Beta must settle into displaced gap while held: expected ~{alpha_y0}, got {beta_held}"
    );

    let esc = rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    };
    h.runtime_mut().key(esc.clone());
    let _ = h.runtime_mut().key_up(esc);
    h.pump_frames(1, 1.0 / 60.0);
    h.runtime_mut().pointer_up(hx, hy + 48.0);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().items, vec!["Alpha", "Beta", "Gamma"]);
    assert!((find_el(h.runtime(), "dlw/item-Alpha").rect[1] - alpha_y0).abs() < 1.0);
    assert!((find_el(h.runtime(), "dlw/item-Beta").rect[1] - beta_y0).abs() < 1.0);

    drag_key(h.runtime_mut(), "dlw/item-Alpha", (0.0, 48.0), 4);
    h.pump_until_idle(1.0 / 60.0, 30);
    assert_eq!(h.state().items, vec!["Beta", "Alpha", "Gamma"]);
    assert_no_duplicate_keys(h.runtime());
}
