use rune::{Color, Cursor, El, TxHandler, el, row, text};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CHECK};

/// Tri-state visual state for [`build_inline_checkbox`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InlineCheckState {
    Unchecked,
    Checked,
    Indeterminate,
}

pub(crate) struct InlineCheckboxSpec {
    pub key: String,
    pub label: String,
    pub state: InlineCheckState,
    pub disabled: bool,
    pub dense: bool,
    pub on_press: Option<TxHandler>,
}

/// Renders a high-density Ant Design checkbox supporting `Unchecked`, `Checked`, and
/// `Indeterminate` (mixed) states with zero sticky mouse focus.
pub(crate) fn build_inline_checkbox(cx: &UiCtx, spec: InlineCheckboxSpec) -> El {
    let theme = cx.theme();
    let sz = if spec.dense { 14.0 } else { 16.0 };
    let active = spec.state != InlineCheckState::Unchecked;
    let (bg, border_c) = if spec.disabled {
        (theme.color_bg_container_disabled, theme.color_border)
    } else if active {
        (theme.primary.base, theme.primary.base)
    } else {
        (theme.color_bg_container, theme.color_border)
    };
    let mark_color = if spec.disabled {
        theme.color_text_disabled
    } else {
        Color::WHITE
    };

    let key_base = spec.key.clone();
    let mut box_el = el()
        .key(spec.key)
        .role("checkbox")
        .label(spec.label)
        .checked(spec.state == InlineCheckState::Checked)
        .size(sz, sz)
        .shrink_by(0.0)
        .center()
        .radius(theme.border_radius_xs)
        .fill(bg)
        .border(1.0, border_c)
        .border_layout();

    match spec.state {
        InlineCheckState::Checked => {
            box_el = box_el.child(
                AntIcon::new(&CHECK)
                    .size(if spec.dense { 9.0 } else { 10.5 })
                    .color(mark_color)
                    .build(cx)
                    .key(format!("{key_base}-check")),
            );
        }
        InlineCheckState::Indeterminate => {
            box_el = box_el.child(
                el().key(format!("{key_base}-mixed"))
                    .w(if spec.dense { 7.0 } else { 8.0 })
                    .h(2.0)
                    .radius(1.0)
                    .fill(mark_color),
            );
        }
        InlineCheckState::Unchecked => {}
    }

    if spec.disabled {
        box_el.disabled(true).cursor(Cursor::NotAllowed)
    } else {
        box_el = box_el
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return();
        if active {
            box_el = box_el
                .hover_fill(theme.primary.hover)
                .hover_border(theme.primary.hover);
        } else {
            box_el = box_el.hover_border(theme.primary.hover);
        }
        if let Some(h) = spec.on_press {
            box_el = box_el.on_press(h);
        }
        box_el
    }
}

pub(crate) struct InlineSwitchSpec {
    pub key: String,
    pub aria_label: String,
    pub text_label: Option<String>,
    pub checked: bool,
    pub disabled: bool,
    pub read_only: bool,
    pub dense: bool,
    pub on_press: Option<TxHandler>,
}

/// Renders a compact desktop toggle switch shared by `PropertyGrid` and `VirtualDataGrid`.
pub(crate) fn build_inline_switch(cx: &UiCtx, spec: InlineSwitchSpec) -> El {
    let theme = cx.theme();
    let locked = spec.disabled || spec.read_only;
    let (track_w, track_h) = if spec.dense { (26.0, 14.0) } else { (32.0, 18.0) };
    let thumb_sz = track_h - 4.0;
    let track_bg = if locked {
        theme.color_bg_container_disabled
    } else if spec.checked {
        theme.primary.base
    } else {
        theme.color_text_quaternary
    };
    let thumb_bg = if locked {
        theme.color_text_disabled
    } else {
        Color::WHITE
    };

    let track = row()
        .w(track_w)
        .h(track_h)
        .px(2.0)
        .radius(track_h * 0.5)
        .fill(track_bg)
        .center_y();
    let track = if spec.checked {
        track.justify_end()
    } else {
        track.justify_start()
    }
    .child(
        el().w(thumb_sz)
            .h(thumb_sz)
            .radius(thumb_sz * 0.5)
            .fill(thumb_bg),
    );

    let mut btn = row()
        .key(spec.key)
        .role("switch")
        .label(spec.aria_label)
        .checked(spec.checked)
        .gap(8.0)
        .center_y()
        .child(track);

    if let Some(lbl) = spec.text_label {
        btn = btn.child(
            text(lbl).font(theme.font_sm()).color(if locked {
                theme.color_text_disabled
            } else {
                theme.color_text_secondary
            }),
        );
    }

    if spec.disabled {
        return btn.disabled(true).cursor(Cursor::NotAllowed);
    }
    if spec.read_only {
        btn = btn.cursor(Cursor::Default);
        if let Some(h) = spec.on_press {
            btn = btn.on_press(h);
        }
        return btn;
    }

    btn = btn
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return();
    if let Some(h) = spec.on_press {
        btn = btn.on_press(h);
    }
    btn
}

/// Formats a floating-point number with optional fixed precision, trimming trailing zeros cleanly.
pub(crate) fn format_number_value(v: f64, precision: Option<usize>) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    if let Some(p) = precision {
        return format!("{v:.p$}");
    }
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.4}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

/// Clamps `v` into optional `[min, max]` bounds, guarding non-finite values.
pub(crate) fn clamp_number(v: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let mut out = if v.is_finite() { v } else { 0.0 };
    if let Some(lo) = min {
        out = out.max(lo);
    }
    if let Some(hi) = max {
        out = out.min(hi);
    }
    out
}

#[cfg(test)]
mod tests {
    use antd_primitives::testing::RuneTestHarness;
    use rune::{TxHandler, row};

    use super::{
        InlineCheckState, InlineCheckboxSpec, build_inline_checkbox, clamp_number,
        format_number_value,
    };

    #[test]
    fn inline_checkbox_cycles_indeterminate_checked_and_unchecked() {
        let mut h = RuneTestHarness::new(
            InlineCheckState::Indeterminate,
            |&st, cx| {
                row().child(build_inline_checkbox(
                    cx,
                    InlineCheckboxSpec {
                        key: "icb".into(),
                        label: "Select all".into(),
                        state: st,
                        disabled: false,
                        dense: false,
                        on_press: Some(TxHandler::new(|s: &mut InlineCheckState, _| {
                            *s = match *s {
                                InlineCheckState::Unchecked | InlineCheckState::Indeterminate => {
                                    InlineCheckState::Checked
                                }
                                InlineCheckState::Checked => InlineCheckState::Unchecked,
                            };
                        })),
                    },
                ))
            },
            (120.0, 48.0),
        );
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*h.state(), InlineCheckState::Indeterminate);
        h.click_key("icb");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*h.state(), InlineCheckState::Checked);
        h.click_key("icb");
        h.pump_frames(2, 1.0 / 60.0);
        assert_eq!(*h.state(), InlineCheckState::Unchecked);
        assert_eq!(format_number_value(clamp_number(120.0, Some(0.0), Some(100.0)), None), "100");
    }
}
