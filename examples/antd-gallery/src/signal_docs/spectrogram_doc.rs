//! Documentation page for **`Spectrogram` / `WaterfallPlot`** (`signal-spectrogram`).

use antd_rune::locale::is_zh_cn_tag;
use antd_rune::prelude::*;
use antd_rune::signal::{ScientificColormap, Spectrogram, WaterfallPlot};
use rune::{El, col, row, text};

use crate::catalog::ComponentMeta;
use crate::code_box::{ApiRow, CodeBoxSpec, TokenRow, render_doc_page};
use crate::state::GalleryState;

pub fn render(meta: &ComponentMeta, s: &GalleryState, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let is_zh = is_zh_cn_tag(cx.locale().lang_tag());
    let sig = &s.signal;

    let src_bar = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            text(if is_zh { "STFT 样本" } else { "Capture" })
                .font(theme.font_sm())
                .color(theme.color_text_secondary),
        )
        .children(
            [
                (0u8, if is_zh { "线性扫频 Chirp" } else { "Chirp Sweep" }),
                (1u8, if is_zh { "共振峰 Formant" } else { "Formant" }),
                (2u8, if is_zh { "跳频 FSK" } else { "FSK Hops" }),
            ]
            .into_iter()
            .map(|(k, lbl)| {
                Button::new(lbl)
                    .size(ComponentSize::Small)
                    .button_type(if sig.stft_kind == k {
                        ButtonType::Primary
                    } else {
                        ButtonType::Default
                    })
                    .on_press(move |st: &mut GalleryState| st.signal.stft_kind = k)
                    .build(cx)
            }),
        )
        .child(Tag::new(if is_zh { "静止 · 0 FPS" } else { "Frozen · 0 FPS" }).color(TagColor::Default).build(cx));

    let stft = sig.ensure_stft(sig.stft_kind);
    let main_sg = Spectrogram::from_data("sg-main", stft.clone())
        .colormap(sig.stft_colormap)
        .height(250.0)
        .on_colormap_change::<GalleryState>(|st, cm: ScientificColormap, _| st.signal.stft_colormap = cm)
        .build(cx);
    let d_main = col().w_full().min_w(0.0).gap(10.0).child(src_bar).child(main_sg);

    let wf_turbo = WaterfallPlot::from_data("sg-cmp-turbo", stft.clone())
        .colormap(ScientificColormap::Turbo)
        .show_controls(false)
        .height(175.0)
        .build(cx);
    let wf_magma = WaterfallPlot::from_data("sg-cmp-magma", stft)
        .colormap(ScientificColormap::Magma)
        .show_controls(false)
        .height(175.0)
        .build(cx);

    let d_cmp = if theme.screens().width >= 960.0 {
        row()
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_start()
            .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(6.0).child(Tag::new("Turbo").color(TagColor::Processing).build(cx)).child(wf_turbo))
            .child(col().grow(1.0).flex_basis(0.0).min_w(0.0).gap(6.0).child(Tag::new("Magma").color(TagColor::Error).build(cx)).child(wf_magma))
    } else {
        col().w_full().min_w(0.0).gap(12.0).child(wf_turbo).child(wf_magma)
    };

    let demos = vec![
        CodeBoxSpec::new(
            "sg-main-demo",
            if is_zh { "2D GPU 语谱图与科学配色色标" } else { "2D GPU Spectrogram & Colorbar" },
            if is_zh {
                "基于 STFT 与 rune::Pixels 纹理上传（冷启动首帧即清晰），内置 Viridis / Magma / Inferno / Plasma / Turbo 五套配色、底噪门限与零重建十字准线读数（t / f / dBFS）。"
            } else {
                "STFT matrix rendered via GPU Pixels texture upload with Viridis / Magma / Inferno / Plasma / Turbo colormaps, dB colorbar, noise floor toggle, and zero-rebuild crosshair readout."
            },
            r#"let stft = compute_stft(&samples, 16_384.0, 256, 64, WindowFunction::Hann, -100.0, 0.0);
Spectrogram::from_data("sg", stft)
    .colormap(ScientificColormap::Viridis)
    .build(cx)"#,
            d_main,
        ),
        CodeBoxSpec::new(
            "sg-colormap-compare",
            if is_zh { "科学配色方案对照（Turbo vs Magma）" } else { "Scientific Colormap Gallery (Turbo vs Magma)" },
            if is_zh {
                "同一 STFT 矩阵切换不同感知配色，突出微弱谐波或强能量瞬态。"
            } else {
                "Renders the same STFT matrix with distinct perceptual palettes to emphasize faint harmonics or high-energy transients."
            },
            r#"WaterfallPlot::from_data("turbo", stft).colormap(ScientificColormap::Turbo).show_controls(false)
WaterfallPlot::from_data("magma", stft).colormap(ScientificColormap::Magma).show_controls(false)"#,
            d_cmp,
        ),
    ];

    let api = vec![
        ApiRow::new("from_data / from_samples", if is_zh { "预计算 STFT 矩阵或原始时域波形" } else { "Precomputed STFT or PCM slice" }, "fn", "-"),
        ApiRow::new("colormap", if is_zh { "Viridis / Magma / Inferno / Plasma / Turbo" } else { "5 scientific colormaps" }, "ScientificColormap", "Viridis"),
        ApiRow::new("min_db / max_db", if is_zh { "色标动态范围边界" } else { "Colorbar dB bounds" }, "f32", "-100..0"),
        ApiRow::new("show_controls", if is_zh { "显示配色与底噪控制栏" } else { "Show top toolbar" }, "bool", "true"),
    ];
    let tokens = vec![
        TokenRow::new("build_colorbar_pixels", if is_zh { "256 级垂直 GPU 色标纹理" } else { "256-step GPU colorbar texture" }, "fn", "16×256"),
        TokenRow::new("WidgetStore", if is_zh { "纹理缓存按实例隔离（零 thread_local!）" } else { "Instance-scoped Pixels cache" }, "Store", "-"),
    ];

    render_doc_page(meta, s, cx, false, demos, api, tokens)
}
