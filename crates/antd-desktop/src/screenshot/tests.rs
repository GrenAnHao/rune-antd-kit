use std::cell::RefCell;

use rune::{Key, col, el, text};

use antd_primitives::testing::RuneTestHarness;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::ThemeConfig;

use super::*;

#[derive(Default)]
struct SsState {
    confirmed: RefCell<Vec<CropRect>>,
    copied: RefCell<Vec<CropRect>>,
    cancelled: RefCell<usize>,
}

#[test]
fn screenshot_draw_resize_escape_rollback_and_enter_confirm() {
    let mut h = RuneTestHarness::with_config(
        SsState::default(),
        |_, cx| {
            col().child(el().key("launch-btn").focusable(true).child(text("Start"))).child(
                ScreenshotOverlay::new("ss")
                    .default_open(true)
                    .focus_return("launch-btn")
                    .on_confirm::<SsState>(|s, r, _| s.confirmed.borrow_mut().push(r))
                    .build(cx),
            )
        },
        (600.0, 420.0),
        ThemeConfig::default(),
        AntLocale::en_us(),
    );
    h.pump_frames(2, 0.016);
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/dimmer-full")));

    // Draw (100, 100) -> (400, 300) => 300x200 selection
    let rt = h.runtime_mut();
    rt.pointer_move(100.0, 100.0);
    let _ = rt.frame(0.016);
    rt.pointer_down(100.0, 100.0);
    let _ = rt.frame(0.016);
    for i in 1..=4 {
        let t = i as f32 / 4.0;
        rt.pointer_move(100.0 + 300.0 * t, 100.0 + 200.0 * t);
        let _ = rt.frame(0.016);
    }
    rt.pointer_up(400.0, 300.0);
    h.pump_frames(2, 0.016);

    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/dimmer-top")));
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/dimmer-bottom")));
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/dimmer-left")));
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/dimmer-right")));
    assert_eq!(h.elements().into_iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("ss/handle-"))).count(), 8);

    // Drag SE handle +50px width -> 350x200
    h.drag_key("ss/handle-se", (50.0, 0.0), 4);
    h.pump_frames(2, 0.016);
    let sel = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ss/selection")).unwrap();
    assert!((sel.rect[2] - 350.0).abs() < 2.0, "expected width 350, got {}", sel.rect[2]);
    assert!((sel.rect[3] - 200.0).abs() < 2.0, "expected height 200, got {}", sel.rect[3]);

    // Single-step Escape during handle drag rolls back resize without closing overlay.
    h.drag_and_cancel_with_escape("ss/handle-se", (-120.0, 0.0), 4);
    h.pump_frames(2, 0.016);
    assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("ss/overlay")));
    let sel2 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("ss/selection")).unwrap();
    assert!((sel2.rect[2] - 350.0).abs() < 2.0);

    // Enter confirms final rect and closes overlay -> 0-FPS idle.
    h.press_key(Key::Enter);
    let _ = h.pump_until_idle(0.016, 60);
    assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("ss/overlay")));
    let confirmed = h.state().confirmed.borrow().last().copied().unwrap();
    assert!((confirmed.x - 100.0).abs() < 2.0 && (confirmed.width - 350.0).abs() < 2.0 && (confirmed.height - 200.0).abs() < 2.0);
    assert!(!h.animating());
    assert!(h.next_wake().is_none());
}

#[test]
fn screenshot_locale_switch_copy_to_host_and_cancel() {
    let mut h = RuneTestHarness::with_config(
        SsState::default(),
        |_, cx| {
            ScreenshotOverlay::new("ss2")
                .default_open(true)
                .default_selection(Some(CropRect::new(60.0, 60.0, 200.0, 120.0)))
                .on_copy::<SsState>(|s, r, _| s.copied.borrow_mut().push(r))
                .on_cancel::<SsState>(|s, _| *s.cancelled.borrow_mut() += 1)
                .build(cx)
        },
        (480.0, 320.0),
        ThemeConfig::default(),
        AntLocale::zh_cn(),
    );
    h.pump_frames(2, 0.016);

    let texts_zh: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts_zh.iter().any(|t| t == "完成"));
    assert!(texts_zh.iter().any(|t| t == "取消"));

    h.set_locale(AntLocale::en_us());
    h.pump_frames(2, 0.016);
    let texts_en: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(texts_en.iter().any(|t| t == "Capture"));
    assert!(texts_en.iter().any(|t| t == "Cancel"));

    h.click_key("ss2/copy-btn");
    let _ = h.pump_until_idle(0.016, 60);
    assert_eq!(h.state().copied.borrow().len(), 1);
    assert_eq!(h.host().clipboard_text().as_deref(), Some("200x120@(60,60)"));
}
