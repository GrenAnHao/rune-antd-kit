use antd_primitives::context::UiCtx;
use antd_primitives::plot::MultiChannelRing;
use antd_tokens::locale::AntLocale;
use antd_tokens::theme::AntTheme;

use super::{AudioWaveform, AudioWaveformChannelLayout, AudioWaveformMode};

#[test]
fn audio_waveform_builds_static_and_live_modes() {
    let theme = AntTheme::light();
    let cx = UiCtx::standalone_with(&theme, &AntLocale::zh_cn());
    let samples: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.05).sin() * 0.8).collect();
    for mode in [
        AudioWaveformMode::Mirror,
        AudioWaveformMode::Bars,
        AudioWaveformMode::Line,
    ] {
        for layout in [
            AudioWaveformChannelLayout::Stacked,
            AudioWaveformChannelLayout::Overlay,
        ] {
            let _el = AudioWaveform::new(format!("aw-{mode:?}-{layout:?}"))
                .stereo_samples(samples.clone(), samples.clone(), 48_000.0)
                .mode(mode)
                .channel_layout(layout)
                .default_playhead_secs(0.02)
                .default_selection_secs(Some((0.01, 0.05)))
                .build(&cx);
        }
    }

    let ring = MultiChannelRing::new(2, 2048, 48_000.0);
    ring.push_planar(&[&samples[..512], &samples[..512]]);
    let _live = AudioWaveform::new("aw-live")
        .live_ring(ring, 0.05)
        .playing(false)
        .build(&cx);
}
