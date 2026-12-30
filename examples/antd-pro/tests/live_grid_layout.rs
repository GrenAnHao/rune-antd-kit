#![forbid(unsafe_code)]

use antd_pro::{ProRoute, ProState, view};
use antd_rune::testing::RuneTestHarness;
use antd_rune::{AntLocale, DensityProfile};

fn pro_harness_route(
    route: ProRoute,
    viewport: (f32, f32),
    density: DensityProfile,
    locale: AntLocale,
) -> RuneTestHarness<ProState> {
    let mut s = antd_pro::init_state();
    s.route = route;
    s.density = density;
    s.compact = density.is_compact();
    s.locale = locale;
    let mut h = RuneTestHarness::with_cx(s, |st, cx, _ui| view(st, cx), viewport);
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

fn pro_harness(
    viewport: (f32, f32),
    density: DensityProfile,
    locale: AntLocale,
) -> RuneTestHarness<ProState> {
    pro_harness_route(ProRoute::LiveGrid, viewport, density, locale)
}

fn rect_of(h: &RuneTestHarness<ProState>, key: &str) -> [f32; 4] {
    h.elements()
        .into_iter()
        .find(|e| !e.exiting && e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("expected live element `{key}`"))
        .rect
}

#[test]
fn live_grid_viewport_aligns_to_exact_7_rows_and_latency_header_fits() {
    let densities = [
        DensityProfile::Standard,
        DensityProfile::Compact,
        DensityProfile::DesktopCompact,
        DensityProfile::IdeDense,
    ];
    let locales = [AntLocale::en_us(), AntLocale::zh_cn()];

    for density in densities {
        for loc in &locales {
            let tag = loc.lang_tag();
            let h = pro_harness((1280.0, 900.0), density, loc.clone());
            h.assert_no_duplicate_keys();

            assert!(
                h.elements()
                    .into_iter()
                    .all(|e| e.exiting || e.key.as_deref() != Some("pro-live-grid-h-gutter")),
                "[{density:?} / {tag}] unexpected horizontal scrollbar gutter mounted at 1280px"
            );

            let vp_rect = rect_of(&h, "pro-live-grid-viewport");
            let row_h = 38.0_f32;
            let visible_rows = vp_rect[3] / row_h;
            assert!(
                (visible_rows - 7.0).abs() < 0.02,
                "[{density:?} / {tag}] expected exact 7.00 visible rows, got {visible_rows:.4} (vp_h={:.2})",
                vp_rect[3]
            );

            // All 7 visible rows (EVT-000001..=EVT-000007) must sit completely inside the viewport
            // above the pinned TOTAL summary row.
            let pinned_rect = rect_of(&h, "pro-live-grid-pinned-bottom-rows");
            for idx in 1..=7 {
                let alt_key = antd_rune::desktop::grid_row_element_key("pro-live-grid", &format!("EVT-{idx:06}"));
                let row_key = format!("{alt_key}-center");
                let r = h
                    .elements()
                    .into_iter()
                    .find(|e| {
                        !e.exiting
                            && (e.key.as_deref() == Some(row_key.as_str())
                                || e.key.as_deref() == Some(alt_key.as_str()))
                    })
                    .unwrap_or_else(|| panic!("[{density:?} / {tag}] missing row {idx}"))
                    .rect;
                assert!(
                    r[1] + r[3] <= vp_rect[1] + vp_rect[3] + 0.5
                        && r[1] + r[3] <= pinned_rect[1] + 0.5,
                    "[{density:?} / {tag}] row {idx} clipped at bottom: row={r:?} vp={vp_rect:?} pinned={pinned_rect:?}"
                );
            }

            // Latency column header title must be wide enough to display full header without ellipsis.
            let lat_cell = rect_of(&h, "pro-live-grid-hdr-cell-latency");
            assert!(
                lat_cell[2] >= 131.5,
                "[{density:?} / {tag}] latency header cell too narrow: {lat_cell:?}"
            );
            let (want_title, min_w) = if tag.starts_with("zh") {
                ("耗时", 22.0)
            } else {
                ("Latency", 40.0)
            };
            let title_el = h
                .elements()
                .into_iter()
                .find(|e| {
                    !e.exiting
                        && e.rect[0] >= lat_cell[0] - 0.5
                        && e.rect[0] <= lat_cell[0] + lat_cell[2]
                        && e.text
                            .as_deref()
                            .is_some_and(|t| t.contains(want_title))
                })
                .unwrap_or_else(|| panic!("[{density:?} / {tag}] missing `{want_title}` header text inside {lat_cell:?}"));
            assert!(
                title_el.rect[2] >= min_w,
                "[{density:?} / {tag}] `{want_title}` title rect unexpectedly truncated: {:?}",
                title_el.rect
            );
            assert!(
                title_el.rect[0] + title_el.rect[2] <= lat_cell[0] + lat_cell[2] + 0.5,
                "[{density:?} / {tag}] `{want_title}` overflows header cell: title={:?} cell={lat_cell:?}",
                title_el.rect
            );

            // Event ID column must display full `EVT-000001` without ellipsis truncation.
            let id_hdr = rect_of(&h, "pro-live-grid-hdr-cell-id");
            assert!(
                id_hdr[2] >= 147.0,
                "[{density:?} / {tag}] Event ID header cell too narrow: {id_hdr:?}"
            );
            let evt_txt = h
                .elements()
                .into_iter()
                .find(|e| {
                    !e.exiting
                        && e.text.as_deref() == Some("EVT-000001")
                })
                .unwrap_or_else(|| panic!("[{density:?} / {tag}] missing `EVT-000001` text"));
            assert!(
                evt_txt.rect[2] >= 60.0,
                "[{density:?} / {tag}] `EVT-000001` appears truncated: {:?}",
                evt_txt.rect
            );
            assert!(
                evt_txt.rect[0] + evt_txt.rect[2] <= id_hdr[0] + id_hdr[2] + 0.5,
                "[{density:?} / {tag}] `EVT-000001` overflows Event ID cell: txt={:?} hdr={id_hdr:?}",
                evt_txt.rect
            );
        }
    }
}

#[test]
fn work_orders_table_headers_and_actions_unclipped_across_viewports_and_locales() {
    let viewports = [(1280.0_f32, 900.0_f32), (1920.0_f32, 1080.0_f32)];
    let densities = [DensityProfile::Standard, DensityProfile::Compact];
    let locales = [AntLocale::en_us(), AntLocale::zh_cn()];

    for vp in viewports {
        for density in densities {
            for loc in &locales {
                let tag = loc.lang_tag();
                let is_zh = tag.starts_with("zh");
                let h = pro_harness_route(ProRoute::WorkOrders, vp, density, loc.clone());
                h.assert_no_duplicate_keys();
                let overflows = h.overflow_warnings();
                assert!(
                    overflows.is_empty(),
                    "[{vp:?} / {density:?} / {tag}] unexpected overflow warnings: {overflows:?}"
                );

                let table_rect = rect_of(&h, "pro-wo-table");
                let table_right = table_rect[0] + table_rect[2];
                let els = h.elements();

                let header_checks = if is_zh {
                    [
                        ("id", "工单编号", 40.0_f32),
                        ("priority", "优先级", 30.0_f32),
                        ("actions", "操作", 20.0_f32),
                    ]
                } else {
                    [
                        ("id", "Order ID", 42.0_f32),
                        ("priority", "Priority", 36.0_f32),
                        ("actions", "Actions", 36.0_f32),
                    ]
                };
                for (col_k, want, min_w) in header_checks {
                    let hdr_key = format!("pro-wo-table/col-{col_k}");
                    let hdr_cell = rect_of(&h, &hdr_key);
                    let txt = els
                        .iter()
                        .find(|e| {
                            !e.exiting
                                && e.rect[0] >= hdr_cell[0] - 0.5
                                && e.rect[0] <= hdr_cell[0] + hdr_cell[2] + 0.5
                                && e.rect[1] >= hdr_cell[1] - 0.5
                                && e.rect[1] <= hdr_cell[1] + hdr_cell[3] + 0.5
                                && e.text.as_deref() == Some(want)
                        })
                        .unwrap_or_else(|| {
                            panic!(
                                "[{vp:?} / {density:?} / {tag}] missing `{want}` in `{hdr_key}` {hdr_cell:?}"
                            )
                        });
                    assert!(
                        txt.rect[2] >= min_w,
                        "[{vp:?} / {density:?} / {tag}] header `{want}` truncated: {:?} in {hdr_cell:?}",
                        txt.rect
                    );
                    assert!(
                        txt.rect[0] + txt.rect[2] <= hdr_cell[0] + hdr_cell[2] + 0.5,
                        "[{vp:?} / {density:?} / {tag}] header `{want}` overflows cell: {:?} in {hdr_cell:?}",
                        txt.rect
                    );
                }

                let act_hdr = rect_of(&h, "pro-wo-table/col-actions");
                let act_right = act_hdr[0] + act_hdr[2];
                for id in ["WO-1042", "WO-1041", "WO-1040", "WO-1039"] {
                    for btn_key in [format!("pro-inspect-{id}"), format!("pro-del-btn-{id}")] {
                        let br = rect_of(&h, &btn_key);
                        assert!(
                            br[0] >= act_hdr[0] - 1.0
                                && br[0] + br[2] <= act_right + 0.5
                                && br[0] + br[2] <= table_right - 0.5,
                            "[{vp:?} / {density:?} / {tag}] `{btn_key}` clipped: btn={br:?} actions={act_hdr:?} table={table_rect:?}"
                        );
                    }
                }
            }
        }
    }
}
