//! Interactive Desktop Showcase for `TimeBar` (`desktop-time-bar`), covering single-track
//! hotspot rulers and multi-track lanes (APM incident swimlanes, NVR multi-camera playback, and
//! NLE video/audio/subtitle timelines).

use antd_rune::desktop::{TimeBar, TimeHotspot, TimeTrack};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{Color, El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

const fn hm_ms(h: i64, m: i64) -> i64 {
    h * 3_600_000 + m * 60_000
}

pub fn doc_time_bar(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;

    // 1. Single-row pointer-anchored zoom & hotspot ruler (`dtb-ruler-hotspots`)
    let hotspots = vec![
        TimeHotspot::new("deploy-ok", hm_ms(10, 15), hm_ms(10, 45), Color::srgb(0x52C41A))
            .label(if is_zh { "灰度发布" } else { "Canary OK" }),
        TimeHotspot::new("alert-cpu", hm_ms(11, 0), hm_ms(12, 0), Color::srgb(0xFF4D4F))
            .label(if is_zh { "CPU 峰值" } else { "CPU Spike" }),
        TimeHotspot::new("trace-io", hm_ms(12, 30), hm_ms(13, 15), Color::srgb(0xFAAD14))
            .label(if is_zh { "慢查询" } else { "Slow I/O" }),
    ];

    let quick_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(if is_zh { "放大至 30 分钟" } else { "Zoom 30m" })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    let mid = st.desktop.tb_selected_ms;
                    st.desktop.tb_window = (mid - 900_000, 1_800_000);
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置 4 小时窗口" } else { "Reset 4h" })
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_window = (hm_ms(10, 0), hm_ms(4, 0));
                    st.desktop.tb_selected_ms = hm_ms(11, 30);
                })
                .build(cx),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "最近点击热区" } else { "Hotspot" },
                ds.tb_last_hotspot
            ))
            .color(TagColor::Warning)
            .build(cx),
        );

    let main_tb = TimeBar::new("dtb-main")
        .window_ms(ds.tb_window.0, ds.tb_window.1)
        .selected_ms(ds.tb_selected_ms)
        .bounds_ms(hm_ms(6, 0), hm_ms(22, 0))
        .hotspots(hotspots)
        .on_time_change::<GalleryState>(|st, ts, _| st.desktop.tb_selected_ms = ts)
        .on_window_change::<GalleryState>(|st, win, _| st.desktop.tb_window = win)
        .on_hotspot_click::<GalleryState>(|st, hs, _| st.desktop.tb_last_hotspot = hs.id)
        .build(cx);

    let d_ruler = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(quick_controls)
        .child(main_tb);

    // 2. Multi-Row APM Distributed Trace & Incident Swimlanes (`dtb-multi-apm`)
    let apm_tracks = vec![
        TimeTrack::new("api-gw", if is_zh { "API 网关" } else { "API Gateway" })
            .subtitle("Gateway Edge · hz-1")
            .icon(&icons::GLOBAL)
            .accent(Color::srgb(0x1677FF))
            .badge(Slot::render(|scx| {
                Tag::new("99.94%").color(TagColor::Processing).bordered(false).build(scx)
            }))
            .hotspots([
                TimeHotspot::new("canary-v24", hm_ms(10, 10), hm_ms(10, 42), Color::srgb(0x52C41A))
                    .label(if is_zh { "v2.4 灰度放量" } else { "Canary v2.4" }),
                TimeHotspot::new("gw-503-burst", hm_ms(11, 18), hm_ms(11, 48), Color::srgb(0xFF4D4F))
                    .label(if is_zh { "503 熔断限流" } else { "503 Circuit Open" }),
                TimeHotspot::new("edge-autoscale", hm_ms(12, 15), hm_ms(13, 10), Color::srgb(0x1677FF))
                    .label(if is_zh { "弹性扩容稳态" } else { "Auto-Scaled 24 Pods" }),
            ]),
        TimeTrack::new("auth-svc", if is_zh { "鉴权中心" } else { "Auth Service" })
            .subtitle("JWT / OAuth2 Cluster")
            .icon(&icons::LOCK)
            .accent(Color::srgb(0x722ED1))
            .badge("P99 18ms")
            .hotspots([
                TimeHotspot::new("jwt-key-rot", hm_ms(10, 30), hm_ms(11, 0), Color::srgb(0x722ED1))
                    .label(if is_zh { "JWKS 密钥轮换" } else { "JWKS Rotation" }),
                TimeHotspot::new("token-retry-wave", hm_ms(11, 20), hm_ms(11, 52), Color::srgb(0xFAAD14))
                    .label(if is_zh { "令牌重试风暴" } else { "Token Retry Storm" }),
            ]),
        TimeTrack::new("order-svc", if is_zh { "订单核心" } else { "Order Engine" })
            .subtitle("Core gRPC · 16 Replicas")
            .icon(&icons::THUNDERBOLT)
            .accent(Color::srgb(0xFF4D4F))
            .badge(Slot::render(|scx| {
                Tag::new("P0").color(TagColor::Error).bordered(false).build(scx)
            }))
            .hotspots([
                TimeHotspot::new("pool-exhausted", hm_ms(11, 14), hm_ms(11, 50), Color::srgb(0xFF4D4F))
                    .label(if is_zh { "连接池耗尽阻塞" } else { "DB Pool Exhausted" }),
                TimeHotspot::new("queue-drain", hm_ms(11, 50), hm_ms(12, 35), Color::srgb(0xFAAD14))
                    .label(if is_zh { "积压队列回放" } else { "Backlog Drain" }),
                TimeHotspot::new("slo-recovered", hm_ms(12, 40), hm_ms(13, 45), Color::srgb(0x52C41A))
                    .label(if is_zh { "SLO 恢复正常" } else { "SLO Healthy" }),
            ]),
        TimeTrack::new("db-primary", if is_zh { "主数据库" } else { "Primary Database" })
            .subtitle("RDS NVMe · Master")
            .icon(&icons::CONTAINER)
            .accent(Color::srgb(0xFA8C16))
            .badge("Lock 4.2s")
            .hotspots([
                TimeHotspot::new("ddl-index-lock", hm_ms(11, 10), hm_ms(11, 38), Color::srgb(0xFF4D4F))
                    .label(if is_zh { "表级锁等待 4.2s" } else { "DDL Lock Wait 4.2s" }),
                TimeHotspot::new("vacuum-analyze", hm_ms(12, 50), hm_ms(13, 30), Color::srgb(0x13C2C2))
                    .label(if is_zh { "统计信息重算" } else { "ANALYZE Rebuild" }),
            ]),
        TimeTrack::new("cache-cluster", if is_zh { "缓存集群" } else { "Cache Cluster" })
            .subtitle("6-Shard Memory Grid")
            .icon(&icons::API)
            .accent(Color::srgb(0x13C2C2))
            .badge("Hit 98.7%")
            .hotspots([
                TimeHotspot::new("rdb-bgsave", hm_ms(10, 50), hm_ms(11, 16), Color::srgb(0x13C2C2))
                    .label(if is_zh { "RDB 快照落盘" } else { "RDB Snapshot" }),
                TimeHotspot::new("hot-key-evict", hm_ms(11, 24), hm_ms(11, 44), Color::srgb(0xFAAD14))
                    .label(if is_zh { "热 Key 抖动" } else { "Hot-Key Eviction" }),
            ]),
    ];

    let apm_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(if is_zh { "聚焦故障根因 (11:22)" } else { "Focus Root Cause (11:22)" })
                .key("dtb-apm-focus-btn")
                .size(ComponentSize::Small)
                .button_type(ButtonType::Primary)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_apm_selected_ms = hm_ms(11, 22);
                    st.desktop.tb_apm_window = (hm_ms(11, 0), hm_ms(1, 0));
                    st.desktop.tb_apm_track = "db-primary".into();
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置 4h 全景" } else { "Reset 4h Panorama" })
                .key("dtb-apm-reset-btn")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_apm_window = (hm_ms(10, 0), hm_ms(4, 0));
                    st.desktop.tb_apm_selected_ms = hm_ms(11, 22);
                })
                .build(cx),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    Switch::new("dtb-apm-sidebar-sw", ds.tb_apm_show_sidebar)
                        .size(ComponentSize::Small)
                        .on_change::<GalleryState>(|st| {
                            st.desktop.tb_apm_show_sidebar = !st.desktop.tb_apm_show_sidebar;
                        })
                        .build(cx),
                )
                .child(
                    text(if is_zh { "固定轨道栏" } else { "Track Headers" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                ),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "选中泳道" } else { "Lane" },
                ds.tb_apm_track
            ))
            .color(TagColor::Processing)
            .build(cx),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "最近定位" } else { "Hit" },
                ds.tb_apm_last_event
            ))
            .color(TagColor::Error)
            .build(cx),
        );

    let apm_tb = TimeBar::new("dtb-multi-apm-bar")
        .window_ms(ds.tb_apm_window.0, ds.tb_apm_window.1)
        .selected_ms(ds.tb_apm_selected_ms)
        .bounds_ms(hm_ms(8, 0), hm_ms(18, 0))
        .row_height(40.0)
        .track_header_width(188.0)
        .show_track_headers(ds.tb_apm_show_sidebar)
        .track_column_title(if is_zh { "微服务泳道" } else { "Service Lanes" })
        .selected_track(ds.tb_apm_track.clone())
        .tracks(apm_tracks)
        .on_time_change::<GalleryState>(|st, ts, _| st.desktop.tb_apm_selected_ms = ts)
        .on_window_change::<GalleryState>(|st, win, _| st.desktop.tb_apm_window = win)
        .on_track_select::<GalleryState>(|st, id, _| st.desktop.tb_apm_track = id)
        .on_track_click::<GalleryState>(|st, hit, _| {
            let hs_name = hit
                .hotspot
                .as_ref()
                .map_or("scrub", |h| h.id.as_str());
            st.desktop.tb_apm_last_event = format!("{} / {}", hit.track_id, hs_name);
        })
        .build(cx);

    let d_multi_apm = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(apm_controls)
        .child(apm_tb);

    // 3. Multi-Channel NVR Surveillance & IoT Sensor Playback (`dtb-multi-nvr`)
    let nvr_tracks = vec![
        TimeTrack::new("cam-01", if is_zh { "CH-01 大堂主摄" } else { "CH-01 Main Lobby" })
            .subtitle("4K H.265 · 25fps")
            .icon(&icons::CAMERA)
            .accent(Color::srgb(0x1677FF))
            .badge("REC")
            .hotspots([
                TimeHotspot::new("rec-morning", hm_ms(0, 0), hm_ms(8, 30), Color::srgb(0x1677FF))
                    .label(if is_zh { "全天候定时录像" } else { "Scheduled Recording" }),
                TimeHotspot::new("motion-rush", hm_ms(8, 35), hm_ms(10, 20), Color::srgb(0xFAAD14))
                    .label(if is_zh { "早高峰移动侦测" } else { "Morning Motion" }),
                TimeHotspot::new("rec-daytime", hm_ms(10, 25), hm_ms(18, 30), Color::srgb(0x1677FF))
                    .label(if is_zh { "日间连续录像" } else { "Continuous Rec" }),
                TimeHotspot::new("motion-night", hm_ms(18, 35), hm_ms(20, 15), Color::srgb(0xFAAD14))
                    .label(if is_zh { "晚间人员进出" } else { "Evening Motion" }),
                TimeHotspot::new("rec-night", hm_ms(20, 20), hm_ms(24, 0), Color::srgb(0x1677FF))
                    .label(if is_zh { "夜间红外录像" } else { "IR Night Rec" }),
            ]),
        TimeTrack::new("cam-02", if is_zh { "CH-02 机房门禁" } else { "CH-02 Server Vault" })
            .subtitle("Biometric + Dual IR")
            .icon(&icons::LOCK)
            .accent(Color::srgb(0xFF4D4F))
            .badge(Slot::render(|scx| {
                Tag::new("ALARM").color(TagColor::Error).bordered(false).build(scx)
            }))
            .hotspots([
                TimeHotspot::new("patrol-am", hm_ms(2, 0), hm_ms(2, 45), Color::srgb(0x52C41A))
                    .label(if is_zh { "巡检打卡" } else { "Guard Check" }),
                TimeHotspot::new("maint-auth", hm_ms(9, 30), hm_ms(11, 15), Color::srgb(0x13C2C2))
                    .label(if is_zh { "授权机柜维护" } else { "Authorized Maint" }),
                TimeHotspot::new("alarm-door", hm_ms(13, 55), hm_ms(14, 40), Color::srgb(0xFF4D4F))
                    .label(if is_zh { "门禁尾随异常告警" } else { "Tailgating Alarm" }),
                TimeHotspot::new("patrol-pm", hm_ms(21, 10), hm_ms(22, 0), Color::srgb(0x52C41A))
                    .label(if is_zh { "晚间封存复核" } else { "Night Audit" }),
            ]),
        TimeTrack::new("iot-03", if is_zh { "CH-03 冷链温控" } else { "CH-03 Cold-Chain IoT" })
            .subtitle("Modbus Sensor · -18°C")
            .icon(&icons::ENVIRONMENT)
            .accent(Color::srgb(0x13C2C2))
            .badge("-17.8°C")
            .hotspots([
                TimeHotspot::new("temp-stable-a", hm_ms(0, 0), hm_ms(3, 10), Color::srgb(0x52C41A))
                    .label(if is_zh { "恒温达标" } else { "Nominal -18°C" }),
                TimeHotspot::new("alarm-defrost", hm_ms(3, 15), hm_ms(4, 15), Color::srgb(0xFF4D4F))
                    .label(if is_zh { "除霜温升越限 (-9°C)" } else { "Temp Breach -9°C" }),
                TimeHotspot::new("temp-stable-b", hm_ms(4, 20), hm_ms(15, 30), Color::srgb(0x52C41A))
                    .label(if is_zh { "恒温运行区间" } else { "Nominal Range" }),
                TimeHotspot::new("loading-bay", hm_ms(15, 35), hm_ms(17, 10), Color::srgb(0xFAAD14))
                    .label(if is_zh { "装卸开舱波动" } else { "Bay Door Open" }),
                TimeHotspot::new("temp-stable-c", hm_ms(17, 15), hm_ms(24, 0), Color::srgb(0x52C41A))
                    .label(if is_zh { "闭舱制冷稳态" } else { "Sealed Stable" }),
            ]),
        TimeTrack::new("rad-04", if is_zh { "CH-04 周界雷达" } else { "CH-04 Perimeter Radar" })
            .subtitle("mmWave 77GHz Array")
            .icon(&icons::COMPASS)
            .accent(Color::srgb(0xFAAD14))
            .disabled(ds.tb_nvr_ch4_offline)
            .badge(if ds.tb_nvr_ch4_offline { "OFFLINE" } else { "ONLINE" })
            .hotspots([
                TimeHotspot::new("radar-rain", hm_ms(5, 20), hm_ms(7, 10), Color::srgb(0x722ED1))
                    .label(if is_zh { "降雨杂波抑制" } else { "Rain Clutter Filter" }),
                TimeHotspot::new("radar-fence", hm_ms(19, 10), hm_ms(20, 30), Color::srgb(0xFAAD14))
                    .label(if is_zh { "东侧围栏靠近预警" } else { "East Fence Proximity" }),
            ]),
    ];

    let nvr_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new(if is_zh { "跳至门禁告警 (14:15)" } else { "Jump Vault Alarm (14:15)" })
                .key("dtb-nvr-alarm-btn")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_nvr_selected_ms = hm_ms(14, 15);
                    st.desktop.tb_nvr_window = (hm_ms(12, 30), hm_ms(3, 30));
                    st.desktop.tb_nvr_track = "cam-02".into();
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "跳至冷链超温 (03:45)" } else { "Jump Temp Breach (03:45)" })
                .key("dtb-nvr-temp-btn")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_nvr_selected_ms = hm_ms(3, 45);
                    st.desktop.tb_nvr_window = (hm_ms(2, 0), hm_ms(4, 0));
                    st.desktop.tb_nvr_track = "iot-03".into();
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "24h 全天总览" } else { "Full 24h Day" })
                .key("dtb-nvr-24h-btn")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_nvr_window = (0, hm_ms(24, 0));
                })
                .build(cx),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    Switch::new("dtb-nvr-offline-sw", ds.tb_nvr_ch4_offline)
                        .size(ComponentSize::Small)
                        .on_change::<GalleryState>(|st| {
                            st.desktop.tb_nvr_ch4_offline = !st.desktop.tb_nvr_ch4_offline;
                        })
                        .build(cx),
                )
                .child(
                    text(if is_zh { "CH-04 检修离线" } else { "CH-04 Maintenance" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                ),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "回放录像段" } else { "Segment" },
                ds.tb_nvr_last_event
            ))
            .color(TagColor::Warning)
            .build(cx),
        );

    let nvr_tb = TimeBar::new("dtb-multi-nvr-bar")
        .window_ms(ds.tb_nvr_window.0, ds.tb_nvr_window.1)
        .selected_ms(ds.tb_nvr_selected_ms)
        .bounds_ms(0, hm_ms(24, 0))
        .row_height(38.0)
        .track_header_width(184.0)
        .track_column_title(if is_zh { "监控通道" } else { "Channels" })
        .selected_track(ds.tb_nvr_track.clone())
        .tracks(nvr_tracks)
        .on_time_change::<GalleryState>(|st, ts, _| st.desktop.tb_nvr_selected_ms = ts)
        .on_window_change::<GalleryState>(|st, win, _| st.desktop.tb_nvr_window = win)
        .on_track_select::<GalleryState>(|st, id, _| st.desktop.tb_nvr_track = id)
        .on_track_click::<GalleryState>(|st, hit, _| {
            let seg = hit
                .hotspot
                .as_ref()
                .map_or("gap-empty", |h| h.id.as_str());
            st.desktop.tb_nvr_last_event = format!("{} / {}", hit.track_id, seg);
        })
        .build(cx);

    let d_multi_nvr = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(nvr_controls)
        .child(nvr_tb);

    // 4. Multi-Track NLE Video / VFX / Audio / Subtitle Timeline (`dtb-multi-media`)
    let media_tracks = vec![
        TimeTrack::new("v1-main", if is_zh { "V1 主视频轨" } else { "V1 Main Video" })
            .subtitle("ProRes 422 · 4K60")
            .icon(&icons::PLAY_CIRCLE)
            .accent(Color::srgb(0x1677FF))
            .height(42.0)
            .badge("V1")
            .hotspots([
                TimeHotspot::new("clip-intro", 0, 28_000, Color::srgb(0x1677FF))
                    .label(if is_zh { "01_航拍开场.mov" } else { "01_Aerial_Intro.mov" }),
                TimeHotspot::new("clip-hero", 28_000, 96_000, Color::srgb(0x2F54EB))
                    .label(if is_zh { "02_架构特写与交互实录.mov" } else { "02_Hero_Product_Shot.mov" }),
                TimeHotspot::new("clip-bench", 98_000, 154_000, Color::srgb(0x1677FF))
                    .label(if is_zh { "03_DX12帧率压测对比.mov" } else { "03_DX12_Benchmark.mov" }),
                TimeHotspot::new("clip-outro", 154_000, 180_000, Color::srgb(0x597EF7))
                    .label(if is_zh { "04_品牌落版.mov" } else { "04_Brand_Outro.mov" }),
            ]),
        TimeTrack::new("fx-grade", if is_zh { "FX 调色与特效" } else { "FX LUT & Keyframes" })
            .icon(&icons::BG_COLORS)
            .accent(Color::srgb(0x9254DE))
            .height(28.0)
            .badge("FX")
            .hotspots([
                TimeHotspot::new("fx-lut", 0, 180_000, Color::srgb(0x9254DE))
                    .label(if is_zh { "ACES Rec.709 电影调色层" } else { "ACES Rec.709 Film Grade" }),
                TimeHotspot::new("fx-zoom-kf", 42_000, 78_000, Color::srgb(0xEB2F96))
                    .label(if is_zh { "局部放大关键帧" } else { "Zoom-In Keyframe" }),
            ]),
        TimeTrack::new("a1-voice", if is_zh { "A1 人声旁白" } else { "A1 Dialogue VO" })
            .subtitle("48kHz 24-bit Mono")
            .icon(&icons::AUDIO)
            .accent(Color::srgb(0x52C41A))
            .height(36.0)
            .badge("-14 LUFS")
            .hotspots([
                TimeHotspot::new("vo-open", 4_000, 26_000, Color::srgb(0x52C41A))
                    .label(if is_zh { "旁白 01：开场导语" } else { "VO-01 Opening Hook" }),
                TimeHotspot::new("vo-core", 32_000, 92_000, Color::srgb(0x389E0D))
                    .label(if is_zh { "旁白 02：零漂移时间轴架构" } else { "VO-02 Zero-Drift Architecture" }),
                TimeHotspot::new("vo-close", 102_000, 168_000, Color::srgb(0x52C41A))
                    .label(if is_zh { "旁白 03：0-FPS 待机与总结" } else { "VO-03 0-FPS Idle & Wrap" }),
            ]),
        TimeTrack::new("a2-bgm", if is_zh { "A2 环境配乐" } else { "A2 Ambient Score" })
            .icon(&icons::CUSTOMER_SERVICE)
            .accent(Color::srgb(0x13C2C2))
            .height(30.0)
            .disabled(ds.tb_media_mute_bgm)
            .badge(if ds.tb_media_mute_bgm { "MUTE" } else { "-22 dB" })
            .hotspots([
                TimeHotspot::new("bgm-bed", 0, 148_000, Color::srgb(0x13C2C2))
                    .label("Ambient_Synth_Bed.wav"),
                TimeHotspot::new("bgm-stinger", 148_000, 180_000, Color::srgb(0x08979C))
                    .label("Outro_Crescendo.wav"),
            ]),
        TimeTrack::new("sub-zh-en", if is_zh { "SUB 双语字幕" } else { "SUB Captions" })
            .icon(&icons::FILE_TEXT)
            .accent(Color::srgb(0xFAAD14))
            .height(26.0)
            .badge("SRT")
            .hotspots([
                TimeHotspot::new("sub-01", 5_000, 25_000, Color::srgb(0xFAAD14))
                    .label(if is_zh { "#01 欢迎体验 Ant Design Rune" } else { "#01 Welcome" }),
                TimeHotspot::new("sub-02", 34_000, 62_000, Color::srgb(0xFAAD14))
                    .label(if is_zh { "#02 多轨共享刻度尺与游标" } else { "#02 Shared Multi-Track Ruler" }),
                TimeHotspot::new("sub-03", 65_000, 91_000, Color::srgb(0xFAAD14))
                    .label(if is_zh { "#03 指针锚点秒级无损缩放" } else { "#03 Sub-Second Wheel Zoom" }),
                TimeHotspot::new("sub-04", 104_000, 166_000, Color::srgb(0xFAAD14))
                    .label(if is_zh { "#04 纯 Rust GPU 原生渲染" } else { "#04 Pure Rust Native GPU" }),
            ]),
    ];

    let media_controls = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(
            Button::new("-5s")
                .key("dtb-media-step-back")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_media_selected_ms =
                        (st.desktop.tb_media_selected_ms - 5_000).max(0);
                })
                .build(cx),
        )
        .child(
            Button::new("+5s")
                .key("dtb-media-step-fwd")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_media_selected_ms =
                        (st.desktop.tb_media_selected_ms + 5_000).min(300_000);
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "放大至 30 秒细剪" } else { "Zoom 30s Fine Cut" })
                .key("dtb-media-zoom-30s")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    let mid = st.desktop.tb_media_selected_ms;
                    let start = (mid - 15_000).clamp(0, 270_000);
                    st.desktop.tb_media_window = (start, 30_000);
                })
                .build(cx),
        )
        .child(
            Button::new(if is_zh { "重置 3 分钟序列" } else { "Reset 3m Sequence" })
                .key("dtb-media-reset")
                .size(ComponentSize::Small)
                .on_press(|st: &mut GalleryState| {
                    st.desktop.tb_media_window = (0, 180_000);
                    st.desktop.tb_media_selected_ms = 68_000;
                })
                .build(cx),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    Switch::new("dtb-media-mute-sw", ds.tb_media_mute_bgm)
                        .size(ComponentSize::Small)
                        .on_change::<GalleryState>(|st| {
                            st.desktop.tb_media_mute_bgm = !st.desktop.tb_media_mute_bgm;
                        })
                        .build(cx),
                )
                .child(
                    text(if is_zh { "静音配乐轨 (A2)" } else { "Mute A2 Score" })
                        .font(theme.font_sm())
                        .color(theme.color_text_secondary),
                ),
        )
        .child(
            Tag::new(format!(
                "{}: {}",
                if is_zh { "活动素材块" } else { "Active Clip" },
                ds.tb_media_last_clip
            ))
            .color(TagColor::Success)
            .build(cx),
        );

    let media_tb = TimeBar::new("dtb-multi-media-bar")
        .window_ms(ds.tb_media_window.0, ds.tb_media_window.1)
        .selected_ms(ds.tb_media_selected_ms)
        .bounds_ms(0, 5 * 60_000)
        .span_limits(10_000, 5 * 60_000)
        .track_header_width(184.0)
        .track_column_title(if is_zh { "媒体轨道" } else { "Media Tracks" })
        .selected_track(ds.tb_media_track.clone())
        .tracks(media_tracks)
        .on_time_change::<GalleryState>(|st, ts, _| st.desktop.tb_media_selected_ms = ts)
        .on_window_change::<GalleryState>(|st, win, _| st.desktop.tb_media_window = win)
        .on_track_select::<GalleryState>(|st, id, _| st.desktop.tb_media_track = id)
        .on_track_click::<GalleryState>(|st, hit, _| {
            let clip = hit
                .hotspot
                .as_ref()
                .map_or("empty", |h| h.id.as_str());
            st.desktop.tb_media_last_clip = format!("{} / {}", hit.track_id, clip);
        })
        .build(cx);

    let d_multi_media = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(media_controls)
        .child(media_tb);

    // 5. Compact scrub bar constrained to a 2h evening maintenance window (`dtb-bounds-scrub`)
    let compact_tb = TimeBar::new("dtb-compact")
        .default_window_ms(hm_ms(18, 0), hm_ms(2, 0))
        .default_selected_ms(hm_ms(19, 0))
        .track_height(46.0)
        .hotspots([
            TimeHotspot::new("backup", hm_ms(18, 20), hm_ms(19, 10), Color::srgb(0x1677FF))
                .label(if is_zh { "增量快照" } else { "Snapshot" }),
        ])
        .build(cx);
    let d_bounds = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            text(if is_zh {
                "拖动时间轴平移视窗（按 Escape 撤销平移），或拖动游标手柄寻址。"
            } else {
                "Drag the timeline to pan (Escape rolls back), or drag the circular cursor thumb to scrub."
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap(),
        )
        .child(compact_tb);

    let demos = vec![
        CodeBoxSpec::new(
            "dtb-ruler-hotspots",
            if is_zh {
                "锚点滚轮缩放与语义热区时间轴"
            } else {
                "Pointer-Anchored Zoom & Hotspot Ruler"
            },
            if is_zh {
                "滚轮滚动围绕指针下方时间戳锚点平滑切换秒/分/小时/天粒度；裁剪绘制多段热区色带并支持点击/拖拽游标提交选中时间。"
            } else {
                "Mouse wheel zooms smoothly around the hovered timestamp anchor while clipping multi-segment hotspots and rendering tabular numerals at 0-FPS idle."
            },
            r#"TimeBar::new("timeline")
    .window_ms(start_ms, span_ms)
    .selected_ms(cursor_ms)
    .hotspots([TimeHotspot::new("alert", t0, t1, Color::srgb(0xFF4D4F)).label("Spike")])
    .on_time_change::<AppState>(|s, ts, _| s.cursor = ts)
    .on_window_change::<AppState>(|s, win, _| s.window = win)
    .build(cx)"#,
            d_ruler,
        ),
        CodeBoxSpec::new(
            "dtb-multi-apm",
            if is_zh {
                "多行分布式 APM 排障泳道时间轴"
            } else {
                "Multi-Row APM Trace & Incident Swimlanes"
            },
            if is_zh {
                "在统一时间标尺下堆叠多条微服务泳道：左侧固定轨道标题栏（支持图标、副标题与 Slot 状态徽标）与右侧轨道行像素级水平对齐；主刻度延伸贯穿参考线，悬停准星与选中游标跨行联动，点击任意泳道热区精准回传 TimeTrackHit；焦点内支持上下方向键切换泳道。"
            } else {
                "Stacks multiple service lanes beneath a shared zoomable ruler with pixel-aligned fixed left track headers, spanning major-tick guides, cross-lane hover/playhead hairlines, Up/Down keyboard row navigation, and per-lane TimeTrackHit callbacks."
            },
            r#"TimeBar::new("apm-lanes")
    .window_ms(start_ms, span_ms)
    .selected_ms(cursor_ms)
    .track_column_title("微服务泳道")
    .selected_track(active_lane)
    .tracks([
        TimeTrack::new("api-gw", "API 网关")
            .subtitle("Gateway Edge · hz-1")
            .icon(&icons::GLOBAL)
            .badge(Slot::render(|cx| Tag::new("99.94%").build(cx)))
            .hotspots(gw_events),
        TimeTrack::new("order-svc", "订单核心")
            .icon(&icons::THUNDERBOLT)
            .hotspots(order_events),
    ])
    .on_track_select::<AppState>(|s, id, _| s.active_lane = id)
    .on_track_click::<AppState>(|s, hit, _| s.inspect(hit))
    .build(cx)"#,
            d_multi_apm,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "dtb-multi-nvr",
            if is_zh {
                "多路安防监控与物联网通道回放"
            } else {
                "Multi-Channel NVR & IoT Sensor Playback"
            },
            if is_zh {
                "24 小时多通道录像与传感器回放时间轴：同屏对比定时连续录像、移动侦测片段、门禁/温控越限告警及离线检修空洞；支持单通道禁用锁定（disabled）与一键跳转告警时刻。"
            } else {
                "24-hour 4-channel NVR & IoT sensor playback contrasting scheduled recording bands, motion triggers, intrusion/temperature alarms, maintenance gaps, and per-channel disabled lock state."
            },
            r#"TimeBar::new("nvr-playback")
    .bounds_ms(0, 24 * 3_600_000)
    .window_ms(win_start, win_span)
    .selected_ms(playhead_ms)
    .track_column_title("监控通道")
    .tracks([
        TimeTrack::new("cam-01", "CH-01 大堂主摄").icon(&icons::CAMERA).hotspots(ch1_recs),
        TimeTrack::new("cam-02", "CH-02 机房门禁").icon(&icons::LOCK).hotspots(ch2_alarms),
        TimeTrack::new("rad-04", "CH-04 周界雷达").disabled(ch4_offline).hotspots(ch4_events),
    ])
    .on_track_click::<AppState>(|s, hit, _| s.seek_channel(hit))
    .build(cx)"#,
            d_multi_nvr,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "dtb-multi-media",
            if is_zh {
                "非线性音视频剪辑多轨时间线"
            } else {
                "Multi-Track NLE Video, Audio & Subtitle Timeline"
            },
            if is_zh {
                "支持按轨独立定制行高（TimeTrack::height）：组合 42px 主视频轨、28px 调色关键帧轨、36px 人声旁白轨、可静音配乐轨与 26px 双语字幕轨，滚轮可无损下钻至 10 秒级秒表刻度。"
            } else {
                "Per-track custom row heights (`TimeTrack::height`) combining 42px Main Video, 28px FX LUT/Keyframes, 36px Dialogue VO, mutable Score stem, and 26px SRT Captions with sub-minute wheel zoom down to 10s span."
            },
            r#"TimeBar::new("nle-timeline")
    .bounds_ms(0, 5 * 60_000)
    .span_limits(10_000, 5 * 60_000)
    .track_column_title("媒体轨道")
    .tracks([
        TimeTrack::new("v1", "V1 主视频轨").height(42.0).hotspots(video_clips),
        TimeTrack::new("fx", "FX 调色与特效").height(28.0).hotspots(fx_spans),
        TimeTrack::new("a1", "A1 人声旁白").height(36.0).hotspots(vo_takes),
        TimeTrack::new("a2", "A2 环境配乐").height(30.0).disabled(mute_bgm).hotspots(bgm_stems),
        TimeTrack::new("sub", "SUB 双语字幕").height(26.0).hotspots(srt_cues),
    ])
    .build(cx)"#,
            d_multi_media,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "dtb-bounds-scrub",
            if is_zh {
                "有界非受控回放时间条"
            } else {
                "Bounded Uncontrolled Scrubbing"
            },
            if is_zh {
                "内置 WidgetStore 状态托管视窗与游标，无需外部状态也能直接拖拽平移、缩放与 Escape 回滚。"
            } else {
                "Self-managed via WidgetStore for zero-boilerplate pan, zoom, keyboard step, and Escape rollback."
            },
            r#"TimeBar::new("replay")
    .default_window_ms(18 * 3_600_000, 2 * 3_600_000)
    .track_height(46.0)
    .hotspots(events)
    .build(cx)"#,
            d_bounds,
        ),
    ];

    let api_rows = vec![
        ApiRow::new(
            "window_ms / default_window_ms",
            if is_zh { "可视窗口 (起始ms, 跨度ms)" } else { "Visible (start_ms, span_ms)" },
            "(i64, i64)",
            "(11h, 4h)",
        ),
        ApiRow::new(
            "selected_ms / default_selected_ms",
            if is_zh { "当前选中时间游标 (ms)" } else { "Selected cursor timestamp (ms)" },
            "i64",
            "13h",
        ),
        ApiRow::new(
            "bounds_ms",
            if is_zh { "全局可平移/缩放边界" } else { "Min/max timeline bounds" },
            "Option<(i64, i64)>",
            "None",
        ),
        ApiRow::new(
            "hotspots",
            if is_zh { "单轨语义热区区间列表" } else { "Single-track hotspot bands" },
            "Vec<TimeHotspot>",
            "[]",
        ),
        ApiRow::new(
            "tracks / track",
            if is_zh { "共享刻度尺的多行轨道定义列表" } else { "Multi-row timeline tracks sharing the ruler" },
            "Vec<TimeTrack>",
            "[]",
        ),
        ApiRow::new(
            "row_height / TimeTrack::height",
            if is_zh { "多行轨道默认行高与单轨覆盖行高" } else { "Default multi-track row height & per-track override" },
            "Option<f32>",
            "control_height + 4",
        ),
        ApiRow::new(
            "show_track_headers / track_header_width",
            if is_zh { "是否显示左侧固定轨道标题列及其宽度" } else { "Toggle & width of fixed left track header sidebar" },
            "(bool, f32)",
            "(true, 168.0)",
        ),
        ApiRow::new(
            "selected_track / default_selected_track",
            if is_zh { "当前高亮选中的轨道 ID（受控/非受控）" } else { "Controlled / uncontrolled active track ID" },
            "Option<String>",
            "first enabled",
        ),
        ApiRow::new(
            "on_hotspot_click::<S>",
            if is_zh { "点击任意热区段回调" } else { "Hotspot segment click callback" },
            "Fn(&mut S, TimeHotspot, &mut Tx)",
            "-",
        ),
        ApiRow::new(
            "on_track_click::<S>",
            if is_zh { "多行模式下点击轨道或行内热区回调" } else { "Multi-track lane/hotspot click callback" },
            "Fn(&mut S, TimeTrackHit, &mut Tx)",
            "-",
        ),
        ApiRow::new(
            "on_track_select::<S>",
            if is_zh { "点击轨道栏、轨道行或上下方向键切换轨道回调" } else { "Active track selection callback" },
            "Fn(&mut S, String, &mut Tx)",
            "-",
        ),
    ];
    let token_rows = vec![
        TokenRow::new(
            "font_tabular",
            if is_zh { "刻度与时间码等宽数字排版" } else { "Tabular monospace numerals" },
            "TextStyle",
            "'tnum' 1",
        ),
        TokenRow::new(
            "primary.base",
            if is_zh { "贯穿游标、环形手柄与选中轨道指示色" } else { "Spanning cursor, ring & active track accent" },
            "Color",
            "colorPrimary",
        ),
        TokenRow::new(
            "primary.bg",
            if is_zh { "当前选中轨道行与标题高亮底色" } else { "Active track header & lane highlight tint" },
            "Color",
            "colorPrimaryBg",
        ),
        TokenRow::new(
            "color_border_secondary",
            if is_zh { "多行轨道水平分隔线与主刻度纵向参考线" } else { "Multi-track row dividers & major-tick guides" },
            "Color",
            "colorBorderSecondary",
        ),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
