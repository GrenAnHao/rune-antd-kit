//! Time-driven continuous emitters and delayed burst queues for [`super::ConfettiCannon`].

use rune::Color;

use antd_tokens::types::hex;

use super::next_rng_seed;
use super::physics::{ConfettiOptions, ConfettiRng, ConfettiShape};

pub(crate) const STEP_HZ: f64 = 1.0 / 60.0;

/// Time-driven continuous or multi-wave emitter configurations mirroring HandyControls
/// `ConfettiCannonDemo` (`Fireworks`, `Snow`, `School Pride`).
#[derive(Clone, Debug, PartialEq)]
pub enum ConfettiEmitterSpec {
    /// Dual-side random sky fireworks over `duration_secs` (default `15s`, `0.25s` interval).
    Fireworks {
        token: Option<String>,
        duration_secs: f64,
        interval_secs: f64,
    },
    /// Gentle drifting snow particles over `duration_secs` (default `15s`).
    Snow {
        token: Option<String>,
        duration_secs: f64,
        colors: Vec<Color>,
    },
    /// Dual side cannons at `60°` and `120°` over `duration_secs` (default `15s`).
    SchoolPride {
        token: Option<String>,
        duration_secs: f64,
        colors: Vec<Color>,
    },
}

impl ConfettiEmitterSpec {
    /// Default 15-second Fireworks preset (`interval = 0.25s`).
    pub fn fireworks() -> Self {
        Self::Fireworks {
            token: None,
            duration_secs: 15.0,
            interval_secs: 0.25,
        }
    }

    /// Default 15-second Snow preset (`colors = [#ffffff]`).
    pub fn snow() -> Self {
        Self::Snow {
            token: None,
            duration_secs: 15.0,
            colors: vec![hex(0xffffff)],
        }
    }

    /// Default 15-second School Pride preset (`colors = [#bb0000, #ffffff]`).
    pub fn school_pride() -> Self {
        Self::SchoolPride {
            token: None,
            duration_secs: 15.0,
            colors: vec![hex(0xbb0000), hex(0xffffff)],
        }
    }

    /// Targets a named [`super::ConfettiCannonContainer`] token (or `None` for global overlay).
    pub fn with_token(mut self, token: Option<String>) -> Self {
        match &mut self {
            Self::Fireworks { token: t, .. }
            | Self::Snow { token: t, .. }
            | Self::SchoolPride { token: t, .. } => *t = token,
        }
        self
    }

    /// Overrides emitter duration in seconds.
    pub fn with_duration(mut self, secs: f64) -> Self {
        let dur = if secs.is_finite() && secs > 0.0 {
            secs
        } else {
            0.0
        };
        match &mut self {
            Self::Fireworks { duration_secs, .. }
            | Self::Snow { duration_secs, .. }
            | Self::SchoolPride { duration_secs, .. } => *duration_secs = dur,
        }
        self
    }

    /// Returns the target container token, if any.
    pub fn target_token(&self) -> Option<&str> {
        match self {
            Self::Fireworks { token, .. }
            | Self::Snow { token, .. }
            | Self::SchoolPride { token, .. } => token.as_deref(),
        }
    }
}

pub(crate) struct DelayedBurst {
    pub(crate) due_at: f64,
    pub(crate) options: ConfettiOptions,
}

pub(crate) struct EmitterRuntime {
    pub(crate) spec: ConfettiEmitterSpec,
    started_at: Option<f64>,
    last_emit_at: Option<f64>,
    accum_secs: f64,
    skew: f32,
    rng: ConfettiRng,
}

impl EmitterRuntime {
    pub(crate) fn new(spec: ConfettiEmitterSpec, now: Option<f64>) -> Self {
        Self {
            spec,
            started_at: now,
            last_emit_at: None,
            accum_secs: 0.0,
            skew: 1.0,
            rng: ConfettiRng::new(next_rng_seed(None, now.unwrap_or(0.0))),
        }
    }

    /// Emits due options into `out`. Returns `true` if emitter remains active.
    pub(crate) fn step(&mut self, now: f64, out: &mut Vec<ConfettiOptions>) -> bool {
        let start = *self.started_at.get_or_insert(now);
        let elapsed = (now - start).max(0.0);

        match &self.spec {
            ConfettiEmitterSpec::Fireworks {
                token,
                duration_secs,
                interval_secs,
            } => {
                if *duration_secs <= 0.0 || elapsed >= *duration_secs {
                    return false;
                }
                let interval = interval_secs.max(0.05);
                let due = match self.last_emit_at {
                    None => true,
                    Some(prev) => now - prev >= interval,
                };
                if due {
                    self.last_emit_at = Some(now);
                    let time_left = (duration_secs - elapsed).max(0.0);
                    let count = (50.0 * (time_left / duration_secs)) as usize;
                    if count > 0 {
                        out.push(
                            ConfettiOptions::new()
                                .token(token.clone().unwrap_or_default())
                                .start_velocity(30.0)
                                .spread(360.0)
                                .ticks(60)
                                .particle_count(count)
                                .origin(
                                    self.rng.next_range(0.1, 0.3),
                                    self.rng.next_f32() - 0.2,
                                ),
                        );
                        out.push(
                            ConfettiOptions::new()
                                .token(token.clone().unwrap_or_default())
                                .start_velocity(30.0)
                                .spread(360.0)
                                .ticks(60)
                                .particle_count(count)
                                .origin(
                                    self.rng.next_range(0.7, 0.9),
                                    self.rng.next_f32() - 0.2,
                                ),
                        );
                    }
                }
                true
            }
            ConfettiEmitterSpec::Snow {
                token,
                duration_secs,
                colors,
            } => {
                if *duration_secs <= 0.0 || elapsed >= *duration_secs {
                    return false;
                }
                let prev = self.last_emit_at.replace(now).unwrap_or(now);
                self.accum_secs += (now - prev).clamp(0.0, 0.1);
                let mut steps = if prev == now && self.accum_secs == 0.0 {
                    1
                } else {
                    0
                };
                while self.accum_secs >= STEP_HZ && steps < 4 {
                    self.accum_secs -= STEP_HZ;
                    steps += 1;
                }
                for _ in 0..steps {
                    let rem = (duration_secs - elapsed).max(0.0);
                    let ticks = (500.0 * (rem / duration_secs)).max(200.0) as u32;
                    self.skew = (self.skew - 0.001).max(0.8);
                    let palette = if colors.is_empty() {
                        vec![hex(0xffffff)]
                    } else {
                        colors.clone()
                    };
                    out.push(
                        ConfettiOptions::new()
                            .token(token.clone().unwrap_or_default())
                            .particle_count(1)
                            .start_velocity(0.0)
                            .ticks(ticks)
                            .origin(
                                self.rng.next_f32(),
                                self.rng.next_f32() * self.skew - 0.2,
                            )
                            .colors(palette)
                            .shapes([ConfettiShape::Circle])
                            .gravity(self.rng.next_range(0.4, 0.6))
                            .scalar(self.rng.next_range(0.4, 1.0))
                            .drift(self.rng.next_range(-0.4, 0.4)),
                    );
                }
                true
            }
            ConfettiEmitterSpec::SchoolPride {
                token,
                duration_secs,
                colors,
            } => {
                if *duration_secs <= 0.0 || elapsed >= *duration_secs {
                    return false;
                }
                let prev = self.last_emit_at.replace(now).unwrap_or(now);
                self.accum_secs += (now - prev).clamp(0.0, 0.1);
                let mut steps = if prev == now && self.accum_secs == 0.0 {
                    1
                } else {
                    0
                };
                while self.accum_secs >= STEP_HZ && steps < 4 {
                    self.accum_secs -= STEP_HZ;
                    steps += 1;
                }
                let palette = if colors.is_empty() {
                    vec![hex(0xbb0000), hex(0xffffff)]
                } else {
                    colors.clone()
                };
                for _ in 0..steps {
                    out.push(
                        ConfettiOptions::new()
                            .token(token.clone().unwrap_or_default())
                            .particle_count(2)
                            .angle(60.0)
                            .spread(55.0)
                            .origin(0.0, 0.5)
                            .colors(palette.clone()),
                    );
                    out.push(
                        ConfettiOptions::new()
                            .token(token.clone().unwrap_or_default())
                            .particle_count(2)
                            .angle(120.0)
                            .spread(55.0)
                            .origin(1.0, 0.5)
                            .colors(palette.clone()),
                    );
                }
                true
            }
        }
    }
}
