//! Real-time display-paced FPS & frame-time meter for `antd-gallery`.

use antd_rune::{AntLocale, AntTheme};
use antd_rune::locale::is_zh_cn_tag;

fn tier_palette(tier: u8, theme: &AntTheme) -> (rune::Color, rune::Color, rune::Color, rune::Color) {
    match tier {
        0 => (
            theme.color_text_tertiary,
            theme.color_text_secondary,
            theme.color_fill_quaternary,
            theme.color_border_secondary,
        ),
        1 => (
            theme.info.base,
            theme.color_text_secondary,
            theme.color_fill_quaternary,
            theme.color_border_secondary,
        ),
        2 => (theme.success.base, theme.success.base, theme.success.bg, theme.success.border),
        3 => (theme.warning.base, theme.warning.base, theme.warning.bg, theme.warning.border),
        _ => (theme.error.base, theme.error.base, theme.error.bg, theme.error.border),
    }
}

/// Real-time display-paced FPS & frame-time meter for the gallery navbar.
#[derive(Clone, Debug)]
pub struct FpsMeter {
    pub continuous: bool,
    pub fps: f32,
    pub frame_ms: f32,
    pub has_sample: bool,
    pub live_text: rune::LiveText,
    pub live_text_short: rune::LiveText,
    pub live_dot: rune::Live<rune::Color>,
    pub live_fg: rune::Live<rune::Color>,
    pub live_bg: rune::Live<rune::Color>,
    pub live_bd: rune::Live<rune::Color>,
    last_t: Option<f64>,
    win_start: Option<f64>,
    win_frames: u32,
}

impl Default for FpsMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl FpsMeter {
    pub fn new() -> Self {
        let c = rune::Color::TRANSPARENT;
        Self {
            continuous: false,
            fps: 0.0,
            frame_ms: 0.0,
            has_sample: false,
            live_text: rune::LiveText::new("0 FPS · 按需"),
            live_text_short: rune::LiveText::new("0 FPS"),
            live_dot: rune::Live::new(c),
            live_fg: rune::Live::new(c),
            live_bg: rune::Live::new(c),
            live_bd: rune::Live::new(c),
            last_t: None,
            win_start: None,
            win_frames: 0,
        }
    }

    pub fn color_tier(&self) -> u8 {
        if !self.continuous {
            0
        } else if !self.has_sample {
            1
        } else if self.fps >= 55.0 {
            2
        } else if self.fps >= 30.0 {
            3
        } else {
            4
        }
    }

    pub fn palette(&self, theme: &AntTheme) -> (rune::Color, rune::Color, rune::Color, rune::Color) {
        tier_palette(self.color_tier(), theme)
    }

    pub fn sync_theme(&self, theme: &AntTheme) {
        let (dot, fg, bg, bd) = self.palette(theme);
        self.live_dot.snap(dot);
        self.live_fg.snap(fg);
        self.live_bg.snap(bg);
        self.live_bd.snap(bd);
    }

    pub fn set_readout(&self, full: &str, short: &str) {
        self.live_text.set_instant(full);
        self.live_text_short.set_instant(short);
    }

    pub fn reset_idle_readout(&self) {
        if !self.continuous {
            self.set_readout("0 FPS · 按需", "0 FPS");
        }
    }

    pub fn reset_idle_readout_for(&self, locale: &AntLocale) {
        if !self.continuous {
            if is_zh_cn_tag(locale.lang_tag()) {
                self.set_readout("0 FPS · 按需", "0 FPS");
            } else {
                self.set_readout("0 FPS · Idle", "0 FPS");
            }
        }
    }

    pub fn toggle_continuous(&mut self) {
        self.continuous = !self.continuous;
        self.fps = 0.0;
        self.frame_ms = 0.0;
        self.has_sample = false;
        self.last_t = None;
        self.win_start = None;
        self.win_frames = 0;
        if self.continuous {
            self.set_readout("-- FPS · --ms", "-- FPS");
        } else {
            self.set_readout("0 FPS · 按需", "0 FPS");
        }
    }

    /// Samples frame cadence across 0.25s windows only in explicit continuous benchmark mode.
    /// Updates `LiveText` and `Live<Color>` directly so continuous frames never trigger `view()` rebuilds.
    pub fn tick(
        &mut self,
        now: f64,
        is_isolate: bool,
        theme_fn: impl FnOnce() -> AntTheme,
        tx: &mut rune::Tx,
    ) -> bool {
        if is_isolate || !self.continuous {
            return false;
        }
        if let Some(prev) = self.last_t {
            if now <= prev + 1e-6 {
                return false;
            }
            if now - prev > 1.0 {
                self.last_t = Some(now);
                self.win_start = Some(now);
                self.win_frames = 0;
                tx.wake_after(std::time::Duration::from_millis(1));
                return false;
            }
        }
        self.last_t = Some(now);
        tx.wake_after(std::time::Duration::from_millis(1));
        let Some(start) = self.win_start else {
            self.win_start = Some(now);
            self.win_frames = 0;
            return false;
        };
        self.win_frames = self.win_frames.saturating_add(1);
        let win_dt = now - start;
        if win_dt >= 0.25 {
            let prev_tier = self.color_tier();
            let frames = self.win_frames as f64;
            self.fps = (frames / win_dt) as f32;
            self.frame_ms = ((win_dt / frames) * 1000.0) as f32;
            self.has_sample = true;
            self.win_start = Some(now);
            self.win_frames = 0;
            let full = format!("{:.0} FPS · {:.1}ms", self.fps, self.frame_ms);
            let short = format!("{:.0} FPS", self.fps);
            self.set_readout(&full, &short);
            if self.color_tier() != prev_tier {
                self.sync_theme(&theme_fn());
            }
        }
        false
    }
}
