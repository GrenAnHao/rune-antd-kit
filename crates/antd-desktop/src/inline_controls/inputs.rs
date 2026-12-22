use rune::{
    Align, Color, Cursor, El, InputPressHandler, KeyHandler, TextEdit, TextStyle, TxHandler, el,
    row, text, text_input,
};

use antd_primitives::context::UiCtx;
use antd_primitives::icons::{AntIcon, CARET_DOWN, CARET_UP, CHECK, CLOSE_CIRCLE_FILLED, SEARCH};
use antd_primitives::primitives::{FieldChrome, PopupFrame, PopupWidthMode};
use antd_tokens::types::{ComponentSize, Placement, ValidateStatus, Variant};

pub(crate) struct InlineChromeSpec {
    pub key: String,
    pub height: f32,
    pub disabled: bool,
    pub read_only: bool,
    pub status: Option<ValidateStatus>,
    pub focused: Option<bool>,
}

/// Wraps an inline input subtree in consistent Ant Design `FieldChrome` supporting `disabled`,
/// `read_only`, and validation `status` (e.g., error red outline during inline cell validation).
pub(crate) fn build_inline_chrome(cx: &UiCtx, spec: InlineChromeSpec, inner: El) -> El {
    let theme = cx.theme();
    let mut builder = FieldChrome::new(spec.key)
        .variant(Variant::Outlined)
        .size(ComponentSize::Small)
        .status(spec.status)
        .disabled(spec.disabled);
    if let Some(foc) = spec.focused {
        builder = builder.track_focus_within(false).focused(foc);
    }
    if spec.read_only && !spec.disabled {
        builder = builder
            .track_focus_within(false)
            .focused(false)
            .bg(theme.color_fill_quaternary)
            .border_color(theme.color_border_secondary);
    }
    builder.shell(inner, cx).h(spec.height)
}

/// Builds a single-line styled `text_input` ready to embed inside [`build_inline_chrome`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_inline_text_input(
    cx: &UiCtx,
    key: String,
    label: String,
    draft: &TextEdit,
    font: TextStyle,
    placeholder: Option<&str>,
    disabled: bool,
    read_only: bool,
) -> El {
    let theme = cx.theme();
    let locked = disabled || read_only;
    let fg = if disabled {
        theme.color_text_disabled
    } else if read_only {
        theme.color_text_secondary
    } else {
        theme.color_text
    };
    let mut field = text_input(draft, font)
        .key(key)
        .label(label)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .align_y(Align::Center)
        .color(fg)
        .caret(theme.color_text, theme.primary.base.alpha(0.22))
        .read_only(locked);
    if let Some(ph) = placeholder {
        field = field.placeholder(ph.to_owned(), theme.color_text_placeholder);
    }
    if locked {
        field = field.focusable(false).inert();
    } else {
        field = field.focusable(true);
    }
    field
}

pub(crate) struct InlineSearchSpec<'a> {
    pub chrome_key: String,
    pub input_key: String,
    pub clear_key: String,
    pub draft: &'a TextEdit,
    pub placeholder: String,
    pub clear_label: String,
    pub height: f32,
    pub show_icon: bool,
    pub on_key: KeyHandler,
    pub on_clear: TxHandler,
}

/// Compact outlined search / floating-filter input box with optional leading search icon and
/// focus-preserving clear button.
pub(crate) fn build_inline_search_box(cx: &UiCtx, spec: InlineSearchSpec<'_>) -> El {
    let theme = cx.theme();
    let fkey = spec.input_key.clone();
    let field = build_inline_text_input(
        cx,
        spec.input_key,
        spec.placeholder.clone(),
        spec.draft,
        theme.font_sm(),
        Some(spec.placeholder.as_str()),
        false,
        false,
    )
    .on_input_press_handler(InputPressHandler::any(move |_, tx| {
        tx.focus(&fkey, false);
        true
    }))
    .on_input_key_handler(spec.on_key);

    let mut inner = row().w_full().h_full().center_y().gap(5.0);
    if spec.show_icon {
        inner = inner.child(
            AntIcon::new(&SEARCH)
                .size(13.0)
                .color(theme.color_text_tertiary)
                .build(cx),
        );
    }
    inner = inner.child(field);

    if !spec.draft.text.is_empty() {
        inner = inner.child(
            el().key(spec.clear_key)
                .role("button")
                .label(spec.clear_label.clone())
                .help(spec.clear_label)
                .padding(2.0)
                .radius(theme.border_radius_xs)
                .hover_fill(theme.color_bg_text_hover)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .preserve_focus_on_press(true)
                .press_on_return()
                .on_press(spec.on_clear)
                .child(
                    AntIcon::new(&CLOSE_CIRCLE_FILLED)
                        .size(12.5)
                        .color(theme.color_text_tertiary)
                        .build(cx),
                ),
        );
    }

    build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: spec.chrome_key,
            height: spec.height,
            disabled: false,
            read_only: false,
            status: None,
            focused: None,
        },
        inner,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InlineSelectItem {
    pub value: String,
    pub label: String,
}

pub(crate) struct InlineSelectTriggerSpec {
    pub key: String,
    pub aria_label: String,
    pub display: String,
    pub height: f32,
    pub is_open: bool,
    pub locked: bool,
    pub dense: bool,
    pub on_press: Option<TxHandler>,
}

/// Renders a compact combobox trigger styled for `PropertyGrid` and `VirtualDataGrid` inline selects.
pub(crate) fn build_inline_select_trigger(cx: &UiCtx, spec: InlineSelectTriggerSpec) -> El {
    let theme = cx.theme();
    let trig_key = spec.key;
    let mut trig = row()
        .key(trig_key.clone())
        .role("combobox")
        .label(spec.aria_label)
        .w_full()
        .h(spec.height)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .justify_between()
        .radius(theme.border_radius_sm)
        .fill(if spec.locked {
            theme.color_bg_container_disabled
        } else {
            theme.color_bg_container
        })
        .border(
            1.0,
            if spec.is_open {
                theme.primary.base
            } else {
                theme.color_border
            },
        )
        .child(
            text(spec.display)
                .font(if spec.dense {
                    theme.font_sm()
                } else {
                    theme.font_base()
                })
                .color(if spec.locked {
                    theme.color_text_disabled
                } else {
                    theme.color_text
                })
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            AntIcon::new(if spec.is_open { &CARET_UP } else { &CARET_DOWN })
                .size(10.0)
                .color(theme.color_text_tertiary)
                .build(cx),
        );

    if !spec.locked {
        trig = trig
            .cursor(Cursor::Pointer)
            .hover_border(theme.primary.hover)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return();
        if let Some(h) = spec.on_press {
            trig = trig.on_press(h);
        }
    } else {
        trig = trig.cursor(Cursor::NotAllowed);
    }

    PopupFrame::attach_trigger_width_observer(trig, cx, trig_key, spec.is_open)
}

pub(crate) struct InlineSelectPopupSpec {
    pub scrim_key: String,
    pub popup_key: String,
    pub trigger_key: String,
    pub opt_key_prefix: String,
    pub selected_value: String,
    pub min_width: f32,
    pub on_close: TxHandler,
}

/// Pushes an anchored `PopupFrame` listbox + outside-click scrim for an inline select dropdown.
pub(crate) fn push_inline_select_popup(
    cx: &UiCtx,
    spec: InlineSelectPopupSpec,
    options: &[InlineSelectItem],
    mut make_on_pick: impl FnMut(&InlineSelectItem) -> TxHandler,
) {
    let theme = cx.theme();
    antd_primitives::primitives::PopupDismiss::new(spec.scrim_key, spec.on_close.clone())
        .protect_popup(spec.popup_key.clone())
        .protect_trigger(spec.trigger_key.clone())
        .push(cx);

    let mut frame = PopupFrame::new(spec.popup_key, spec.trigger_key.clone())
        .placement(Placement::BottomLeft)
        .width_mode(PopupWidthMode::MatchTrigger)
        .min_width(spec.min_width)
        .role("listbox")
        .focus_return(spec.trigger_key)
        .on_close(spec.on_close);

    for opt in options {
        let selected = opt.value == spec.selected_value;
        let mut opt_row = row()
            .key(format!("{}{}", spec.opt_key_prefix, opt.value))
            .role("option")
            .label(opt.label.clone())
            .w_full()
            .h(26.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .justify_between()
            .radius(theme.border_radius_xs)
            .fill(if selected {
                theme.primary.bg
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if selected {
                theme.primary.bg_hover
            } else {
                theme.color_bg_text_hover
            })
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .preserve_focus_on_press(true)
            .press_on_return()
            .on_press(make_on_pick(opt))
            .child(
                text(opt.label.clone())
                    .font(theme.font_sm())
                    .color(if selected {
                        theme.primary.base
                    } else {
                        theme.color_text
                    })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );
        if selected {
            opt_row = opt_row.child(
                AntIcon::new(&CHECK)
                    .size(11.0)
                    .color(theme.primary.base)
                    .build(cx),
            );
        }
        frame = frame.child(opt_row);
    }
    frame.push(cx);
}
