//! Shared high-density desktop inline form controls built strictly on `antd-tokens` and
//! `antd-primitives` (`FieldChrome`, `PopupFrame`, `AntIcon`), reused across `PropertyGrid`
//! and `VirtualDataGrid` (inline cell editors, floating filters, checkbox columns, and column
//! tool panels) with zero dependency on `antd-widgets`.

mod checkbox_switch;
mod inputs;

#[allow(unused_imports)]
pub(crate) use checkbox_switch::{
    InlineCheckState, InlineCheckboxSpec, InlineSwitchSpec, build_inline_checkbox,
    build_inline_switch, clamp_number, format_number_value,
};
pub(crate) use inputs::{
    InlineChromeSpec, InlineSearchSpec, InlineSelectItem, InlineSelectPopupSpec,
    InlineSelectTriggerSpec, build_inline_chrome, build_inline_search_box,
    build_inline_select_trigger, build_inline_text_input, push_inline_select_popup,
};
