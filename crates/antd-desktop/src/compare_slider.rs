//! Interactive split-curtain comparison slider (`CompareSlider`) supporting horizontal and
//! vertical axes, non-reflowing fixed-inner-size clipping, anti-aliased `ConcentricRing` handle,
//! `DragSession` 1:1 drag with `Escape` rollback, keyboard stepping, and localized Before/After badges.

use std::rc::Rc;

use rune::{Anim, Color, Cursor, Drag, DragHandler, El, Key, KeyHandler, Phase, StateAccess, Tx, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, DOWN, LEFT, RIGHT, UP};
use antd_primitives::primitives::{ConcentricRing, DragOutcome, DragSession, PartModifiers, Slot};
use antd_tokens::theme::AntTheme;

use crate::locale::DesktopLocale;

/// Split axis for [`CompareSlider`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CompareOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Semantic sub-parts exposed by [`CompareSlider`] for [`PartModifiers<CompareSliderPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompareSliderPart {
    Root,
    SourcePane,
    TargetPane,
    Divider,
    Handle,
    BeforeBadge,
    AfterBadge,
}

pub type CompareChangeFn = Rc<dyn Fn(StateAccess<'_>, f32, &mut Tx)>;

#[derive(Clone, Copy, Debug)]
struct CompareSizeState {
    width: f32,
    height: f32,
    measured: bool,
}

impl Default for CompareSizeState {
    fn default() -> Self {
        Self {
            width: 360.0,
            height: 240.0,
            measured: false,
        }
    }
}

fn ratio_store_key(key: &str) -> String {
    format!("{key}::ratio")
}

fn size_store_key(key: &str) -> String {
    format!("{key}::size")
}

/// Split-curtain visual comparison slider overlaying `source` over `target`.
#[derive(Clone)]
pub struct CompareSlider {
    key: String,
    source: Slot,
    target: Slot,
    orientation: CompareOrientation,
    width: Option<f32>,
    height: f32,
    value: Option<f32>,
    default_value: f32,
    step: f32,
    show_badges: bool,
    before_label: Option<String>,
    after_label: Option<String>,
    disabled: bool,
    on_change: Option<CompareChangeFn>,
    parts: PartModifiers<CompareSliderPart>,
}

impl CompareSlider {
    /// Creates a [`CompareSlider`] comparing `source` (Before / top-left) against `target` (After / bottom-right).
    pub fn new(key: impl Into<String>, source: impl Into<Slot>, target: impl Into<Slot>) -> Self {
        Self {
            key: key.into(),
            source: source.into(),
            target: target.into(),
            orientation: CompareOrientation::Horizontal,
            width: None,
            height: 240.0,
            value: None,
            default_value: 0.5,
            step: 0.05,
            show_badges: true,
            before_label: None,
            after_label: None,
            disabled: false,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn orientation(mut self, orientation: CompareOrientation) -> Self { self.orientation = orientation; self }
    pub fn width(mut self, width: f32) -> Self { self.width = Some(width.max(48.0)); self }
    pub fn height(mut self, height: f32) -> Self { self.height = height.max(48.0); self }
    pub fn size(self, width: f32, height: f32) -> Self { self.width(width).height(height) }
    pub fn value(mut self, ratio: f32) -> Self { self.value = Some(clamp_ratio(ratio)); self }
    pub fn default_value(mut self, ratio: f32) -> Self { self.default_value = clamp_ratio(ratio); self }

    pub fn step(mut self, step: f32) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step.clamp(0.005, 0.5);
        }
        self
    }

    pub fn show_badges(mut self, show: bool) -> Self { self.show_badges = show; self }
    pub fn before_label(mut self, label: impl Into<String>) -> Self { self.before_label = Some(label.into()); self }
    pub fn after_label(mut self, label: impl Into<String>) -> Self { self.after_label = Some(label.into()); self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }

    pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(move |sa, v, tx| {
            if let Some(s) = sa.cast::<S>() {
                f(s, v, tx);
            }
        }));
        self
    }

    pub fn on_change_handler(mut self, f: impl Fn(StateAccess<'_>, f32, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self { self.parts.push_root(f); self }

    pub fn map_part(
        mut self,
        part: CompareSliderPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<CompareSliderPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Reads the current uncontrolled split ratio in `[0.0, 1.0]` from [`WidgetStore`].
    pub fn current_ratio(cx: &UiCtx, key: &str) -> Option<f32> {
        cx.store().get::<f32>(cx.scope(), &ratio_store_key(key))
    }

    /// Builds the [`CompareSlider`] UI element under `&UiCtx`.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let dl = cx.locale_ext::<DesktopLocale>();
        let cl = &dl.compare_slider;
        let scope = cx.scope().to_owned();
        let store = cx.store().clone();
        let controlled = self.value.is_some();

        let ratio = store
            .resolve_state(&scope, &ratio_store_key(&self.key), self.value.as_ref(), || {
                self.default_value
            })
            .clamp(0.0, 1.0);

        let fallback_w = self.width.unwrap_or(360.0);
        let measured = store.get_or_insert_with(&scope, &size_store_key(&self.key), || CompareSizeState {
            width: fallback_w,
            height: self.height,
            measured: false,
        });
        let eff_w = if measured.measured {
            measured.width
        } else {
            self.width.unwrap_or(measured.width)
        }
        .max(48.0);
        let eff_h = if measured.measured { measured.height } else { self.height }.max(48.0);

        let target_pane = el()
            .key(format!("{}/target", self.key))
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .w_full()
            .h_full()
            .clip_soft(0.0)
            .child(self.target.render_styled(cx, theme.font_base(), theme.color_text));
        let target_pane = self.parts.apply_part(CompareSliderPart::TargetPane, target_pane, theme);

        let source_inner = el()
            .key(format!("{}/source-inner", self.key))
            .w(eff_w)
            .h(eff_h)
            .shrink_by(0.0)
            .frame_motion(Anim::INSTANT)
            .child(self.source.render_styled(cx, theme.font_base(), theme.color_text));

        let curtain_el = match self.orientation {
            CompareOrientation::Horizontal => el()
                .key(format!("{}/curtain", self.key))
                .grow(ratio)
                .flex_basis(0.0)
                .min_w(0.0)
                .h_full()
                .clip_soft(0.0)
                .frame_motion(Anim::INSTANT)
                .child(source_inner),
            CompareOrientation::Vertical => el()
                .key(format!("{}/curtain", self.key))
                .w_full()
                .grow(ratio)
                .flex_basis(0.0)
                .min_h(0.0)
                .clip_soft(0.0)
                .frame_motion(Anim::INSTANT)
                .child(source_inner),
        };
        let curtain_el = self.parts.apply_part(CompareSliderPart::SourcePane, curtain_el, theme);
        let source_pane = match self.orientation {
            CompareOrientation::Horizontal => rune::row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(curtain_el)
                .child(el().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_w(0.0).h_full()),
            CompareOrientation::Vertical => rune::col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(curtain_el)
                .child(el().w_full().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_h(0.0)),
        };

        let span_px = match self.orientation {
            CompareOrientation::Horizontal => eff_w,
            CompareOrientation::Vertical => eff_h,
        };

        let divider_raw = match self.orientation {
            CompareOrientation::Horizontal => el()
                .key(format!("{}/divider", self.key))
                .w(2.0)
                .h_full()
                .fill(Color::WHITE.alpha(0.92))
                .inert()
                .frame_motion(Anim::INSTANT),
            CompareOrientation::Vertical => el()
                .key(format!("{}/divider", self.key))
                .w_full()
                .h(2.0)
                .fill(Color::WHITE.alpha(0.92))
                .inert()
                .frame_motion(Anim::INSTANT),
        };
        let divider_part = self.parts.apply_part(CompareSliderPart::Divider, divider_raw, theme);
        let divider_el = match self.orientation {
            CompareOrientation::Horizontal => rune::row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(el().grow(ratio).flex_basis(0.0).min_w(0.0).h_full())
                .child(
                    el().w(0.0)
                        .h_full()
                        .frame_motion(Anim::INSTANT)
                        .child(divider_part.pin(Some(-1.0), Some(0.0), None, Some(0.0))),
                )
                .child(el().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_w(0.0).h_full()),
            CompareOrientation::Vertical => rune::col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .child(el().w_full().grow(ratio).flex_basis(0.0).min_h(0.0))
                .child(
                    el().w_full()
                        .h(0.0)
                        .frame_motion(Anim::INSTANT)
                        .child(divider_part.pin(Some(0.0), Some(-1.0), Some(0.0), None)),
                )
                .child(el().w_full().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_h(0.0)),
        };

        let handle_ring = ConcentricRing::new(32.0, 2.0, theme.primary.base, theme.color_bg_elevated)
            .key(format!("{}/handle-ring", self.key))
            .group_outer_color(theme.primary.hover)
            .child(match self.orientation {
                CompareOrientation::Horizontal => row()
                    .gap(1.0)
                    .center()
                    .child(AntIcon::new(&LEFT).size(10.0).color(theme.primary.base).build(cx))
                    .child(AntIcon::new(&RIGHT).size(10.0).color(theme.primary.base).build(cx)),
                CompareOrientation::Vertical => el()
                    .center()
                    .child(
                        rune::col()
                            .gap(1.0)
                            .center()
                            .child(AntIcon::new(&UP).size(10.0).color(theme.primary.base).build(cx))
                            .child(AntIcon::new(&DOWN).size(10.0).color(theme.primary.base).build(cx)),
                    ),
            })
            .build();

        let mut handle = el()
            .key(format!("{}/handle", self.key))
            .role("slider")
            .label(cl.handle_aria.clone())
            .size(36.0, 36.0)
            .center()
            .frame_motion(Anim::INSTANT)
            .hover_group_pointer()
            .focusable(!self.disabled)
            .keyboard_focus_only()
            .cursor(if self.disabled {
                Cursor::NotAllowed
            } else if self.orientation == CompareOrientation::Horizontal {
                Cursor::ResizeEw
            } else {
                Cursor::ResizeNs
            })
            .child(handle_ring);

        if !self.disabled {
            let session = match self.orientation {
                CompareOrientation::Horizontal => DragSession::horizontal().range(0.0, 1.0),
                CompareOrientation::Vertical => DragSession::vertical().range(0.0, 1.0),
            };
            let (st_d, sc_d, rk_d, sk_d, cb_d, ctrl_v) = (
                store.clone(),
                scope.clone(),
                ratio_store_key(&self.key),
                size_store_key(&self.key),
                self.on_change.clone(),
                self.value,
            );
            let orient = self.orientation;
            let default_r = self.default_value;
            handle = handle.on_drag_handler(DragHandler::from_erased(move |mut sa, d: &mut Drag, tx: &mut Tx| {
                let live_span = st_d
                    .get::<CompareSizeState>(&sc_d, &sk_d)
                    .filter(|sz| sz.measured)
                    .map_or(span_px, |sz| match orient {
                        CompareOrientation::Horizontal => sz.width,
                        CompareOrientation::Vertical => sz.height,
                    })
                    .max(1.0);
                let start_r = if d.phase == Phase::Down {
                    ctrl_v.unwrap_or_else(|| st_d.get::<f32>(&sc_d, &rk_d).unwrap_or(default_r))
                } else {
                    d.data
                };
                match session.step_delta_domain(d, start_r, live_span) {
                    DragOutcome::Start(_) => tx.live_only(),
                    DragOutcome::Move(next_r) | DragOutcome::Commit(next_r) => {
                        if !controlled {
                            st_d.set(&sc_d, &rk_d, next_r);
                        }
                        tx.instant();
                        if let Some(f) = &cb_d {
                            f(sa.reborrow(), next_r, tx);
                        }
                    }
                    DragOutcome::Cancelled(saved_r) => {
                        if !controlled {
                            st_d.set(&sc_d, &rk_d, saved_r);
                        }
                        tx.instant();
                        if let Some(f) = &cb_d {
                            f(sa, saved_r, tx);
                        }
                    }
                }
            }));

            let (st_k, sc_k, rk_k, cb_k, step_v) = (
                store.clone(),
                scope.clone(),
                ratio_store_key(&self.key),
                self.on_change.clone(),
                self.step,
            );
            handle = handle.on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                let cur = self.value.unwrap_or_else(|| st_k.get::<f32>(&sc_k, &rk_k).unwrap_or(self.default_value));
                let next = match ev.key {
                    Key::Left | Key::Up => Some((cur - step_v).clamp(0.0, 1.0)),
                    Key::Right | Key::Down => Some((cur + step_v).clamp(0.0, 1.0)),
                    Key::Home => Some(0.0),
                    Key::End => Some(1.0),
                    _ => None,
                };
                let Some(val) = next else { return false };
                if !controlled {
                    st_k.set(&sc_k, &rk_k, val);
                }
                if let Some(f) = &cb_k {
                    f(sa, val, tx);
                }
                true
            }));
        }
        let handle = self.parts.apply_part(CompareSliderPart::Handle, handle, theme);
        let handle_layer = match self.orientation {
            CompareOrientation::Horizontal => rune::row()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .items_center()
                .child(el().grow(ratio).flex_basis(0.0).min_w(0.0).inert())
                .child(
                    el().w(0.0)
                        .h(36.0)
                        .frame_motion(Anim::INSTANT)
                        .child(handle.pin(Some(-18.0), Some(0.0), None, None)),
                )
                .child(el().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_w(0.0).inert()),
            CompareOrientation::Vertical => rune::col()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .items_center()
                .child(el().grow(ratio).flex_basis(0.0).min_h(0.0).inert())
                .child(
                    el().w(36.0)
                        .h(0.0)
                        .frame_motion(Anim::INSTANT)
                        .child(handle.pin(Some(0.0), Some(-18.0), None, None)),
                )
                .child(el().grow((1.0 - ratio).max(0.0)).flex_basis(0.0).min_h(0.0).inert()),
        };

        let mut root = el()
            .key(self.key.clone())
            .h(self.height)
            .radius(theme.border_radius_lg)
            .border(1.0, theme.color_border_secondary)
            .clip_rounded(theme.border_radius_lg)
            .child(target_pane)
            .child(source_pane)
            .child(divider_el)
            .child(handle_layer);

        root = if let Some(w) = self.width { root.w(w) } else { root.w_full() };

        if self.show_badges {
            let before_txt = self.before_label.unwrap_or_else(|| cl.before_label.clone());
            let after_txt = self.after_label.unwrap_or_else(|| cl.after_label.clone());
            let badge = |key_suffix: &str, label: String, pin: (Option<f32>, Option<f32>, Option<f32>, Option<f32>)| {
                el().key(format!("{}/{key_suffix}", self.key))
                    .pin(pin.0, pin.1, pin.2, pin.3)
                    .px(8.0)
                    .py(3.0)
                    .radius(theme.border_radius_sm)
                    .fill(Color::BLACK.alpha(0.58))
                    .inert()
                    .child(text(label).font(theme.font_sm()).color(Color::WHITE))
            };
            let b_before = self.parts.apply_part(
                CompareSliderPart::BeforeBadge,
                badge("before-badge", before_txt, (Some(10.0), Some(10.0), None, None)),
                theme,
            );
            let after_pin = match self.orientation {
                CompareOrientation::Horizontal => (None, Some(10.0), Some(10.0), None),
                CompareOrientation::Vertical => (Some(10.0), None, None, Some(10.0)),
            };
            let b_after = self.parts.apply_part(
                CompareSliderPart::AfterBadge,
                badge("after-badge", after_txt, after_pin),
                theme,
            );
            root = root.child(b_before).child(b_after);
        }

        let (st_l, sc_l, sk_l) = (store, scope, size_store_key(&self.key));
        root = root.on_layout_any(move |rect, tx| {
            let prev = st_l.get::<CompareSizeState>(&sc_l, &sk_l).unwrap_or_default();
            if rect[2].is_finite()
                && rect[3].is_finite()
                && rect[2] > 0.0
                && rect[3] > 0.0
                && (!prev.measured
                    || (prev.width - rect[2]).abs() > 0.5
                    || (prev.height - rect[3]).abs() > 0.5)
            {
                st_l.set(
                    &sc_l,
                    &sk_l,
                    CompareSizeState {
                        width: rect[2],
                        height: rect[3],
                        measured: true,
                    },
                );
            } else {
                tx.live_only();
            }
        });

        let root = self.parts.apply_part(CompareSliderPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}

fn clamp_ratio(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use rune::{Key, col, el, text};

    use antd_primitives::primitives::Slot;
    use antd_primitives::testing::RuneTestHarness;
    use antd_primitives::testing::drivers::key_center;
    use antd_tokens::locale::AntLocale;
    use antd_tokens::theme::ThemeConfig;
    use antd_tokens::types::hex;

    use super::{CompareOrientation, CompareSlider};

    #[test]
    fn compare_slider_drag_curtain_clip_zero_reflow_and_escape_rollback() {
        #[derive(Default)]
        struct State {
            ratios: Rc<RefCell<Vec<f32>>>,
        }
        let ratios = Rc::new(RefCell::new(Vec::new()));
        let mut h = RuneTestHarness::new(
            State {
                ratios: Rc::clone(&ratios),
            },
            |_, cx| {
                col().items_start().child(
                    CompareSlider::new(
                        "cmp",
                        Slot::render(|_| el().size(400.0, 200.0).fill(hex(0x1677FF)).child(text("Source"))),
                        Slot::render(|_| el().size(400.0, 200.0).fill(hex(0x52C41A)).child(text("Target"))),
                    )
                    .size(400.0, 200.0)
                    .default_value(0.5)
                    .on_change::<State>(|s, r, _| s.ratios.borrow_mut().push(r))
                    .build(cx),
                )
            },
            (500.0, 300.0),
        );
        h.pump_frames(2, 0.016);
        h.assert_no_duplicate_keys();

        let curtain_w0 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/curtain")).unwrap().rect[2];
        let inner_w0 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/source-inner")).unwrap().rect[2];
        assert!((curtain_w0 - 200.0).abs() < 1.0);
        assert!((inner_w0 - 400.0).abs() < 0.5);

        // Drag handle from 50% (+120px on 400px width -> 80%).
        h.drag_key("cmp/handle", (120.0, 0.0), 4);
        h.pump_frames(2, 0.016);
        let curtain_w1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/curtain")).unwrap().rect[2];
        let inner_w1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/source-inner")).unwrap().rect[2];
        assert!((curtain_w1 - 320.0).abs() < 2.0, "expected ~320px at 80%, got {curtain_w1}");
        assert!((inner_w1 - 400.0).abs() < 0.5, "source-inner must NEVER reflow during drag: {inner_w1}");
        h.assert_no_sticky_mouse_focus();

        // Drag again and cancel with Escape -> exact rollback to 80% (~320px), zero sticky focus.
        h.drag_and_cancel_with_escape("cmp/handle", (-160.0, 0.0), 4);
        let _ = h.pump_until_idle(0.016, 60);
        let curtain_w2 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/curtain")).unwrap().rect[2];
        assert!((curtain_w2 - 320.0).abs() < 2.0, "Escape must restore 80% (~320px), got {curtain_w2}");
        let curtain_r1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/curtain")).unwrap().rect;
        let divider_r1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/divider")).unwrap().rect;
        let handle_r1 = h.elements().into_iter().find(|e| e.key.as_deref() == Some("cmp/handle")).unwrap().rect;
        let curtain_edge = curtain_r1[0] + curtain_r1[2];
        let divider_cx = divider_r1[0] + divider_r1[2] * 0.5;
        let handle_cx = handle_r1[0] + handle_r1[2] * 0.5;
        assert!(
            (divider_cx - curtain_edge).abs() < 1.0 && (handle_cx - curtain_edge).abs() < 1.0,
            "curtain edge ({curtain_edge}), divider center ({divider_cx}), and handle center ({handle_cx}) must align 1:1"
        );

        assert!(!h.animating());
        assert!(h.next_wake().is_none());
    }

    #[test]
    fn compare_slider_vertical_keyboard_step_and_locale_badges() {
        let mut h = RuneTestHarness::with_config(
            (),
            |_, cx| {
                col().gap(12.0).child(
                    CompareSlider::new("vcmp", "Top", "Bottom")
                        .orientation(CompareOrientation::Vertical)
                        .size(300.0, 200.0)
                        .default_value(0.4)
                        .step(0.1)
                        .build(cx),
                )
            },
            (400.0, 320.0),
            ThemeConfig::default(),
            AntLocale::en_us(),
        );
        h.pump_frames(2, 0.016);

        let texts_en: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts_en.iter().any(|t| t == "Before"));
        assert!(texts_en.iter().any(|t| t == "After"));

        h.set_locale(AntLocale::zh_cn());
        h.pump_frames(2, 0.016);
        let texts_zh: Vec<String> = h.elements().into_iter().filter_map(|e| e.text).collect();
        assert!(texts_zh.iter().any(|t| t == "修改前"));
        assert!(texts_zh.iter().any(|t| t == "修改后"));

        let (hx, hy) = key_center(h.runtime(), "vcmp/handle");
        h.press_key(Key::Tab);
        h.step(0.016);
        h.press_key(Key::Down);
        h.pump_frames(2, 0.016);
        let curtain_h = h.elements().into_iter().find(|e| e.key.as_deref() == Some("vcmp/curtain")).unwrap().rect[3];
        assert!((curtain_h - 100.0).abs() < 1.5, "Down key step 0.4 -> 0.5 expected 100px, got {curtain_h} (center was {hx},{hy})");
        assert!(!h.animating());
    }
}
