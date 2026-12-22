//! Configurable pointer-following pixel loupe (`Magnifier`) with concentric circular or
//! rounded-rectangle lens geometry, 1px crosshair, and tabular coordinate/HEX HUD readouts.

use std::rc::Rc;

use rune::{
    Anim, BoolHandler, Color, Cursor, El, ImageFilter, Pixels, PixelsWrap, PointerEvent,
    PointerHandler, StateAccess, SurfaceFit, Tx, col, el, row, text,
};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{ConcentricRing, PartModifiers, Slot};
use antd_primitives::theme_ext::AntThemeExt;
use antd_tokens::theme::AntTheme;

use crate::locale::DesktopLocale;

/// Semantic sub-parts exposed by [`Magnifier`] for [`PartModifiers<MagnifierPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MagnifierPart {
    Root,
    Surface,
    Loupe,
    Crosshair,
    Hud,
}

/// Outer lens mask geometry supported by [`Magnifier`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MagnifierShape {
    Circle,
    RoundedRect(f32),
}

impl Default for MagnifierShape {
    fn default() -> Self {
        Self::Circle
    }
}

/// Sampled texel position and RGBA color under the magnifier pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MagnifierSample {
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub color: Option<[u8; 4]>,
    pub uv: (f32, f32),
}

pub type MagnifierSampleFn = Rc<dyn Fn(StateAccess<'_>, Option<MagnifierSample>, &mut Tx)>;

#[derive(Clone, Copy, Debug, Default)]
struct MagnifierHoverState {
    active: bool,
    local_x: f32,
    local_y: f32,
    surf_w: f32,
    surf_h: f32,
    window_x: f32,
    window_y: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct MagnifierSizeState {
    surf_w: f32,
    surf_h: f32,
}

fn hover_key(key: &str) -> String {
    format!("{key}::hover")
}

fn size_key(key: &str) -> String {
    format!("{key}::size")
}

fn sample_pixels(
    source: &Pixels,
    local_x: f32,
    local_y: f32,
    surf_w: f32,
    surf_h: f32,
) -> MagnifierSample {
    let w = surf_w.max(1.0);
    let h = surf_h.max(1.0);
    let u = (local_x / w).clamp(0.0, 1.0);
    let v = (local_y / h).clamp(0.0, 1.0);
    if let Some((px, py, rgba)) = source.with_rgba(|pw, ph, bytes| {
        if pw == 0 || ph == 0 {
            return (0, 0, None);
        }
        let ix = ((u * pw as f32).floor() as i64).clamp(0, pw as i64 - 1) as u32;
        let iy = ((v * ph as f32).floor() as i64).clamp(0, ph as i64 - 1) as u32;
        let base = ((iy * pw + ix) * 4) as usize;
        let col = if base + 3 < bytes.len() {
            Some([bytes[base], bytes[base + 1], bytes[base + 2], bytes[base + 3]])
        } else {
            None
        };
        (ix, iy, col)
    }) {
        return MagnifierSample { pixel_x: px, pixel_y: py, color: rgba, uv: (u, v) };
    }
    MagnifierSample {
        pixel_x: local_x.round().max(0.0) as u32,
        pixel_y: local_y.round().max(0.0) as u32,
        color: None,
        uv: (u, v),
    }
}

/// Interactive pixel magnifier loupe bound to a raster [`Pixels`] source and optional surface slot.
#[derive(Clone)]
pub struct Magnifier {
    key: String,
    source: Pixels,
    surface_slot: Option<Slot>,
    scale: f32,
    lens_size: f32,
    shape: MagnifierShape,
    offset: (f32, f32),
    show_crosshair: bool,
    show_hud: bool,
    width: Option<f32>,
    height: Option<f32>,
    disabled: bool,
    on_sample_change: Option<MagnifierSampleFn>,
    parts: PartModifiers<MagnifierPart>,
}

impl Magnifier {
    /// Creates a [`Magnifier`] over `source` with default `4.0x` circular `132px` lens.
    pub fn new(key: impl Into<String>, source: Pixels) -> Self {
        Self {
            key: key.into(),
            source,
            surface_slot: None,
            scale: 4.0,
            lens_size: 132.0,
            shape: MagnifierShape::Circle,
            offset: (18.0, 18.0),
            show_crosshair: true,
            show_hud: true,
            width: None,
            height: None,
            disabled: false,
            on_sample_change: None,
            parts: PartModifiers::default(),
        }
    }

    pub fn surface_slot(mut self, slot: impl Into<Slot>) -> Self {
        self.surface_slot = Some(slot.into());
        self
    }

    pub fn scale(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0.0 {
            self.scale = scale.clamp(1.5, 16.0);
        }
        self
    }

    pub fn lens_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.lens_size = size.clamp(48.0, 280.0);
        }
        self
    }

    pub fn shape(mut self, shape: MagnifierShape) -> Self {
        self.shape = shape;
        self
    }

    pub fn offset(mut self, dx: f32, dy: f32) -> Self {
        self.offset = (dx, dy);
        self
    }

    pub fn show_crosshair(mut self, show: bool) -> Self {
        self.show_crosshair = show;
        self
    }

    pub fn show_hud(mut self, show: bool) -> Self {
        self.show_hud = show;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(32.0));
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(32.0));
        self
    }

    pub fn size(self, width: f32, height: f32) -> Self {
        self.width(width).height(height)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_sample_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Option<MagnifierSample>, &mut Tx) + 'static,
    ) -> Self {
        let cb = Rc::new(f);
        self.on_sample_change = Some(Rc::new(move |sa, sample, tx| {
            if let Some(s) = sa.cast::<S>() {
                cb(s, sample, tx);
            }
        }));
        self
    }

    pub fn map_root<F>(mut self, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_root(f);
        self
    }

    pub fn map_part<F>(mut self, part: MagnifierPart, f: F) -> Self
    where
        F: Fn(El, &AntTheme) -> El + 'static,
    {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<MagnifierPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Renders the bound target surface and emits the popup loupe when hovered.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let dl = cx.locale_ext::<DesktopLocale>();
        let ml = &dl.magnifier;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let hv_key = hover_key(&self.key);
        let sz_key = size_key(&self.key);

        let stored_sz = store.get::<MagnifierSizeState>(&scope, &sz_key).unwrap_or(MagnifierSizeState {
            surf_w: self.width.unwrap_or(240.0),
            surf_h: self.height.unwrap_or(160.0),
        });
        let hover = store.get::<MagnifierHoverState>(&scope, &hv_key).unwrap_or_default();

        let mut surface = el()
            .key(format!("{}/surface", self.key))
            .radius(theme.border_radius)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius)
            .cursor(if self.disabled { Cursor::NotAllowed } else { Cursor::Pointer });

        if let Some(w) = self.width {
            surface = surface.w(w);
        }
        if let Some(h) = self.height {
            surface = surface.h(h);
        }
        if let Some(slot) = &self.surface_slot {
            surface = surface.child(slot.clone().render_styled(cx, theme.font_base(), theme.color_text));
        } else {
            surface = surface.pixels_fit(&self.source, SurfaceFit::Fit);
        }

        if !self.disabled {
            let (st_l, sc_l, sk_l) = (store.clone(), scope.clone(), sz_key);
            surface = surface.on_layout_any(move |rect, tx| {
                let prev = st_l.get::<MagnifierSizeState>(&sc_l, &sk_l).unwrap_or_default();
                if rect[2].is_finite()
                    && rect[3].is_finite()
                    && rect[2] > 4.0
                    && rect[3] > 4.0
                    && ((prev.surf_w - rect[2]).abs() > 0.5 || (prev.surf_h - rect[3]).abs() > 0.5)
                {
                    st_l.set(&sc_l, &sk_l, MagnifierSizeState { surf_w: rect[2], surf_h: rect[3] });
                } else {
                    tx.live_only();
                }
            });

            let (st_m, sc_m, hk_m, src_m, cb_m) = (
                store.clone(),
                scope.clone(),
                hv_key.clone(),
                self.source.clone(),
                self.on_sample_change.clone(),
            );
            surface = surface.on_pointer_move_local_handler(PointerHandler::from_erased(
                move |sa, ev: PointerEvent, tx| {
                    let sw = if ev.w > 1.0 { ev.w } else { stored_sz.surf_w.max(1.0) };
                    let sh = if ev.h > 1.0 { ev.h } else { stored_sz.surf_h.max(1.0) };
                    st_m.set(
                        &sc_m,
                        &hk_m,
                        MagnifierHoverState {
                            active: true,
                            local_x: ev.x.clamp(0.0, sw),
                            local_y: ev.y.clamp(0.0, sh),
                            surf_w: sw,
                            surf_h: sh,
                            window_x: ev.window_x,
                            window_y: ev.window_y,
                        },
                    );
                    if let Some(cb) = &cb_m {
                        let sample = sample_pixels(&src_m, ev.x, ev.y, sw, sh);
                        cb(sa, Some(sample), tx);
                    }
                },
            ));

            let (st_h, sc_h, hk_h, cb_h) = (store, scope, hv_key, self.on_sample_change.clone());
            surface = surface.on_hover_change_handler(BoolHandler::from_erased(move |sa, entered, tx| {
                if !entered {
                    st_h.remove::<MagnifierHoverState>(&sc_h, &hk_h);
                    if let Some(cb) = &cb_h {
                        cb(sa, None, tx);
                    }
                }
            }));
        }

        if hover.active && !self.disabled {
            let sample = sample_pixels(
                &self.source,
                hover.local_x,
                hover.local_y,
                hover.surf_w,
                hover.surf_h,
            );
            let lens_d = self.lens_size;
            let ring_t = match self.shape {
                MagnifierShape::Circle => 3.0,
                MagnifierShape::RoundedRect(_) => 2.0,
            };
            let inner_d = (lens_d - ring_t * 2.0).max(24.0);
            let inner_r = match self.shape {
                MagnifierShape::Circle => inner_d * 0.5,
                MagnifierShape::RoundedRect(r) => (r - ring_t).max(0.0),
            };
            let sw = hover.surf_w.max(1.0) * self.scale;
            let sh = hover.surf_h.max(1.0) * self.scale;
            let ox = inner_d * 0.5 - sample.uv.0 * sw;
            let oy = inner_d * 0.5 - sample.uv.1 * sh;
            let filter = if self.scale >= 3.0 {
                ImageFilter::Nearest
            } else {
                ImageFilter::Linear
            };

            let mut zoomed = el()
                .key(format!("{}/zoomed", self.key))
                .size(inner_d, inner_d)
                .radius(inner_r)
                .clip_rounded(inner_r)
                .pixels_wrap(&self.source, [ox, oy, sw, sh], PixelsWrap::Extend)
                .image_filter(filter)
                .inert();

            if self.show_crosshair {
                let half = inner_d * 0.5;
                let ch_h = el()
                    .key(format!("{}/crosshair-h", self.key))
                    .pin(Some(0.0), Some(half - 0.5), Some(0.0), None)
                    .h(1.0)
                    .fill(theme.primary.base.alpha(0.88))
                    .inert();
                let ch_v = el()
                    .key(format!("{}/crosshair-v", self.key))
                    .pin(Some(half - 0.5), Some(0.0), None, Some(0.0))
                    .w(1.0)
                    .fill(theme.primary.base.alpha(0.88))
                    .inert();
                let ch_wrap = el()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .inert()
                    .child(ch_h)
                    .child(ch_v);
                zoomed = zoomed.child(self.parts.apply_part(MagnifierPart::Crosshair, ch_wrap, theme));
            }

            let lens_frame = match self.shape {
                MagnifierShape::Circle => ConcentricRing::new(
                    lens_d,
                    ring_t,
                    theme.primary.base,
                    theme.color_bg_elevated,
                )
                .key(format!("{}/loupe-ring", self.key))
                .child(zoomed)
                .build(),
                MagnifierShape::RoundedRect(r) => el()
                    .key(format!("{}/loupe-box", self.key))
                    .size(lens_d, lens_d)
                    .radius(r)
                    .fill(theme.color_bg_elevated)
                    .border(ring_t, theme.primary.base)
                    .center()
                    .child(zoomed),
            };
            let mut loupe_col = col()
                .w_fit()
                .h_fit()
                .gap(theme.padding_xxs)
                .items_center()
                .child(theme.apply_shadow(lens_frame, &theme.box_shadow_secondary));

            if self.show_hud {
                let zoom_lbl = ml.format_zoom(self.scale);
                let coord_lbl = ml.format_coordinates(sample.pixel_x, sample.pixel_y);
                let mut hud_row = row()
                    .w_fit()
                    .h_fit()
                    .px(8.0)
                    .py(3.0)
                    .gap(6.0)
                    .items_center()
                    .radius(theme.border_radius_sm)
                    .fill(theme.color_bg_elevated.alpha(0.95))
                    .border(1.0, theme.color_border_secondary)
                    .child(
                        text(zoom_lbl)
                            .key(format!("{}/hud-zoom", self.key))
                            .font(theme.font_tabular(theme.font_size_sm))
                            .color(theme.primary.base),
                    )
                    .child(
                        text(coord_lbl)
                            .key(format!("{}/hud-coords", self.key))
                            .font(theme.font_tabular(theme.font_size_sm))
                            .color(theme.color_text),
                    );
                if let Some([r, g, b, _a]) = sample.color {
                    let swatch_col = Color::srgba_u8(r, g, b, 255);
                    let hex_lbl = format!("#{r:02X}{g:02X}{b:02X}");
                    hud_row = hud_row
                        .child(
                            el()
                                .size(10.0, 10.0)
                                .radius(2.0)
                                .fill(swatch_col)
                                .border(1.0, theme.color_border),
                        )
                        .child(
                            text(hex_lbl)
                                .key(format!("{}/hud-hex", self.key))
                                .font(theme.font_tabular(theme.font_size_sm))
                                .color(theme.color_text_secondary),
                        );
                }
                loupe_col = loupe_col.child(self.parts.apply_part(MagnifierPart::Hud, hud_row, theme));
            }

            let vp_w = theme.viewport_width.max(320.0);
            let vp_h = theme.viewport_height.max(240.0);
            let hud_est_w = if self.show_hud {
                if sample.color.is_some() { 184.0 } else { 116.0 }
            } else {
                0.0
            };
            let box_w = lens_d.max(hud_est_w);
            let est_h = lens_d + if self.show_hud { 32.0 } else { 0.0 };
            let raw_x = hover.window_x + self.offset.0;
            let raw_y = hover.window_y + self.offset.1;
            let px = if raw_x + box_w > vp_w - 6.0 {
                (hover.window_x - self.offset.0 - box_w).max(4.0)
            } else {
                raw_x.clamp(4.0, (vp_w - box_w - 4.0).max(4.0))
            };
            let py = if raw_y + est_h > vp_h - 6.0 {
                (hover.window_y - self.offset.1 - est_h).max(4.0)
            } else {
                raw_y.clamp(4.0, (vp_h - est_h - 4.0).max(4.0))
            };

            let loupe = el()
                .key(format!("{}/loupe", self.key))
                .role("tooltip")
                .label(ml.loupe_aria.clone())
                .w_fit()
                .h_fit()
                .pin(Some(px), Some(py), None, None)
                .frame_motion(Anim::INSTANT)
                .inert()
                .child(loupe_col);
            cx.push_popup(self.parts.apply_part(MagnifierPart::Loupe, loupe, theme));
        }

        let root = el()
            .key(self.key.clone())
            .w_fit()
            .h_fit()
            .child(self.parts.apply_part(MagnifierPart::Surface, surface, theme));
        let root = self.parts.apply_part(MagnifierPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use rune::{Pixels, col};

    use antd_primitives::testing::RuneTestHarness;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;

    use super::*;

    fn gradient_pixels(w: u32, h: u32) -> Pixels {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let r = if x > 100 && y > 60 { 0x16 } else { ((x * 255) / w.max(1)) as u8 };
                let g = if x > 100 && y > 60 { 0x77 } else { ((y * 255) / h.max(1)) as u8 };
                let b = if x > 100 && y > 60 { 0xFF } else { 0x40 };
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        Pixels::from_rgba(w, h, rgba)
    }

    #[derive(Default)]
    struct MagState {
        samples: RefCell<Vec<Option<MagnifierSample>>>,
    }

    #[test]
    fn magnifier_hover_activates_scaled_loupe_hud_and_leaves_idle() {
        let pixels = gradient_pixels(240, 160);
        let mut h = RuneTestHarness::with_config(
            MagState::default(),
            move |_, cx| {
                col().items_start().child(
                    Magnifier::new("mag", pixels.clone())
                        .size(240.0, 160.0)
                        .scale(6.0)
                        .on_sample_change::<MagState>(|s, sample, _| s.samples.borrow_mut().push(sample))
                        .build(cx),
                )
            },
            (480.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);
        assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("mag/loupe")));

        let surf = h.elements().into_iter().find(|e| e.key.as_deref() == Some("mag/surface")).unwrap();
        h.runtime_mut().pointer_move(surf.rect[0] + 120.0, surf.rect[1] + 80.0);
        h.pump_frames(2, 0.016);

        assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("mag/loupe")));
        let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts.iter().any(|t| t == "6x"), "expected 6x zoom badge, got {texts:?}");
        assert!(texts.iter().any(|t| t == "#1677FF"), "expected #1677FF hex readout, got {texts:?}");
        assert!(texts.iter().any(|t| t.starts_with("(120, ")));

        // Move pointer out -> loupe hides and runtime settles to 0-FPS idle.
        h.runtime_mut().pointer_move(460.0, 300.0);
        let _ = h.pump_until_idle(0.016, 60);
        assert!(h.elements().into_iter().all(|e| e.key.as_deref() != Some("mag/loupe")));
        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn magnifier_locale_switch_and_rounded_rect_frame() {
        let pixels = gradient_pixels(160, 120);
        let mut h = RuneTestHarness::with_config(
            (),
            move |_, cx| {
                col().items_start().child(
                    Magnifier::new("rmag", pixels.clone())
                        .size(160.0, 120.0)
                        .scale(4.0)
                        .shape(MagnifierShape::RoundedRect(12.0))
                        .build(cx),
                )
            },
            (400.0, 260.0),
            ThemeConfig::default(),
            AntLocale::zh_cn(),
        );
        h.pump_frames(2, 0.016);

        let surf = h.elements().into_iter().find(|e| e.key.as_deref() == Some("rmag/surface")).unwrap();
        h.runtime_mut().pointer_move(surf.rect[0] + 60.0, surf.rect[1] + 50.0);
        h.pump_frames(2, 0.016);

        assert!(h.elements().into_iter().any(|e| e.key.as_deref() == Some("rmag/loupe-box")));
        let texts: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts.iter().any(|t| t == "4×"), "expected zh-CN 4× badge, got {texts:?}");
    }

    #[test]
    fn magnifier_flips_inside_1080p_bottom_right_and_samples_small_surface_slot() {
        let pixels = gradient_pixels(120, 80);
        let mut h = RuneTestHarness::with_config(
            MagState::default(),
            move |_, cx| {
                col()
                    .w_full()
                    .h_full()
                    .justify_end()
                    .items_end()
                    .padding(16.0)
                    .child(
                        Magnifier::new("brmag", pixels.clone())
                            .surface_slot(el().size(120.0, 80.0))
                            .lens_size(72.0)
                            .scale(4.0)
                            .on_sample_change::<MagState>(|s, sample, _| {
                                s.samples.borrow_mut().push(sample);
                            })
                            .build(cx),
                    )
            },
            (1920.0, 1080.0),
            ThemeConfig::default(),
            AntLocale::zh_cn(),
        );
        h.pump_frames(2, 0.016);

        let surf = h.elements().into_iter().find(|e| e.key.as_deref() == Some("brmag/surface")).unwrap();
        h.runtime_mut().pointer_move(surf.rect[0] + 60.0, surf.rect[1] + 40.0);
        h.pump_frames(2, 0.016);

        let loupe = h.elements().into_iter().find(|e| e.key.as_deref() == Some("brmag/loupe")).unwrap();
        assert!(
            loupe.rect[0] >= 0.0
                && loupe.rect[0] + loupe.rect[2] <= 1920.0
                && loupe.rect[1] >= 0.0
                && loupe.rect[1] + loupe.rect[3] <= 1080.0,
            "loupe escaped 1920x1080 viewport: {:?}",
            loupe.rect
        );
        let last_sample = h.state().samples.borrow().last().copied().flatten().unwrap();
        assert_eq!((last_sample.pixel_x, last_sample.pixel_y), (60, 40));
    }
}
