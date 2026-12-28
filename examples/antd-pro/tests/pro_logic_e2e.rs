//! End-to-end interactive logic suite covering all 4 `antd-pro` routes.

#![forbid(unsafe_code)]

use antd_pro::{ProRoute, ProState, view};
use antd_rune::testing::RuneTestHarness;
use rune::Key;

fn click_text<S: 'static>(h: &mut RuneTestHarness<S>, label: &str) {
    let rect = h
        .elements()
        .into_iter()
        .find(|e| !e.exiting && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("expected live element with text `{label}`"))
        .rect;
    h.click_at(rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5);
}

fn pro_harness(route: ProRoute) -> RuneTestHarness<ProState> {
    let mut s = antd_pro::init_state();
    s.route = route;
    let mut h = RuneTestHarness::with_cx(s, |st, cx, _ui| view(st, cx), (1280.0, 860.0));
    h.set_wrap_ant_app(false);
    h.set_configure_cx(false);
    let store = h.store();
    let host = h.host();
    {
        let st = h.state_mut();
        st.store = store;
        st.host = host;
    }
    h.pump_rendered_frames(3, 1.0 / 60.0);
    h.settle_all();
    h
}

#[test]
fn dashboard_timeframe_switch() {
    let mut h = pro_harness(ProRoute::Dashboard);
    assert_eq!(h.state().timeframe, "24h");

    click_text(&mut h, "7d");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().timeframe, "7d");
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Window: 7d"))
    );

    click_text(&mut h, "30d");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().timeframe, "30d");
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("Window: 30d"))
    );

    click_text(&mut h, "24h");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().timeframe, "24h");
    h.assert_no_duplicate_keys();
}

#[test]
fn work_orders_status_filter_and_create_drawer() {
    let mut h = pro_harness(ProRoute::WorkOrders);
    assert_eq!(h.state().status_filter, "All");

    click_text(&mut h, "Running");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().status_filter, "Running");

    click_text(&mut h, "Pending");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().status_filter, "Pending");

    click_text(&mut h, "All");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().status_filter, "All");

    // Open New Work Order modal -> close with Escape
    h.click_key("pro-wo-toolbar/create");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().modal_open);
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(!h.state().modal_open);

    // Open Inspect Drawer -> close with Escape
    h.click_key("pro-inspect-WO-1042");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().drawer_order_id.as_deref(), Some("WO-1042"));
    h.press_key(Key::Escape);
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert!(h.state().drawer_order_id.is_none());
    h.assert_no_duplicate_keys();
}

#[test]
fn live_grid_1k_20k_row_count_toggle() {
    let mut h = pro_harness(ProRoute::LiveGrid);
    assert_eq!(h.state().grid_row_count, 20_000);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("20000 events"))
    );

    click_text(&mut h, "1,000 Events");
    h.pump_rendered_frames(3, 1.0 / 60.0);
    assert_eq!(h.state().grid_row_count, 1_000);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("1000 events"))
    );

    click_text(&mut h, "20,000 Events");
    h.pump_rendered_frames(3, 1.0 / 60.0);
    assert_eq!(h.state().grid_row_count, 20_000);
    assert!(
        h.elements()
            .into_iter()
            .any(|e| !e.exiting && e.text.as_deref() == Some("20000 events"))
    );
    h.assert_no_duplicate_keys();
}

#[test]
fn release_wizard_multi_step_next_and_prev() {
    let mut h = pro_harness(ProRoute::ReleaseWizard);
    assert_eq!(h.state().wizard_step, 0);
    assert!(h.find("wiz-body-0").is_some());

    h.click_key("pro-wiz-next0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().wizard_step, 1);
    assert!(h.find("wiz-body-1").is_some());
    let step2_texts: Vec<String> = h
        .elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.text)
        .collect();
    assert!(
        step2_texts.iter().any(|t| t == "Available")
            && step2_texts.iter().any(|t| t == "Canary Pool"),
        "expected untruncated Transfer headers 'Available' and 'Canary Pool' in {step2_texts:?}"
    );

    h.click_key("pro-wiz-publish");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().wizard_step, 2);
    assert!(h.find("pro-wiz-result").is_some());

    // Return back to step 0 via reset, advance to step 1, then step back with Previous
    h.click_key("pro-wiz-reset");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().wizard_step, 0);
    h.click_key("pro-wiz-next0");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().wizard_step, 1);
    h.click_key("pro-wiz-prev1");
    h.pump_rendered_frames(2, 1.0 / 60.0);
    assert_eq!(h.state().wizard_step, 0);
    assert!(h.find("wiz-body-0").is_some());
    h.assert_no_duplicate_keys();
}
