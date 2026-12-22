//! Pure physics, deterministic PRNG, and GPU triangle mesh packing for [`super::ConfettiCannon`],
//! faithfully matching `canvas-confetti` / HandyControls `ConfettiCannon`.

use std::f32::consts::{PI, TAU};

use rune::{Color, Shape};

use antd_tokens::types::{hex, parse_hex};

/// Maximum concurrent live particles retained per cannon (FIFO eviction past cap).
pub const MAX_PARTICLES_PER_CANNON: usize = 2000;

const CIRCLE_SEGMENTS: usize = 14;
const STAR_SPIKES: usize = 5;

/// Built-in 7-color default palette matching `canvas-confetti` and HandyControls `ConfettiCannon`.
pub fn default_confetti_colors() -> Vec<Color> {
    vec![
        hex(0x26ccff),
        hex(0xa25afd),
        hex(0xff5e7e),
        hex(0x88ff5a),
        hex(0xfcff42),
        hex(0xffa62d),
        hex(0xff36ff),
    ]
}

/// Particle silhouette rendered by [`super::ConfettiCannon`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ConfettiShape {
    #[default]
    Square,
    Circle,
    Star,
}

impl ConfettiShape {
    /// Parses `"square"`, `"circle"`, or `"star"` (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "square" => Some(Self::Square),
            "circle" => Some(Self::Circle),
            "star" => Some(Self::Star),
            _ => None,
        }
    }
}

/// Pure-Rust SplitMix64 PRNG for deterministic seeded bursts and zero extra dependencies.
#[derive(Clone, Debug)]
pub(crate) struct ConfettiRng {
    state: u64,
}

impl ConfettiRng {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed },
        }
    }

    #[inline]
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0.0, 1.0)`.
    #[inline]
    pub(crate) fn next_f32(&mut self) -> f32 {
        let bits = self.next_u64() >> 40; // 24-bit mantissa precision
        (bits as f32) * (1.0 / ((1u32 << 24) as f32))
    }

    #[inline]
    pub(crate) fn next_range(&mut self, min: f32, max: f32) -> f32 {
        min + self.next_f32() * (max - min)
    }

    #[inline]
    pub(crate) fn next_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            0
        } else {
            (self.next_u64() as usize) % upper
        }
    }
}

/// Configuration for a [`super::ConfettiCannon`] burst, mirroring HandyControls
/// `ConfettiCannon.Options` defaults 1:1.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfettiOptions {
    /// Target container token (`None` fires on the global window overlay).
    pub token: Option<String>,
    /// Number of confetti particles spawned by this burst (default `50`).
    pub particle_count: usize,
    /// Launch angle in degrees (`90.0` = straight up, `0.0` = right, `180.0` = left).
    pub angle: f32,
    /// Cone spread angle in degrees (default `45.0`).
    pub spread: f32,
    /// Initial launch speed in px per 60Hz tick (default `45.0`).
    pub start_velocity: f32,
    /// Per-60Hz-tick velocity damping multiplier in `(0, 1]` (default `0.9`).
    pub decay: f32,
    /// Downward gravity factor (default `1.0`, internally scaled `3.0 * gravity`).
    pub gravity: f32,
    /// Horizontal wind drift per 60Hz tick (default `0.0`).
    pub drift: f32,
    /// Particle lifetime in 60Hz ticks (default `200`, ~`3.33s`).
    pub ticks: u32,
    /// Normalized `[x, y]` origin within the target canvas (`[0.5, 0.5]` = center).
    pub origin: [f32; 2],
    /// Candidate shapes sampled uniformly per particle (default `[Square, Circle]`).
    pub shapes: Vec<ConfettiShape>,
    /// Palette cycled per particle (`colors[i % colors.len()]`).
    pub colors: Vec<Color>,
    /// Uniform particle scale multiplier (default `1.0`).
    pub scalar: f32,
    /// Disables 3D wobble/tilt flutter when `true` (default `false`).
    pub flat: bool,
    /// Optional deterministic seed (when `None`, uses entropy derived from counter/clock).
    pub seed: Option<u64>,
}

impl Default for ConfettiOptions {
    fn default() -> Self {
        Self {
            token: None,
            particle_count: 50,
            angle: 90.0,
            spread: 45.0,
            start_velocity: 45.0,
            decay: 0.9,
            gravity: 1.0,
            drift: 0.0,
            ticks: 200,
            origin: [0.5, 0.5],
            shapes: vec![ConfettiShape::Square, ConfettiShape::Circle],
            colors: default_confetti_colors(),
            scalar: 1.0,
            flat: false,
            seed: None,
        }
    }
}

impl ConfettiOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn token(mut self, token: impl Into<String>) -> Self {
        let s = token.into();
        self.token = if s.is_empty() { None } else { Some(s) };
        self
    }

    pub fn particle_count(mut self, count: usize) -> Self {
        self.particle_count = count;
        self
    }

    pub fn angle(mut self, angle: f32) -> Self {
        self.angle = if angle.is_finite() { angle } else { 90.0 };
        self
    }

    pub fn spread(mut self, spread: f32) -> Self {
        self.spread = if spread.is_finite() { spread.max(0.0) } else { 45.0 };
        self
    }

    pub fn start_velocity(mut self, velocity: f32) -> Self {
        self.start_velocity = if velocity.is_finite() { velocity } else { 45.0 };
        self
    }

    pub fn decay(mut self, decay: f32) -> Self {
        self.decay = if decay.is_finite() { decay.clamp(0.0, 1.0) } else { 0.9 };
        self
    }

    pub fn gravity(mut self, gravity: f32) -> Self {
        self.gravity = if gravity.is_finite() { gravity } else { 1.0 };
        self
    }

    pub fn drift(mut self, drift: f32) -> Self {
        self.drift = if drift.is_finite() { drift } else { 0.0 };
        self
    }

    pub fn ticks(mut self, ticks: u32) -> Self {
        self.ticks = ticks.max(1);
        self
    }

    pub fn origin(mut self, x: f32, y: f32) -> Self {
        self.origin = [
            if x.is_finite() { x } else { 0.5 },
            if y.is_finite() { y } else { 0.5 },
        ];
        self
    }

    pub fn shapes(mut self, shapes: impl IntoIterator<Item = ConfettiShape>) -> Self {
        let collected: Vec<ConfettiShape> = shapes.into_iter().collect();
        if !collected.is_empty() {
            self.shapes = collected;
        }
        self
    }

    pub fn colors(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        let collected: Vec<Color> = colors.into_iter().collect();
        if !collected.is_empty() {
            self.colors = collected;
        }
        self
    }

    /// Parses `#RRGGBB` / `#RRGGBBAA` CSS hex strings into linear-sRGB [`Color`] entries.
    pub fn hex_colors(mut self, hex_list: &[&str]) -> Self {
        let parsed: Vec<Color> = hex_list.iter().filter_map(|s| parse_hex(s)).collect();
        if !parsed.is_empty() {
            self.colors = parsed;
        }
        self
    }

    pub fn scalar(mut self, scalar: f32) -> Self {
        self.scalar = if scalar.is_finite() && scalar > 0.0 {
            scalar
        } else {
            1.0
        };
        self
    }

    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }
}

/// Single simulated confetti particle matching HandyControls `Confetti` physics fields.
#[derive(Clone, Debug)]
pub(crate) struct ConfettiParticle {
    pub x: f32,
    pub y: f32,
    pub wobble: f32,
    pub wobble_speed: f32,
    pub velocity: f32,
    pub angle_2d: f32,
    pub tilt_angle: f32,
    pub color: Color,
    pub shape: ConfettiShape,
    pub tick: f32,
    pub total_ticks: f32,
    pub decay: f32,
    pub drift: f32,
    pub random_value: f32,
    pub tilt_sin: f32,
    pub tilt_cos: f32,
    pub wobble_x: f32,
    pub wobble_y: f32,
    pub gravity: f32,
    pub scalar: f32,
    pub oval_scalar: f32,
    pub flat: bool,
}

impl ConfettiParticle {
    pub(crate) fn spawn(
        options: &ConfettiOptions,
        index: usize,
        size: [f32; 2],
        colors: &[Color],
        shapes: &[ConfettiShape],
        rng: &mut ConfettiRng,
    ) -> Self {
        let rad_angle = (270.0 - options.angle).to_radians();
        let rad_spread = options.spread.to_radians();
        let x = options.origin[0] * size[0];
        let y = options.origin[1] * size[1];
        let wobble = rng.next_f32() * 10.0;
        let wobble_speed = (rng.next_f32() * 0.1 + 0.05).min(0.11);
        let velocity = options.start_velocity * 0.5 + rng.next_f32() * options.start_velocity;
        let angle_2d = -rad_angle + (0.5 * rad_spread - rng.next_f32() * rad_spread);
        let tilt_angle = (rng.next_f32() * 0.5 + 0.25) * PI;
        let color = colors[index % colors.len()];
        let shape = shapes[rng.next_usize(shapes.len())];
        let scalar = options.scalar;
        let flat = options.flat;

        let (wobble_val, wobble_x, wobble_y, tilt_sin, tilt_cos, random_value) = if flat {
            (0.0, x + 10.0 * scalar, y + 10.0 * scalar, 0.0, 0.0, 1.0)
        } else {
            (
                wobble,
                x + 10.0 * scalar * wobble.cos(),
                y + 10.0 * scalar * wobble.sin(),
                tilt_angle.sin(),
                tilt_angle.cos(),
                rng.next_f32() + 2.0,
            )
        };

        Self {
            x,
            y,
            wobble: wobble_val,
            wobble_speed,
            velocity,
            angle_2d,
            tilt_angle,
            color,
            shape,
            tick: 0.0,
            total_ticks: options.ticks.max(1) as f32,
            decay: options.decay,
            drift: options.drift,
            random_value,
            tilt_sin,
            tilt_cos,
            wobble_x,
            wobble_y,
            gravity: options.gravity * 3.0,
            scalar,
            oval_scalar: 0.6,
            flat,
        }
    }

    pub(crate) fn step(&mut self, dt_secs: f64, rng: &mut ConfettiRng) {
        let step = (dt_secs.clamp(0.0, 0.1) * 60.0) as f32;
        if step <= 0.0 {
            return;
        }
        self.x += (self.angle_2d.sin() * self.velocity + self.drift) * step;
        self.y += (self.angle_2d.cos() * self.velocity + self.gravity) * step;
        self.velocity *= self.decay.powf(step);

        let prev_tick_int = self.tick.floor() as i32;
        self.tick += step;
        let next_tick_int = self.tick.floor() as i32;

        if self.flat {
            self.wobble = 0.0;
            self.wobble_x = self.x + 10.0 * self.scalar;
            self.wobble_y = self.y + 10.0 * self.scalar;
            self.tilt_sin = 0.0;
            self.tilt_cos = 0.0;
            self.random_value = 1.0;
        } else {
            self.wobble += self.wobble_speed * step;
            self.wobble_x = self.x + 10.0 * self.scalar * self.wobble.cos();
            self.wobble_y = self.y + 10.0 * self.scalar * self.wobble.sin();
            self.tilt_angle += 0.1 * step;
            self.tilt_sin = self.tilt_angle.sin();
            self.tilt_cos = self.tilt_angle.cos();
            if next_tick_int > prev_tick_int {
                self.random_value = rng.next_f32() + 2.0;
            }
        }
    }

    #[inline]
    pub(crate) fn is_completed(&self) -> bool {
        self.tick >= self.total_ticks
    }

    #[inline]
    pub(crate) fn alpha(&self) -> f32 {
        (1.0 - (self.tick / self.total_ticks).clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }
}

#[inline]
fn tri_area2(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
}

/// Packs all visible particles into a single hardware-antialiased `Op::Tris` mesh, reusing `shape`.
pub(crate) fn build_confetti_shape(
    particles: &[ConfettiParticle],
    size: [f32; 2],
    mut shape: Shape,
) -> Shape {
    shape.clear();
    let [w, h] = size;
    if w <= 0.0 || h <= 0.0 || particles.is_empty() {
        return shape;
    }

    let margin = 64.0;
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(particles.len() * 12);
    let mut cols: Vec<Color> = Vec::with_capacity(particles.len() * 4);

    for p in particles {
        let a = p.alpha();
        if a <= 0.002 {
            continue;
        }
        if !p.x.is_finite()
            || !p.y.is_finite()
            || p.x < -margin
            || p.x > w + margin
            || p.y < -margin
            || p.y > h + margin
        {
            continue;
        }
        let col = p.color.alpha((p.color.a * a).clamp(0.0, 1.0));
        let x1 = p.x + p.random_value * p.tilt_cos;
        let y1 = p.y + p.random_value * p.tilt_sin;
        let x2 = p.wobble_x + p.random_value * p.tilt_cos;
        let y2 = p.wobble_y + p.random_value * p.tilt_sin;

        match p.shape {
            ConfettiShape::Circle => {
                let rx = (x2 - x1).abs() * p.oval_scalar;
                let ry = (y2 - y1).abs() * p.oval_scalar;
                if rx <= 0.25 || ry <= 0.25 {
                    continue;
                }
                let angle = (18.0 * p.wobble).to_radians();
                let (sa, ca) = angle.sin_cos();
                let center = [p.x, p.y];
                let mut prev = [p.x + rx * ca, p.y + rx * sa];
                for s in 1..=CIRCLE_SEGMENTS {
                    let th = (s as f32) * (TAU / CIRCLE_SEGMENTS as f32);
                    let lx = rx * th.cos();
                    let ly = ry * th.sin();
                    let cur = [p.x + lx * ca - ly * sa, p.y + lx * sa + ly * ca];
                    if tri_area2(center, prev, cur) > 1e-3 {
                        pts.push(center);
                        pts.push(prev);
                        pts.push(cur);
                        cols.push(col);
                    }
                    prev = cur;
                }
            }
            ConfettiShape::Star => {
                let inner_r = 4.0 * p.scalar;
                let outer_r = 8.0 * p.scalar;
                if outer_r <= 0.25 {
                    continue;
                }
                let step = PI / STAR_SPIKES as f32;
                let center = [p.x, p.y];
                let mut rot = 3.0 * PI * 0.5;
                let mut ring = [[0.0_f32; 2]; STAR_SPIKES * 2];
                for k in 0..STAR_SPIKES {
                    ring[k * 2] = [p.x + rot.cos() * outer_r, p.y + rot.sin() * outer_r];
                    rot += step;
                    ring[k * 2 + 1] = [p.x + rot.cos() * inner_r, p.y + rot.sin() * inner_r];
                    rot += step;
                }
                for i in 0..ring.len() {
                    let v0 = ring[i];
                    let v1 = ring[(i + 1) % ring.len()];
                    if tri_area2(center, v0, v1) > 1e-3 {
                        pts.push(center);
                        pts.push(v0);
                        pts.push(v1);
                        cols.push(col);
                    }
                }
            }
            ConfettiShape::Square => {
                let p0 = [p.x, p.y];
                let p1 = [p.wobble_x, y1];
                let p2 = [x2, y2];
                let p3 = [x1, p.wobble_y];
                if tri_area2(p0, p1, p2) > 1e-3 {
                    pts.push(p0);
                    pts.push(p1);
                    pts.push(p2);
                    cols.push(col);
                }
                if tri_area2(p0, p2, p3) > 1e-3 {
                    pts.push(p0);
                    pts.push(p2);
                    pts.push(p3);
                    cols.push(col);
                }
            }
        }
    }

    if !pts.is_empty() {
        shape = shape.triangles(pts, cols);
    }
    shape
}
