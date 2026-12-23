//! Shared `WidgetStore` picker state, 4-variant focus/open trigger chrome, placement anchoring,
//! mask editing, and format resolution for `DatePicker`, `RangePicker`, and `TimePicker`.

use rune::{
    Align, Color, Cursor, El, Key, KeyEvent, KeyHandler, Live, Side, TextEdit, TextStyle, col, el,
};

use super::picker_date_mod::{
    CalendarDate, PickerPanelMode, PickerPopupStyles, PickerStyles, RangePart,
};
use crate::context::UiCtx;
use crate::data_entry::time_picker::TimeValue;
use crate::icons::AntIcon;
use crate::primitives::{
    FieldChrome, IconSource, POPUP_ARROW_ALONG_PT, POPUP_ARROW_OUT_EXT_PT, PopupDismiss,
    PopupFrame, PopupSurface,
};
use crate::store::WidgetStore;
use crate::theme::AntTheme;
use crate::types::{Placement, ValidateStatus, Variant};

#[derive(Clone, Debug, Default)]
pub(crate) struct DateUiState {
    pub(crate) open: bool,
    pub(crate) value: Option<Option<CalendarDate>>,
    pub(crate) time: Option<TimeValue>,
    pub(crate) values: Option<Vec<CalendarDate>>,
    pub(crate) pending: Option<CalendarDate>,
    pub(crate) pending_time: Option<TimeValue>,
    pub(crate) view_month: Option<CalendarDate>,
    pub(crate) panel_mode: Option<PickerPanelMode>,
    pub(crate) mask_edit: Option<TextEdit>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RangeUiState {
    pub(crate) open: bool,
    pub(crate) range: Option<(Option<CalendarDate>, Option<CalendarDate>)>,
    pub(crate) open_snapshot: Option<(Option<CalendarDate>, Option<CalendarDate>)>,
    pub(crate) open_time_snapshot: Option<(TimeValue, TimeValue)>,
    pub(crate) times: (Option<TimeValue>, Option<TimeValue>),
    pub(crate) view_month: Option<CalendarDate>,
    pub(crate) panel_mode: Option<PickerPanelMode>,
    pub(crate) active_part: RangePart,
    pub(crate) hover_date: Option<CalendarDate>,
    pub(crate) confirmed_start_in_session: bool,
    pub(crate) box_rect: Option<[f32; 4]>,
    pub(crate) popup_flipped_top: Option<bool>,
}

pub(crate) fn get_date_ui(cx: &UiCtx, key: &str) -> DateUiState {
    cx.store().get::<DateUiState>(cx.scope(), key).unwrap_or_default()
}

pub(crate) fn update_date_ui(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    f: impl FnOnce(&mut DateUiState),
) {
    store.update(scope, key, DateUiState::default, f);
}

pub(crate) fn get_range_ui(cx: &UiCtx, key: &str) -> RangeUiState {
    cx.store().get::<RangeUiState>(cx.scope(), key).unwrap_or_default()
}

pub(crate) fn get_range_ui_scoped(store: &WidgetStore, scope: &str, key: &str) -> RangeUiState {
    store.get::<RangeUiState>(scope, key).unwrap_or_default()
}

pub(crate) fn update_range_ui(
    store: &WidgetStore,
    scope: &str,
    key: &str,
    f: impl FnOnce(&mut RangeUiState),
) {
    store.update(scope, key, RangeUiState::default, f);
}

/// Applies exact Ant Design v6 4-variant trigger chrome plus semantic [`PickerStyles`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn style_picker_trigger_styled(
    cx: &UiCtx,
    trigger: El,
    variant: Variant,
    status: Option<ValidateStatus>,
    disabled: bool,
    open: bool,
    on_toggle: Option<rune::TxHandler>,
    styles: &PickerStyles,
) -> El {
    let key = trigger.key_ref().unwrap_or_default().to_owned();
    let mut fc = FieldChrome::new(key)
        .variant(variant)
        .status(status)
        .disabled(disabled)
        .focused(open && !disabled)
        .track_focus_within(false);
    if let Some(bg) = styles.root_bg {
        fc = fc.bg(bg);
    }
    if let Some(bw) = styles.root_border_width {
        fc = fc.border_width(bw);
    }
    if let Some(bc) = styles.root_border_color {
        fc = fc.border_color(bc).active_border_color(bc);
    }
    let mut trigger = fc.apply(trigger.focusable(!disabled).keyboard_focus_only(), cx);
    if disabled {
        trigger.disabled(true)
    } else {
        trigger = trigger.hover_group_pointer().cursor(Cursor::Pointer);
        if let Some(t) = on_toggle {
            trigger = trigger.on_press(t);
        }
        trigger
    }
}

/// Attaches keyboard open (`Enter`/`Down`/`Space`) and close (`Escape`) handlers to a picker trigger.
pub(crate) fn attach_picker_open_keys(
    mut trigger: El,
    is_open: bool,
    capture_return_and_space: bool,
    on_toggle: Option<rune::TxHandler>,
    on_close: Option<rune::TxHandler>,
) -> El {
    if capture_return_and_space {
        trigger = trigger.press_on_return();
    }
    trigger.on_key_handler(KeyHandler::from_erased(move |s, ev: &KeyEvent, tx| match &ev.key {
        Key::Down if !is_open => {
            if let Some(t) = &on_toggle {
                t.call(s, tx);
                true
            } else {
                false
            }
        }
        Key::Text(txt) if capture_return_and_space && !is_open && txt == " " => {
            if let Some(t) = &on_toggle {
                t.call(s, tx);
                true
            } else {
                false
            }
        }
        Key::Escape if is_open => {
            if let Some(c) = &on_close {
                c.call(s, tx);
                true
            } else {
                false
            }
        }
        _ => false,
    }))
}

/// Anchors and styles a picker popup via [`PopupFrame::apply`] with explicit `Placement`,
/// vertical `ant-slide-*` motion, and semantic [`PickerPopupStyles`].
pub(crate) fn finish_picker_popup_placed(
    cx: &UiCtx,
    mut popup: El,
    trigger_key: String,
    placement: Placement,
    on_close: Option<rune::TxHandler>,
    popup_styles: &PickerPopupStyles,
    enter_tween: Option<&rune::Tween<f32>>,
) -> El {
    let popup_key = popup.key_ref().unwrap_or_default().to_owned();
    let mut frame = PopupFrame::new(popup_key, trigger_key)
        .placement(placement)
        .gap(4.0)
        .swallow_press(true)
        .picker_slide_motion(enter_tween.cloned());
    if let Some(r) = popup_styles.container_radius {
        frame = frame.radius(r);
    }
    if let Some(bg) = popup_styles.container_bg {
        frame = frame.bg(bg);
    }
    if let Some(bc) = popup_styles.container_border_color {
        let bw = popup_styles.container_border_width.unwrap_or(1.0);
        frame = frame.border(bw, bc);
        popup = popup.border_layout();
    }
    if let Some(cl) = on_close {
        frame = frame.on_close(cl);
    }
    frame.apply(popup.instant_changes(), cx)
}

#[derive(Clone)]
struct RangePopupLive {
    arrow: Live<[f32; 4]>,
    card: Live<[f32; 4]>,
}

impl Default for RangePopupLive {
    fn default() -> Self {
        Self {
            arrow: Live::new([0.0; 4]),
            card: Live::new([0.0; 4]),
        }
    }
}

pub(crate) struct RangePopupShellCfg<'a> {
    pub(crate) key: &'a str,
    pub(crate) trigger_key: String,
    pub(crate) placement: Placement,
    pub(crate) flipped_top: Option<bool>,
    pub(crate) active_part: RangePart,
    pub(crate) half_w: f32,
    pub(crate) arrow_x: f32,
    pub(crate) popup_styles: &'a PickerPopupStyles,
    pub(crate) enter_tween: Option<&'a rune::Tween<f32>>,
    pub(crate) close_handler: rune::TxHandler,
}

/// Shared elevated arrow-surface popup shell for `RangePicker` and `TimeRangePicker`, including
/// live GPU arrow tracking, viewport flip detection, passive outside-press dismissal, and vertical
/// `ant-slide-*` motion.
pub(crate) fn push_range_picker_popup(
    cx: &UiCtx,
    cfg: RangePopupShellCfg<'_>,
    card_inner: El,
    map_card: impl FnOnce(El) -> El,
    get_box_rect: impl Fn() -> Option<[f32; 4]> + Clone + 'static,
    get_flipped_top: impl Fn() -> Option<bool> + 'static,
    set_flipped_top: impl Fn(bool) + 'static,
) {
    let theme = cx.theme();
    let store = cx.store();
    let scope = cx.scope();

    let radius = cfg
        .popup_styles
        .container_radius
        .unwrap_or(theme.border_radius_lg);
    let bg = cfg
        .popup_styles
        .container_bg
        .unwrap_or(theme.color_bg_elevated);
    let (side, align) = cfg.placement.to_side_align();
    let default_top = side == Side::Top;
    let is_top = cfg.flipped_top.unwrap_or(default_top);
    let eff_placement = if is_top == default_top {
        cfg.placement
    } else if is_top {
        match align {
            Align::End => Placement::TopRight,
            Align::Center => Placement::Top,
            Align::Start => Placement::TopLeft,
        }
    } else {
        match align {
            Align::End => Placement::BottomRight,
            Align::Center => Placement::Bottom,
            Align::Start => Placement::BottomLeft,
        }
    };

    let live_key = format!("{}::surf_live", cfg.key);
    let live = store
        .get::<RangePopupLive>(scope, &live_key)
        .unwrap_or_default();
    store.set(scope, &live_key, live.clone());

    let card_border = if let Some(bc) = cfg.popup_styles.container_border_color {
        let bw = cfg.popup_styles.container_border_width.unwrap_or(1.0);
        (bw > 0.0).then_some((bw, bc))
    } else if theme.dark {
        Some((1.0, theme.color_border_secondary))
    } else {
        None
    };
    let arrow_side = if is_top { Side::Top } else { Side::Bottom };
    let fallback_cx = (cfg.arrow_x - 7.0).max(5.0) + POPUP_ARROW_ALONG_PT * 0.5;
    let surface = PopupSurface::new(arrow_side, bg)
        .radius(radius)
        .border_opt(card_border)
        .shadow_alpha(if theme.dark { 0.34 } else { 0.14 })
        .live_arrow_rects(&live.arrow, &live.card, fallback_cx);

    let card = map_card(
        col()
            .key(format!("{}/card", cfg.key))
            .hit()
            .on_press(rune::TxHandler::any(|tx: &mut rune::Tx| tx.live_only()))
            .radius(radius)
            .drawn_rect_into(&live.card)
            .instant_changes()
            .child(surface.build_canvas().key(format!("{}/surface", cfg.key)))
            .child(card_inner),
    );

    let arrow_anim = crate::motion::range_bar_anim(theme);
    let arrow_raw = el()
        .key(format!("{}/range-arrow", cfg.key))
        .w(POPUP_ARROW_ALONG_PT)
        .h(POPUP_ARROW_OUT_EXT_PT)
        .fill(Color::TRANSPARENT)
        .drawn_rect_into(&live.arrow)
        .inert()
        .a11y_hidden();
    let mut arrow_strip = rune::row().h(POPUP_ARROW_OUT_EXT_PT).inert();
    let arrow = if align == Align::End {
        let right_inset = match cfg.active_part {
            RangePart::Start => (cfg.half_w + 32.0 + cfg.half_w).max(16.0),
            RangePart::End => cfg.half_w.max(16.0),
        };
        arrow_strip = arrow_strip.justify_end().pr(5.0);
        arrow_raw
            .offset(-right_inset, 0.0)
            .offset_motion(arrow_anim)
            .animated_changes()
    } else {
        arrow_raw
            .offset((cfg.arrow_x - 7.0).max(5.0), 0.0)
            .offset_motion(arrow_anim)
            .animated_changes()
    };
    let strip_pin = 6.0 - POPUP_ARROW_OUT_EXT_PT;
    let arrow_strip = if is_top {
        arrow_strip.pin(Some(0.0), None, Some(0.0), Some(strip_pin))
    } else {
        arrow_strip.pin(Some(0.0), Some(strip_pin), Some(0.0), None)
    }
    .child(arrow);

    let box_rect_flip = get_box_rect.clone();
    let cl_any = cfg.close_handler.clone();
    let mut outer = col().key(format!("{}/popup", cfg.key)).child(card);
    outer = if is_top { outer.pb(6.0) } else { outer.pt(6.0) };
    outer = outer
        .child(arrow_strip)
        .instant_changes()
        .anchored_fit(cfg.trigger_key.clone(), side, align, 4.0)
        .focus_return(cfg.trigger_key)
        .on_escape_handler(cfg.close_handler)
        .on_layout_any(move |pop_rect, tx| {
            if let Some(tr_rect) = box_rect_flip() {
                let actually_above = pop_rect[1] + pop_rect[3] <= tr_rect[1] + 2.0;
                let cur_top = get_flipped_top().unwrap_or(default_top);
                if cur_top != actually_above {
                    set_flipped_top(actually_above);
                    return;
                }
            }
            tx.live_only();
        });
    outer = PopupDismiss::attach_outside_press(outer, get_box_rect, cl_any);
    outer = crate::motion::apply_picker_slide_transition(
        outer,
        eff_placement,
        theme,
        cfg.enter_tween,
    );
    cx.push_popup(outer);
}

/// Prefix/suffix input representation preserving theme token inheritance for icons and text.
pub(crate) enum PickerAffix {
    Custom(El),
    Text(String),
    Icon(IconSource),
}

pub(crate) fn picker_prefix_color(
    theme: &AntTheme,
    status: Option<ValidateStatus>,
    disabled: bool,
) -> Color {
    if disabled {
        theme.color_text_disabled
    } else {
        match status {
            Some(ValidateStatus::Error) => theme.error.base,
            Some(ValidateStatus::Warning) => theme.warning.base,
            _ => theme.color_text,
        }
    }
}

pub(crate) fn picker_suffix_color(
    theme: &AntTheme,
    status: Option<ValidateStatus>,
    disabled: bool,
) -> Color {
    if disabled {
        theme.color_text_disabled
    } else {
        match status {
            Some(ValidateStatus::Error) => theme.error.base,
            Some(ValidateStatus::Warning) => theme.warning.base,
            _ => theme.color_text_quaternary,
        }
    }
}

/// Wraps prefix or suffix content in an inheriting color container matching Ant Design token behavior.
pub(crate) fn wrap_picker_affix(content: El, color: Color, opacity: Option<f32>) -> El {
    let mut c = rune::row().center_y().color(color).child(content);
    if let Some(op) = opacity {
        c = c.opacity(op.clamp(0.0, 1.0));
    }
    c
}

/// Builds a picker prefix or suffix node with explicit icon/text color cascade and optional opacity.
pub(crate) fn build_picker_affix(
    cx: &UiCtx,
    affix: PickerAffix,
    font: TextStyle,
    color: Color,
    opacity: Option<f32>,
) -> El {
    let mut node = match affix {
        PickerAffix::Icon(g) => AntIcon::new(g).size(14.0).color(color).build(cx),
        PickerAffix::Text(s) => rune::text(s).font(font).color(color),
        PickerAffix::Custom(el) => wrap_picker_affix(el, color, None),
    };
    if let Some(op) = opacity {
        node = node.opacity(op.clamp(0.0, 1.0));
    }
    node
}

/// Renders suffix with optional hover/open-overlaid clear button (`ant-picker-clear` over `ant-picker-suffix`).
pub(crate) fn build_suffix_with_clear(suf_el: El, clear_btn: Option<El>, is_open: bool) -> El {
    let Some(btn) = clear_btn else {
        return suf_el;
    };
    rune::row()
        .shrink()
        .min_w(14.0)
        .min_h(14.0)
        .center_y()
        .child(suf_el.group_opacity(if is_open { 0.0 } else { 1.0 }, 0.0))
        .child(
            el().pin(None, Some(0.0), Some(0.0), Some(0.0))
                .w(14.0)
                .h_full()
                .center()
                .group_opacity(if is_open { 1.0 } else { 0.0 }, 1.0)
                .child(btn),
        )
}

/// Formats typed digits into an Ant Design mask template (`YYYY-MM-DD`, `YYYY-MM-DD HH:mm:ss`, etc.).
pub(crate) fn apply_mask_edit(prev: &str, next_raw: &str, pattern: &str) -> String {
    if next_raw.is_empty() {
        return String::new();
    }
    let seps: Vec<(usize, char)> = mask_separators(pattern);
    let max_digits = pattern_digit_count(pattern);
    let mut digits: String = next_raw.chars().filter(|c| c.is_ascii_digit()).take(max_digits).collect();
    let prev_digits: String = prev.chars().filter(|c| c.is_ascii_digit()).collect();
    if next_raw.len() < prev.len() && digits.len() == prev_digits.len() && !digits.is_empty() {
        digits.pop();
    }
    if digits.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(pattern.len());
    let dchars: Vec<char> = digits.chars().collect();
    let mut sep_idx = 0usize;
    for (idx, ch) in dchars.iter().enumerate() {
        out.push(*ch);
        let di = idx + 1;
        if let Some(&(pos, sep)) = seps.get(sep_idx)
            && di == pos
            && di < max_digits
        {
            out.push(sep);
            sep_idx += 1;
        }
    }
    out
}

fn pattern_digit_count(pattern: &str) -> usize {
    let mut count = 0usize;
    let mut i = 0usize;
    let b = pattern.as_bytes();
    while i < b.len() {
        if pattern[i..].starts_with("BBBB") || pattern[i..].starts_with("YYYY") {
            count += 4;
            i += 4;
        } else if ["YY", "MM", "DD", "HH", "mm", "ss"].iter().any(|t| pattern[i..].starts_with(t)) {
            count += 2;
            i += 2;
        } else {
            i += 1;
        }
    }
    count.max(8)
}

fn mask_separators(pattern: &str) -> Vec<(usize, char)> {
    let mut seps = Vec::new();
    let mut digits_so_far = 0usize;
    let mut i = 0usize;
    while i < pattern.len() {
        let rest = &pattern[i..];
        if rest.starts_with("BBBB") || rest.starts_with("YYYY") {
            digits_so_far += 4;
            i += 4;
        } else if ["YY", "MM", "DD", "HH", "mm", "ss"].iter().any(|t| rest.starts_with(t)) {
            digits_so_far += 2;
            i += 2;
        } else if let Some(ch) = rest.chars().next() {
            if digits_so_far > 0 {
                seps.push((digits_so_far, ch));
            }
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    seps
}
