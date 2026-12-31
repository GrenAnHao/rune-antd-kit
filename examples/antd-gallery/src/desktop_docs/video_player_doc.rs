//! Interactive Desktop Showcase for `VideoPlayer` (`desktop-video-player`), demonstrating
//! zero-copy native GPU playback (`El::video`), Overlay/Docked control layouts, zero-drift
//! timeline scrubbing, chapter markers, WebVTT bilingual subtitles, frame-exact stepping,
//! off-UI-thread filmstrip thumbnails, and `DesktopHost` local video file picking.

use antd_rune::desktop::{
    VideoChapter, VideoControlsLayout, VideoPlayer, VideoSubtitleTrack, format_video_time,
};
use antd_rune::icons;
use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use rune::{El, SurfaceFit, TextStyle, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

const DEMO_SUBTITLES_ZH: &str = "\
WEBVTT

00:00.000 --> 00:02.000
第 1 章 · 原生 GPU 零拷贝视频管线（DX12 / Metal / Vulkan）

00:02.000 --> 00:04.000
第 2 章 · 零漂移进度条拖拽、悬停预览与逐帧步进（-1f / +1f）

00:04.000 --> 00:06.000
第 3 章 · 章节分段、双语字幕轨与暂停 0 FPS 零功耗待机
";

const DEMO_SUBTITLES_EN: &str = "\
WEBVTT

00:00.000 --> 00:02.000
Ch 1 · Native GPU Zero-Copy Surface (DX12 / Metal / Vulkan)

00:02.000 --> 00:04.000
Ch 2 · Zero-Drift Scrubbing, Hover Preview & Frame Stepping

00:04.000 --> 00:06.000
Ch 3 · Chapter Markers, WebVTT Captions & 0-FPS Idle Engine
";

fn demo_chapters(is_zh: bool) -> Vec<VideoChapter> {
    if is_zh {
        vec![
            VideoChapter::new(0.0, "01 · 原生 GPU 表面").end_secs(2.0),
            VideoChapter::new(2.0, "02 · 精准拖拽与逐帧").end_secs(4.0),
            VideoChapter::new(4.0, "03 · 字幕与章节导航").end_secs(6.0),
        ]
    } else {
        vec![
            VideoChapter::new(0.0, "01 · Native GPU Surface").end_secs(2.0),
            VideoChapter::new(2.0, "02 · Precision Scrub & Step").end_secs(4.0),
            VideoChapter::new(4.0, "03 · Subtitles & Chapters").end_secs(6.0),
        ]
    }
}

fn demo_subtitles(is_zh: bool) -> Vec<VideoSubtitleTrack> {
    vec![
        VideoSubtitleTrack::webvtt("zh", "zh-CN", "简体中文 (WebVTT)", DEMO_SUBTITLES_ZH)
            .default_selected(is_zh),
        VideoSubtitleTrack::webvtt("en", "en-US", "English (WebVTT)", DEMO_SUBTITLES_EN)
            .default_selected(!is_zh),
    ]
}

fn fit_label(fit: SurfaceFit, is_zh: bool) -> &'static str {
    match (fit, is_zh) {
        (SurfaceFit::Fit, true) => "完整显示 (Fit)",
        (SurfaceFit::Fill, true) => "铺满裁剪 (Fill)",
        (SurfaceFit::Stretch, true) => "拉伸填充 (Stretch)",
        (SurfaceFit::Fit, false) => "Contain (Fit)",
        (SurfaceFit::Fill, false) => "Cover (Fill)",
        (SurfaceFit::Stretch, false) => "Stretch",
    }
}

pub fn doc_video_player(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let ds = &s.desktop;
    let demo_source = ds.demo_video_source();
    let poster = ds.vp_poster.0.clone();

    // ── Demo 1: Full-featured Native GPU Studio Player (`dvp-studio`) ────────
    let studio_toolbar = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .justify_between()
        .child(
            row()
                .flex_wrap()
                .gap(8.0)
                .center_y()
                .child(
                    Segmented::new(
                        "dvp-layout-seg",
                        vec![
                            SegmentedOption::new(
                                "overlay",
                                if is_zh { "悬浮影院栏" } else { "Overlay HUD" },
                            ),
                            SegmentedOption::new(
                                "docked",
                                if is_zh { "停靠工具栏" } else { "Docked Bar" },
                            ),
                        ],
                        match ds.vp_layout {
                            VideoControlsLayout::Overlay => "overlay",
                            VideoControlsLayout::Docked => "docked",
                        },
                    )
                    .size(ComponentSize::Small)
                    .on_change::<GalleryState>(|st, v, _| {
                        st.desktop.vp_layout = if v == "docked" {
                            VideoControlsLayout::Docked
                        } else {
                            VideoControlsLayout::Overlay
                        };
                    })
                    .build(cx),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(if is_zh { "逐帧步进" } else { "Frame Step" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        )
                        .child(
                            Switch::new("dvp-frame-sw", ds.vp_show_frame_controls)
                                .label(if is_zh { "逐帧步进" } else { "Frame Step" })
                                .size(ComponentSize::Small)
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.vp_show_frame_controls =
                                        !st.desktop.vp_show_frame_controls;
                                })
                                .build(cx),
                        ),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(if is_zh { "胶片缩略图轨" } else { "Filmstrip" })
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary),
                        )
                        .child(
                            Switch::new("dvp-filmstrip-sw", ds.vp_show_filmstrip)
                                .label(if is_zh { "胶片缩略图轨" } else { "Filmstrip" })
                                .size(ComponentSize::Small)
                                .on_change(|st: &mut GalleryState| {
                                    st.desktop.vp_show_filmstrip = !st.desktop.vp_show_filmstrip;
                                })
                                .build(cx),
                        ),
                ),
        )
        .child(
            row()
                .flex_wrap()
                .gap(6.0)
                .center_y()
                .child(
                    Tag::new(if ds.vp_playing {
                        if is_zh { "播放中" } else { "Playing" }
                    } else if is_zh {
                        "已暂停 · 0 FPS"
                    } else {
                        "Paused · 0 FPS"
                    })
                    .color(if ds.vp_playing {
                        TagColor::Processing
                    } else {
                        TagColor::Default
                    })
                    .build(cx),
                )
                .child(
                    Tag::new(format!(
                        "{}: {}x",
                        if is_zh { "倍速" } else { "Rate" },
                        ds.vp_active_rate
                    ))
                    .color(TagColor::Default)
                    .build(cx),
                )
                .child(
                    Tag::new(format!(
                        "{}: {}",
                        if is_zh { "事件" } else { "Event" },
                        ds.vp_last_event
                    ))
                    .color(TagColor::Default)
                    .build(cx),
                ),
        );

    let mut studio_builder = VideoPlayer::new("dvp-studio-player")
        .title(if is_zh {
            "Ant Design Rune GPU 视频引擎"
        } else {
            "Ant Design Rune GPU Video Engine"
        })
        .subtitle(if is_zh {
            "H.264 · 章节 & WebVTT"
        } else {
            "H.264 · Chapters & WebVTT"
        })
        .poster(poster.clone())
        .aspect_ratio(16.0 / 9.0)
        .height(340.0)
        .controls_layout(ds.vp_layout)
        .show_top_bar(true)
        .show_stats_badge(true)
        .show_frame_controls(ds.vp_show_frame_controls)
        .show_filmstrip(ds.vp_show_filmstrip)
        .filmstrip_count(6)
        .show_file_open(true)
        .chapters(demo_chapters(is_zh))
        .subtitle_tracks(demo_subtitles(is_zh))
        .default_looping(true)
        .on_play_toggle::<GalleryState>(|st, playing, _| {
            st.desktop.vp_playing = playing;
            st.desktop.vp_last_event = if playing { "play".into() } else { "pause".into() };
        })
        .on_seek::<GalleryState>(|st, t, _| {
            st.desktop.vp_last_event = format!("seek {}", format_video_time(t));
        })
        .on_rate_change::<GalleryState>(|st, r, _| {
            st.desktop.vp_active_rate = r;
            st.desktop.vp_last_event = format!("rate {r}x");
        })
        .on_subtitle_change::<GalleryState>(|st, id, _| {
            st.desktop.vp_active_subtitle = id.clone();
            st.desktop.vp_last_event = format!("cc {}", id.as_deref().unwrap_or("off"));
        })
        .on_chapter_select::<GalleryState>(|st, ch, _| {
            st.desktop.vp_last_event = format!("chapter {}", ch.title);
        })
        .on_source_open::<GalleryState>(|st, path, _| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("video")
                .to_owned();
            st.desktop.vp_last_event = format!("open {name}");
        });
    if let Some(ref src) = demo_source {
        studio_builder = studio_builder.source(src.clone());
    }

    let chapter_jump_row = col()
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .center_y()
                .child(
                    Button::new(if is_zh { "跳转第 1 章" } else { "Ch 1 (00:00)" })
                        .size(ComponentSize::Small)
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            let ctrl = VideoPlayer::controller(
                                st.store.clone(),
                                "doc/desktop-video-player",
                                "dvp-studio-player",
                            );
                            ctrl.seek(0.0);
                            st.desktop.vp_last_event = "seek 00:00".into();
                            tx.instant();
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if is_zh { "跳转第 2 章" } else { "Ch 2 (00:02)" })
                        .size(ComponentSize::Small)
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            let ctrl = VideoPlayer::controller(
                                st.store.clone(),
                                "doc/desktop-video-player",
                                "dvp-studio-player",
                            );
                            ctrl.seek(2.0);
                            st.desktop.vp_last_event = "seek 00:02".into();
                            tx.instant();
                        })
                        .build(cx),
                )
                .child(
                    Button::new(if is_zh { "跳转第 3 章" } else { "Ch 3 (00:04)" })
                        .size(ComponentSize::Small)
                        .on_press_tx(|st: &mut GalleryState, tx| {
                            let ctrl = VideoPlayer::controller(
                                st.store.clone(),
                                "doc/desktop-video-player",
                                "dvp-studio-player",
                            );
                            ctrl.seek(4.0);
                            st.desktop.vp_last_event = "seek 00:04".into();
                            tx.instant();
                        })
                        .build(cx),
                ),
        )
        .child(
            text(if is_zh {
                "快捷键：Space 播放 / ←→ 跳转 / ,. 逐帧 / M 静音 / C 字幕 / F 展开"
            } else {
                "Shortcuts: Space Play / ←→ Seek / ,. Step / M Mute / C Captions / F Expand"
            })
            .font(TextStyle::new(12.0, 400.0).lh(18.0))
            .color(theme.color_text_secondary)
            .wrap(),
        );

    let d_studio = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(studio_toolbar)
        .child(studio_builder.build(cx))
        .child(chapter_jump_row);

    // ── Demo 2: Docked Review Player with Frame Stepping & Filmstrip (`dvp-docked-editor`) ──
    let mut docked_builder = VideoPlayer::new("dvp-docked-player")
        .title(if is_zh {
            "审片逐帧模式 · Docked 浅/深色自适应"
        } else {
            "Frame-Accurate Review · Adaptive Docked Bar"
        })
        .poster(poster.clone())
        .height(270.0)
        .controls_layout(VideoControlsLayout::Docked)
        .show_top_bar(true)
        .show_stats_badge(true)
        .show_frame_controls(true)
        .show_filmstrip(true)
        .filmstrip_count(6)
        .show_file_open(true)
        .chapters(demo_chapters(is_zh))
        .default_looping(true);
    if let Some(ref src) = demo_source {
        docked_builder = docked_builder.source(src.clone());
    }
    let d_docked = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(docked_builder.build(cx));

    // ── Demo 3: Compact Aspect-Fit Card (`dvp-compact-fit`) ──────────────────
    let fit_controls = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Segmented::new(
                "dvp-fit-seg",
                vec![
                    SegmentedOption::new("fit", if is_zh { "完整" } else { "Fit" }),
                    SegmentedOption::new("fill", if is_zh { "铺满" } else { "Fill" }),
                    SegmentedOption::new("stretch", if is_zh { "拉伸" } else { "Stretch" }),
                ],
                match ds.vp_compact_fit {
                    SurfaceFit::Fit => "fit",
                    SurfaceFit::Fill => "fill",
                    SurfaceFit::Stretch => "stretch",
                },
            )
            .size(ComponentSize::Small)
            .on_change::<GalleryState>(|st, v, _| {
                st.desktop.vp_compact_fit = match v {
                    "fill" => SurfaceFit::Fill,
                    "stretch" => SurfaceFit::Stretch,
                    _ => SurfaceFit::Fit,
                };
            })
            .build(cx),
        )
        .child(
            Tag::new(fit_label(ds.vp_compact_fit, is_zh))
                .color(TagColor::Preset(PresetColor::Purple))
                .build(cx),
        );

    let mut compact_builder = VideoPlayer::new("dvp-compact-player")
        .title(if is_zh { "紧凑卡片预览" } else { "Compact Card Preview" })
        .poster(poster.clone())
        .height(210.0)
        .controls_layout(VideoControlsLayout::Overlay)
        .fit(ds.vp_compact_fit)
        .muted(ds.vp_compact_muted)
        .looping(ds.vp_compact_loop)
        .show_top_bar(true)
        .show_stats_badge(false)
        .show_fit_toggle(true)
        .show_file_open(false)
        .on_fit_change::<GalleryState>(|st, f, _| st.desktop.vp_compact_fit = f)
        .on_mute_change::<GalleryState>(|st, m, _| st.desktop.vp_compact_muted = m)
        .on_loop_change::<GalleryState>(|st, l, _| st.desktop.vp_compact_loop = l);
    if let Some(ref src) = demo_source {
        compact_builder = compact_builder.source(src.clone());
    }
    let d_compact = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(fit_controls)
        .child(compact_builder.build(cx));

    // ── Demo 4: Empty State & Local File Loader (`dvp-empty-file`) ───────────
    let empty_actions = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .gap(8.0)
        .center_y()
        .child(
            Button::new(if ds.vp_empty_loaded {
                if is_zh { "清空视频源" } else { "Clear Source" }
            } else if is_zh {
                "加载示例视频"
            } else {
                "Load Sample Clip"
            })
            .button_type(if ds.vp_empty_loaded {
                ButtonType::Default
            } else {
                ButtonType::Primary
            })
            .icon(if ds.vp_empty_loaded {
                &icons::DELETE
            } else {
                &icons::VIDEO_CAMERA
            })
            .size(ComponentSize::Small)
            .on_press(|st: &mut GalleryState| {
                st.desktop.vp_empty_loaded = !st.desktop.vp_empty_loaded;
            })
            .build(cx),
        )
        .child(
            text(if is_zh {
                "或点击播放器内的「打开视频」按钮通过 DesktopHost 选取本地文件"
            } else {
                "Or click Open video inside the player to pick a local file via DesktopHost"
            })
            .font(theme.font_sm())
            .color(theme.color_text_secondary)
            .wrap()
            .grow(1.0)
            .min_w(0.0),
        );

    let mut empty_player = VideoPlayer::new("dvp-empty-player")
        .title(if is_zh { "本地媒体加载器" } else { "Local Media Loader" })
        .height(210.0)
        .controls_layout(VideoControlsLayout::Docked)
        .show_top_bar(true)
        .show_file_open(true);
    if ds.vp_empty_loaded
        && let Some(ref src) = demo_source
    {
        empty_player = empty_player.source(src.clone()).poster(poster);
    }
    let d_empty = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(empty_actions)
        .child(empty_player.build(cx));

    // ── Assemble CodeBoxes ───────────────────────────────────────────────────
    let demos = vec![
        CodeBoxSpec::new(
            "dvp-studio",
            if is_zh {
                "原生 GPU 影院播放器（章节、字幕与快捷键）"
            } else {
                "Native GPU Cinema Player (Chapters, Captions & Shortcuts)"
            },
            if is_zh {
                "底层直连 Rune 零拷贝 El::video 硬件解码管线（DX12 / Metal / Vulkan），支持悬浮影院 HUD 与主题自适应停靠栏实时切换、章节刻度与跳转、WebVTT 双语字幕轨以及全套媒体快捷键。"
            } else {
                "Zero-copy native GPU playback backed by Rune's El::video pipeline (DX12 / Metal / Vulkan) with live Overlay/Docked switching, chapter markers, bilingual WebVTT captions, and keyboard transport shortcuts."
            },
            r#"VideoPlayer::new("studio")
    .file("demo_video.mp4")
    .poster(poster_pixels)
    .title("Native GPU Video Engine")
    .controls_layout(VideoControlsLayout::Overlay)
    .show_stats_badge(true)
    .chapters(vec![
        VideoChapter::new(0.0, "01 · Intro"),
        VideoChapter::new(2.0, "02 · Scrubbing"),
    ])
    .subtitle_tracks(vec![
        VideoSubtitleTrack::webvtt("zh", "zh-CN", "简体中文", vtt_zh).default_selected(true),
    ])
    .build(cx)"#,
            d_studio,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "dvp-docked-editor",
            if is_zh {
                "停靠审片工具栏、逐帧步进与胶片缩略图轨"
            } else {
                "Docked Review Bar, Frame Stepping & Filmstrip"
            },
            if is_zh {
                "Docked 布局与 AntTheme 浅/深色卡片融为一体，开启逐帧步进（-1f / +1f 与帧序号显示）及后台异步关键帧胶片条（rune::Thumbnails），点击任意缩略图即可精确寻址。"
            } else {
                "Docked control bar seamlessly matches Light and Dark AntTheme surfaces, featuring frame-exact stepping (-1f / +1f + frame index) and an off-UI-thread keyframe filmstrip via rune::Thumbnails."
            },
            r#"VideoPlayer::new("review")
    .file("demo_video.mp4")
    .controls_layout(VideoControlsLayout::Docked)
    .show_frame_controls(true)
    .show_filmstrip(true)
    .filmstrip_count(6)
    .default_looping(true)
    .build(cx)"#,
            d_docked,
        )
        .full_width(true),
        CodeBoxSpec::new(
            "dvp-compact-fit",
            if is_zh {
                "受控画面填充模式与紧凑响应式"
            } else {
                "Controlled Aspect Fit & Responsive Compact Mode"
            },
            if is_zh {
                "支持 Fit（完整显示）、Fill（铺满裁剪）、Stretch（拉伸）三种 SurfaceFit 模式，并可在窄容器或移动端自动折叠次要控件避免溢出。"
            } else {
                "Controlled SurfaceFit switching (Fit / Fill / Stretch) with automatic compact control layout on narrow viewports."
            },
            r#"VideoPlayer::new("compact")
    .file("demo_video.mp4")
    .fit(SurfaceFit::Fit)
    .muted(state.muted)
    .looping(state.looping)
    .on_fit_change::<App>(|s, fit, _| s.fit = fit)
    .build(cx)"#,
            d_compact,
        ),
        CodeBoxSpec::new(
            "dvp-empty-file",
            if is_zh {
                "空状态与纯 Rust DesktopHost 本地文件加载"
            } else {
                "Empty State & Pure-Rust DesktopHost File Picker"
            },
            if is_zh {
                "未传入视频源时渲染国际化空状态引导卡，点击「打开视频」即可通过 cx.host() 调起本地视频选择器并即时切换播放源，支持 HeadlessHost 自动化测试。"
            } else {
                "Renders a localized empty state when no source is bound; clicking Open video invokes cx.host() (DesktopHost / HeadlessHost) to load local clips dynamically."
            },
            r#"VideoPlayer::new("loader")
    .controls_layout(VideoControlsLayout::Docked)
    .show_file_open(true)
    .on_source_open::<App>(|s, path, _| s.last_file = Some(path))
    .build(cx)"#,
            d_empty,
        ),
    ];

    let api_rows = vec![
        ApiRow::new(
            "file / url / stream / player",
            if is_zh { "视频源绑定（本地文件、网络流、MediaStream 或外部 rune::Player）" } else { "Media source binding (file, URL, stream, or external rune::Player)" },
            "PathBuf | String | MediaStream | Player",
            "None (Empty)",
        ),
        ApiRow::new(
            "controls_layout",
            if is_zh { "控制栏布局模式（悬浮影院 HUD 或 停靠主题栏）" } else { "Control bar mode (Overlay HUD or Docked theme bar)" },
            "VideoControlsLayout",
            "Overlay",
        ),
        ApiRow::new(
            "aspect_ratio / width / height",
            if is_zh { "画布宽高比与显式宽高控制" } else { "Stage aspect ratio and explicit dimensions" },
            "Option<f32>",
            "16:9 / auto",
        ),
        ApiRow::new(
            "fit / default_fit",
            if is_zh { "视频画面填充方式（受控 / 非受控）" } else { "Surface aspect-fit mode (controlled / uncontrolled)" },
            "SurfaceFit",
            "SurfaceFit::Fit",
        ),
        ApiRow::new(
            "poster",
            if is_zh { "首帧解码前的封面图（rune::Pixels）" } else { "Poster frame displayed before first decoded frame" },
            "Option<Pixels>",
            "None",
        ),
        ApiRow::new(
            "subtitle_tracks",
            if is_zh { "WebVTT / ASS 字幕轨列表（支持 CC 菜单实时切换）" } else { "WebVTT / ASS caption tracks selectable from CC menu" },
            "Vec<VideoSubtitleTrack>",
            "[]",
        ),
        ApiRow::new(
            "chapters",
            if is_zh { "自定义章节标记（自动与容器内嵌章节合并并在进度条绘制刻度）" } else { "Chapter markers merged with embedded container chapters" },
            "Vec<VideoChapter>",
            "[]",
        ),
        ApiRow::new(
            "show_frame_controls / show_filmstrip",
            if is_zh { "开启逐帧步进按钮（-1f/+1f）与异步胶片缩略图轨" } else { "Enable frame-stepping (-1f/+1f) and async keyframe filmstrip" },
            "bool",
            "false",
        ),
        ApiRow::new(
            "show_file_open / show_pip / show_fullscreen",
            if is_zh { "DesktopHost 本地打开、画中画（支持平台）与展开按钮" } else { "DesktopHost file open, Picture-in-Picture, and expand toggles" },
            "bool",
            "false / true / true",
        ),
        ApiRow::new(
            "VideoPlayer::attach_waker / tick_poll",
            if is_zh { "在 AppSpec::setup 与 poll 中接入帧唤醒与 0 FPS 待机轮询" } else { "AppSpec::setup waker binding & 0-FPS-idle poll ticker" },
            "fn(&WidgetStore, ...)",
            "-",
        ),
        ApiRow::new(
            "VideoPlayer::controller",
            if is_zh { "获取外部命令式控制器（play/pause/seek/step/volume/snapshot）" } else { "Programmatic controller (play/pause/seek/step/volume/snapshot)" },
            "VideoPlayerController",
            "-",
        ),
        ApiRow::new(
            "part(VideoPlayerPart, fn)",
            if is_zh { "按语义部位覆盖样式（Root/Stage/TopBar/ControlBar/ScrubBar/PopupMenu/Filmstrip 等）" } else { "Semantic part styling hooks via PartModifiers<VideoPlayerPart>" },
            "PartModifiers<VideoPlayerPart>",
            "empty",
        ),
    ];

    let token_rows = vec![
        TokenRow::new(
            "primary.base",
            if is_zh { "进度条填充色、拖拽圆环外圈与选中菜单指示色" } else { "Scrub rail fill, ConcentricRing thumb accent & active menu check" },
            "Color",
            "colorPrimary",
        ),
        TokenRow::new(
            "color_bg_container",
            if is_zh { "Docked 模式下顶栏与控制栏底色（自动适配浅/深色主题）" } else { "Docked top bar & control bar surface (Light/Dark adaptive)" },
            "Color",
            "colorBgContainer",
        ),
        TokenRow::new(
            "color_border_secondary",
            if is_zh { "播放器外边框与 Docked 栏分隔线" } else { "Player outer border and Docked bar separator" },
            "Color",
            "colorBorderSecondary",
        ),
        TokenRow::new(
            "font_tabular",
            if is_zh { "时间码、帧序号与分辨率徽章的等宽数字排版" } else { "Tabular monospace numerals for timecodes & frame indices" },
            "TextStyle",
            "'tnum' 1",
        ),
        TokenRow::new(
            "border_radius_lg",
            if is_zh { "播放器画布容器默认外圆角" } else { "Default player container corner radius" },
            "f32",
            "8px",
        ),
    ];

    render_doc_page(meta, s, cx, false, demos, api_rows, token_rows)
}
