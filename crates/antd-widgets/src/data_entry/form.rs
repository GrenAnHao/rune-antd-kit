//! Ant Design `Form` and `FormItem` layout, `FieldScope` status/disabled/size cascade,
//! animated alert disclosure (`animated_disclosure_box`), `RequiredMark`, `hasFeedback`,
//! `tooltip`, `scrollToFirstError` viewport tracking, and `PartModifiers` (`Data Entry`).

use rune::{Anim, Curve, El, GridTrack, LiveRegion, Transition, col, el, row, text};

use crate::context::{FieldScope, UiCtx};
use crate::data_entry::form_validation::{FormModel, register_form_item_target};
use crate::icons::AntIcon;
use crate::locale::is_zh_cn_tag;
use crate::primitives::motion::{DISCLOSURE_DURATION, SLIDE_EASING};
use crate::primitives::{MotionPrimitives, PartModifiers, Slot};
use crate::theme::AntTheme;
use crate::types::{ComponentSize, ValidateStatus, Variant};

pub use super::form_container::{Form, FormPart};

pub(crate) const FORM_INHERITED_CTX_KEY: &str = "__antd_active_form_cfg";

/// Semantic sub-parts of [`FormItem`] customizable via [`PartModifiers<FormItemPart>`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormItemPart {
    Root,
    Label,
    Control,
    Feedback,
    Help,
    Extra,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormLayout {
    #[default]
    Horizontal,
    Vertical,
    Inline,
}

/// Official Ant Design `Form.requiredMark` presentation modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RequiredMark {
    /// Classic red `*` prefix before required labels.
    #[default]
    Default,
    /// Displays muted `(optional)` suffix on non-required fields instead of red `*`.
    Optional,
    /// Hides all required and optional indicators.
    Hidden,
    /// Displays Ant Design `Required` / `optional` semantic badge tags before labels.
    Customize,
}

/// Official Ant Design 6.7.0 `labelAlign` (`start` | `end`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormLabelAlign {
    Start,
    #[default]
    End,
}

#[derive(Clone, Debug)]
pub(crate) struct FormInheritedCfg {
    pub(crate) form_key: Option<String>,
    pub(crate) layout: FormLayout,
    pub(crate) required_mark: RequiredMark,
    pub(crate) colon: bool,
    pub(crate) label_align: FormLabelAlign,
    pub(crate) label_wrap: bool,
    pub(crate) label_width: Option<f32>,
    pub(crate) label_col: Option<u8>,
    pub(crate) wrapper_col: Option<u8>,
    pub(crate) variant: Option<Variant>,
    pub(crate) inline_item: bool,
    pub(crate) disabled: bool,
    pub(crate) size: Option<ComponentSize>,
}

/// Returns `true` when the currently rendering [`FormItem`] uses [`FormLayout::Inline`].
pub(crate) fn active_form_inline(cx: &UiCtx) -> bool {
    cx.store()
        .get::<FormInheritedCfg>(cx.scope(), FORM_INHERITED_CTX_KEY)
        .is_some_and(|c| c.inline_item)
}

/// Returns the cascaded [`Variant`] from the enclosing [`Form`], if configured.
pub(crate) fn active_form_variant(cx: &UiCtx) -> Option<Variant> {
    cx.store()
        .get::<FormInheritedCfg>(cx.scope(), FORM_INHERITED_CTX_KEY)
        .and_then(|c| c.variant)
}

/// Grid layout mode passed by [`Form::build`] to [`FormItem::build_grid_row`].
#[derive(Clone, Copy)]
pub(super) enum FormGridMode {
    TwoCol { grid_row: usize, has_fixed_col0: bool },
    Col24 { grid_row: usize },
}

/// Output of building a [`FormItem`] inside [`Form`]'s shared horizontal CSS Grid.
pub(super) enum FormGridRow {
    Pair { label: Option<El>, control: El },
    FullSpan(El),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FormHelpCache {
    text: String,
    status: Option<ValidateStatus>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FormSpacerState {
    is_inline: bool,
    has_help: bool,
}

enum FormItemControl {
    Static(El),
    Render(Box<dyn FnOnce(&UiCtx) -> El>),
    Slot(Slot),
}

/// One labeled field row (`Form.Item`) with `FieldScope` cascade (`status`, `disabled`, `size`),
/// animated alert disclosure, `RequiredMark`, `tooltip`, `hasFeedback`, `FormModel` binding,
/// scroll-to-field registration, and [`PartModifiers<FormItemPart>`].
pub struct FormItem {
    key: String,
    name: Option<String>,
    control_key: Option<String>,
    form_key: Option<String>,
    label: Option<String>,
    label_null: bool,
    required: Option<bool>,
    required_mark: Option<RequiredMark>,
    optional_text: Option<String>,
    colon: Option<bool>,
    layout: Option<FormLayout>,
    label_align: Option<FormLabelAlign>,
    label_wrap: Option<bool>,
    size: Option<ComponentSize>,
    label_width: Option<f32>,
    label_col: Option<u8>,
    wrapper_col: Option<u8>,
    wrapper_offset: Option<u8>,
    tooltip: Option<String>,
    has_feedback: bool,
    disabled: bool,
    no_style: bool,
    margin_bottom: Option<f32>,
    status: Option<ValidateStatus>,
    help: Option<String>,
    extra: Option<String>,
    control: FormItemControl,
    parts: PartModifiers<FormItemPart>,
}

impl FormItem {
    /// Creates a `FormItem` wrapping a pre-built control `El`.
    pub fn new(key: impl Into<String>, control: El) -> Self {
        Self::with_control(key, FormItemControl::Static(control))
    }

    /// Creates a `FormItem` whose control is built lazily with the derived child `&UiCtx`
    /// (receiving cascaded `FieldScope` `status`, `disabled`, and `size` automatically).
    pub fn render(
        key: impl Into<String>,
        render_control: impl FnOnce(&UiCtx) -> El + 'static,
    ) -> Self {
        Self::with_control(key, FormItemControl::Render(Box::new(render_control)))
    }

    /// Creates a `FormItem` whose control is rendered from a [`Slot`] under the derived child `&UiCtx`.
    pub fn slot(key: impl Into<String>, slot: impl Into<Slot>) -> Self {
        Self::with_control(key, FormItemControl::Slot(slot.into()))
    }

    fn with_control(key: impl Into<String>, control: FormItemControl) -> Self {
        Self {
            key: key.into(),
            name: None,
            control_key: None,
            form_key: None,
            label: None,
            label_null: false,
            required: None,
            required_mark: None,
            optional_text: None,
            colon: None,
            layout: None,
            label_align: None,
            label_wrap: None,
            size: None,
            label_width: None,
            label_col: None,
            wrapper_col: None,
            wrapper_offset: None,
            tooltip: None,
            has_feedback: false,
            disabled: false,
            no_style: false,
            margin_bottom: None,
            status: None,
            help: None,
            extra: None,
            control,
            parts: PartModifiers::new(),
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self { self.name = Some(name.into()); self }
    pub fn control_key(mut self, key: impl Into<String>) -> Self { self.control_key = Some(key.into()); self }
    pub fn form_key(mut self, key: impl Into<String>) -> Self { self.form_key = Some(key.into()); self }
    pub fn label(mut self, label: impl Into<String>) -> Self { self.label = Some(label.into()); self }
    pub fn required(mut self, required: bool) -> Self { self.required = Some(required); self }
    pub fn required_mark(mut self, mark: RequiredMark) -> Self { self.required_mark = Some(mark); self }
    pub fn optional_label(mut self, label: impl Into<String>) -> Self { self.optional_text = Some(label.into()); self }
    pub fn colon(mut self, colon: bool) -> Self { self.colon = Some(colon); self }
    pub fn layout(mut self, layout: FormLayout) -> Self { self.layout = Some(layout); self }
    pub fn label_align(mut self, align: FormLabelAlign) -> Self { self.label_align = Some(align); self }
    pub fn label_wrap(mut self, wrap: bool) -> Self { self.label_wrap = Some(wrap); self }
    pub fn size(mut self, size: ComponentSize) -> Self { self.size = Some(size); self }
    pub fn label_width(mut self, w: f32) -> Self { self.label_width = Some(w); self }
    pub fn label_col(mut self, span: u8) -> Self { self.label_col = Some(span); self }
    pub fn wrapper_col(mut self, span: u8) -> Self { self.wrapper_col = Some(span); self }
    pub fn wrapper_offset(mut self, offset: u8) -> Self { self.wrapper_offset = Some(offset); self }
    /// Marks this item as `<Form.Item label={null}>` so it aligns with the control column inside
    /// a horizontal `Form` (inheriting `label_col` as its offset when `wrapper_offset` is unset).
    pub fn label_null(mut self) -> Self {
        self.label = None;
        self.label_null = true;
        self
    }
    pub fn tooltip(mut self, tip: impl Into<String>) -> Self { self.tooltip = Some(tip.into()); self }
    pub fn has_feedback(mut self, show: bool) -> Self { self.has_feedback = show; self }
    pub fn disabled(mut self, disabled: bool) -> Self { self.disabled = disabled; self }
    pub fn no_style(mut self, no_style: bool) -> Self { self.no_style = no_style; self }
    pub fn margin_bottom(mut self, mb: f32) -> Self { self.margin_bottom = Some(mb); self }
    pub fn status(mut self, status: ValidateStatus) -> Self { self.status = Some(status); self }
    pub fn status_opt(mut self, status: Option<ValidateStatus>) -> Self { self.status = status; self }
    pub fn help(mut self, help: impl Into<String>) -> Self { self.help = Some(help.into()); self }

    pub fn error(mut self, err: Option<&str>) -> Self {
        if let Some(msg) = err {
            self.status = Some(ValidateStatus::Error);
            self.help = Some(msg.to_owned());
        }
        self
    }

    /// Flags `Error` with `cx.locale().form.format_required(...)` when `missing` is true
    /// and no explicit error message was supplied.
    pub fn required_error(mut self, missing: bool) -> Self {
        if missing && self.status.is_none() {
            self.status = Some(ValidateStatus::Error);
        }
        self
    }

    pub fn warning(mut self, warn: Option<&str>) -> Self {
        if let Some(msg) = warn {
            self.status = Some(ValidateStatus::Warning);
            self.help = Some(msg.to_owned());
        }
        self
    }

    pub fn success(mut self, msg: Option<&str>) -> Self {
        self.status = Some(ValidateStatus::Success);
        if let Some(m) = msg {
            self.help = Some(m.to_owned());
        }
        self
    }

    pub fn validating(mut self, msg: Option<&str>) -> Self {
        self.status = Some(ValidateStatus::Validating);
        if let Some(m) = msg {
            self.help = Some(m.to_owned());
        }
        self
    }

    pub fn extra(mut self, extra: impl Into<String>) -> Self { self.extra = Some(extra.into()); self }

    /// Binds validation status & error/warning help text from `model` for `self.name` (or `self.key`).
    pub fn bind_model(mut self, model: &FormModel) -> Self {
        let field_name = self.name.as_deref().unwrap_or(&self.key);
        if self.status.is_none() {
            self.status = model.status_for(field_name);
        }
        if self.help.is_none()
            && let Some((st, msg)) = model.help_for(field_name)
        {
            if self.status.is_none() {
                self.status = Some(st);
            }
            self.help = Some(msg);
        }
        self
    }

    pub fn parts(mut self, parts: PartModifiers<FormItemPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }
    pub fn map_part(
        mut self,
        part: FormItemPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }
    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        match self.build_inner(cx, None) {
            FormGridRow::FullSpan(el) => el,
            FormGridRow::Pair { control, .. } => control,
        }
    }

    pub(super) fn is_no_style(&self) -> bool {
        self.no_style
    }

    pub(super) fn has_col_spans(&self) -> bool {
        self.label_col.is_some() || self.wrapper_col.is_some() || self.wrapper_offset.is_some()
    }

    pub(super) fn effective_layout(&self, form_layout: FormLayout, viewport_w: f32) -> FormLayout {
        let base = self.layout.unwrap_or(form_layout);
        if base == FormLayout::Horizontal && viewport_w < 576.0 {
            FormLayout::Vertical
        } else {
            base
        }
    }

    /// Builds this item into grid cells for a parent horizontal `Form` (2-column or 24-column CSS
    /// Grid), or a full-row span when `no_style`, unlabelled at X=0, or layout is overridden.
    pub(super) fn build_grid_row(self, cx: &UiCtx, mode: FormGridMode) -> FormGridRow {
        self.build_inner(cx, Some(mode))
    }

    fn build_inner(self, cx: &UiCtx, grid: Option<FormGridMode>) -> FormGridRow {
        let inherited = cx
            .store()
            .get::<FormInheritedCfg>(cx.scope(), FORM_INHERITED_CTX_KEY);

        let eff_disabled = self.disabled
            || inherited.as_ref().is_some_and(|c| c.disabled)
            || cx.field_disabled();
        let eff_size = self
            .size
            .or_else(|| inherited.as_ref().and_then(|c| c.size))
            .or(cx.field_size());
        let eff_status = self.status.or(cx.field_status());

        let theme = cx.theme();
        let locale = cx.locale();
        let base_layout = self
            .layout
            .or_else(|| inherited.as_ref().map(|c| c.layout))
            .unwrap_or(FormLayout::Vertical);
        // Official Ant Design v6: horizontal layout stacks vertically at viewport width < 576px.
        let effective_layout =
            if base_layout == FormLayout::Horizontal && theme.screens().width < 576.0 {
                FormLayout::Vertical
            } else {
                base_layout
            };
        let is_inline = effective_layout == FormLayout::Inline;

        let child_cx = cx.with_field_context(FieldScope {
            status: eff_status,
            disabled: eff_disabled,
            size: eff_size,
        });
        let prev_inline_override = if !self.no_style {
            match inherited.clone() {
                Some(mut cfg) if cfg.inline_item != is_inline => {
                    let orig = cfg.clone();
                    cfg.inline_item = is_inline;
                    cx.store().set(cx.scope(), FORM_INHERITED_CTX_KEY, cfg);
                    Some(Some(orig))
                }
                None if is_inline => {
                    cx.store().set(
                        cx.scope(),
                        FORM_INHERITED_CTX_KEY,
                        FormInheritedCfg {
                            form_key: self.form_key.clone(),
                            layout: FormLayout::Inline,
                            required_mark: self.required_mark.unwrap_or(RequiredMark::Default),
                            colon: self.colon.unwrap_or(true),
                            label_align: self.label_align.unwrap_or(FormLabelAlign::End),
                            label_wrap: self.label_wrap.unwrap_or(false),
                            label_width: self.label_width,
                            label_col: self.label_col,
                            wrapper_col: self.wrapper_col,
                            variant: None,
                            inline_item: true,
                            disabled: eff_disabled,
                            size: eff_size,
                        },
                    );
                    Some(None)
                }
                _ => None,
            }
        } else {
            None
        };
        let built_control = match self.control {
            FormItemControl::Static(el) => el,
            FormItemControl::Render(f) => f(&child_cx),
            FormItemControl::Slot(slot) => slot.render_el(&child_cx),
        };
        if let Some(restore) = prev_inline_override {
            if let Some(orig) = restore {
                cx.store().set(cx.scope(), FORM_INHERITED_CTX_KEY, orig);
            } else {
                cx.store().remove::<FormInheritedCfg>(cx.scope(), FORM_INHERITED_CTX_KEY);
            }
        }
        let span_cols = match grid {
            Some(FormGridMode::Col24 { .. }) => 24,
            Some(FormGridMode::TwoCol { .. }) => 2,
            None => 0,
        };
        if self.no_style {
            let out = if let Some(grid_mode) = grid {
                let r = match grid_mode {
                    FormGridMode::TwoCol { grid_row, .. }
                    | FormGridMode::Col24 { grid_row } => grid_row,
                };
                el().key(format!("{}/ns-{r}", self.key))
                    .grid_place(0, span_cols, r, 1)
                    .transition(Transition::none())
                    .frame_motion(Anim::INSTANT)
                    .child(built_control)
            } else {
                built_control
            };
            return FormGridRow::FullSpan(out);
        }

        let size = eff_size.unwrap_or(theme.component_size);
        let control_h = theme.size_height(size);
        let eff_required_mark = self
            .required_mark
            .or_else(|| inherited.as_ref().map(|c| c.required_mark))
            .unwrap_or(RequiredMark::Default);
        let eff_colon = self
            .colon
            .or_else(|| inherited.as_ref().map(|c| c.colon))
            .unwrap_or(true);
        let eff_label_align = self
            .label_align
            .or_else(|| inherited.as_ref().map(|c| c.label_align))
            .unwrap_or(FormLabelAlign::End);
        let eff_label_wrap = self
            .label_wrap
            .or_else(|| inherited.as_ref().map(|c| c.label_wrap))
            .unwrap_or(false);
        let eff_label_width = self
            .label_width
            .or_else(|| inherited.as_ref().and_then(|c| c.label_width));
        let eff_label_col = self
            .label_col
            .or_else(|| inherited.as_ref().and_then(|c| c.label_col));
        let eff_wrapper_col = self
            .wrapper_col
            .or_else(|| inherited.as_ref().and_then(|c| c.wrapper_col));
        let eff_required = self.required.unwrap_or(false);

        let in_grid = grid.filter(|_| effective_layout == FormLayout::Horizontal);
        let standalone_24 = in_grid.is_none()
            && effective_layout == FormLayout::Horizontal
            && (eff_label_col.is_some()
                || eff_wrapper_col.is_some()
                || self.wrapper_offset.is_some());
        let col24_l_span = eff_label_col.unwrap_or(8).clamp(1, 24) as usize;
        let col24_stacked = self.label.is_some()
            && col24_l_span == 24
            && (matches!(in_grid, Some(FormGridMode::Col24 { .. })) || standalone_24);
        let show_colon = eff_colon && effective_layout != FormLayout::Vertical && !col24_stacked;
        let lbl_color = if eff_disabled {
            theme.color_text_disabled
        } else {
            theme.color_text
        };

        let resolved_help = if self.help.is_none()
            && eff_required
            && eff_status == Some(ValidateStatus::Error)
        {
            Some(
                locale
                    .form
                    .format_required(self.label.as_deref().unwrap_or(""))
                    .trim()
                    .to_owned(),
            )
        } else {
            self.help
        };

        let label_el = self.label.map(|lbl| {
            let mut r = row().center_y().gap(0.0);
            match eff_required_mark {
                RequiredMark::Default if eff_required => {
                    r = r.child(
                        text("*")
                            .font(theme.font_base())
                            .color(theme.error.base)
                            .pr(theme.margin_xxs),
                    );
                }
                RequiredMark::Customize => {
                    let is_zh = is_zh_cn_tag(locale.lang_tag());
                    let (tag_txt, tag_bg, tag_border, tag_fg) = if eff_required {
                        (
                            if is_zh { "必填" } else { "Required" },
                            theme.error.bg,
                            theme.error.border,
                            theme.error.base,
                        )
                    } else {
                        (
                            if is_zh { "可选" } else { "optional" },
                            theme.warning.bg,
                            theme.warning.border,
                            theme.warning.base,
                        )
                    };
                    r = r.child(
                        el().px(6.0).h(20.0).center().mr(6.0)
                            .radius(theme.border_radius_sm)
                            .fill(tag_bg).border(1.0, tag_border).border_layout()
                            .child(text(tag_txt).font(theme.font_sm()).color(tag_fg)),
                    );
                }
                _ => {}
            }
            let clean_lbl = if show_colon && !lbl.trim().is_empty() {
                lbl.trim_end().trim_end_matches([':', '：'])
            } else {
                lbl.as_str()
            };
            let mut lbl_txt = text(clean_lbl.to_owned()).font(theme.font_base()).color(lbl_color);
            if eff_label_wrap {
                lbl_txt = lbl_txt.shrink_by(1.0).wrap();
            }
            r = r.child(lbl_txt);
            if eff_required_mark == RequiredMark::Optional && !eff_required {
                let opt_lbl = self.optional_text.unwrap_or_else(|| locale.form.optional.clone());
                r = r.child(
                    text(opt_lbl)
                        .font(theme.font_sm())
                        .color(theme.color_text_tertiary)
                        .pl(theme.margin_xxs),
                );
            }
            if let Some(tip) = self.tooltip {
                r = r.child(
                    el().key(format!("{}/tooltip", self.key)).help(tip).pl(theme.margin_xxs).center().child(
                        AntIcon::new(&crate::icons::QUESTION_CIRCLE)
                            .size(13.0)
                            .color(theme.color_text_tertiary)
                            .build(cx),
                    ),
                );
            }
            if show_colon {
                r = r.child(
                    text(":")
                        .font(theme.font_base())
                        .color(lbl_color)
                        .pl(theme.margin_xxs * 0.5),
                );
            }
            let laid_label = match (effective_layout, in_grid) {
                (FormLayout::Horizontal, Some(FormGridMode::TwoCol { grid_row, has_fixed_col0 })) => {
                    let mut hr = r
                        .pr(theme.margin_xs)
                        .min_h(control_h)
                        .self_start()
                        .grid_place(0, 1, grid_row, 1);
                    if let Some(w) = self.label_width {
                        hr = hr.w(w);
                        if !eff_label_wrap {
                            hr = hr.clip_x();
                        }
                    } else if has_fixed_col0 {
                        hr = hr.min_w(0.0);
                        if !eff_label_wrap {
                            hr = hr.clip_x();
                        }
                    }
                    match eff_label_align {
                        FormLabelAlign::Start => hr.justify_start(),
                        FormLabelAlign::End => hr.justify_end(),
                    }
                }
                (FormLayout::Horizontal, Some(FormGridMode::Col24 { grid_row })) => {
                    if col24_stacked {
                        r.pb(theme.padding_xs)
                    } else {
                        let mut hr = r
                            .pr(theme.margin_xs)
                            .min_h(control_h)
                            .min_w(0.0)
                            .self_start()
                            .grid_place(0, col24_l_span, grid_row, 1);
                        if let Some(w) = self.label_width {
                            hr = hr.w(w);
                        }
                        if !eff_label_wrap {
                            hr = hr.clip_x();
                        }
                        match eff_label_align {
                            FormLabelAlign::Start => hr.justify_start(),
                            FormLabelAlign::End => hr.justify_end(),
                        }
                    }
                }
                (FormLayout::Horizontal, None) if standalone_24 => {
                    if col24_stacked {
                        r.pb(theme.padding_xs)
                    } else {
                        let mut hr = r
                            .pr(theme.margin_xs)
                            .min_h(control_h)
                            .min_w(0.0)
                            .self_start()
                            .grid_place(0, col24_l_span, 0, 1);
                        if let Some(w) = self.label_width {
                            hr = hr.w(w);
                        }
                        if !eff_label_wrap {
                            hr = hr.clip_x();
                        }
                        match eff_label_align {
                            FormLabelAlign::Start => hr.justify_start(),
                            FormLabelAlign::End => hr.justify_end(),
                        }
                    }
                }
                (FormLayout::Horizontal, None) => {
                    let mut hr = r.pr(theme.margin_xs).self_start();
                    if let Some(w) = eff_label_width {
                        hr = hr.w(w);
                        hr = if eff_label_wrap {
                            hr.min_h(control_h)
                        } else {
                            hr.h(control_h).clip_x()
                        };
                    } else {
                        hr = hr.min_h(control_h);
                    }
                    match eff_label_align {
                        FormLabelAlign::Start => hr.justify_start(),
                        FormLabelAlign::End => hr.justify_end(),
                    }
                }
                (FormLayout::Vertical, _) => r.pb(theme.padding_xs),
                (FormLayout::Inline, _) => r.pr(theme.margin_xs).h(control_h),
            }
            .key(format!("{}/label", self.key))
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT);
            self.parts.apply_part(FormItemPart::Label, laid_label, theme)
        });

        let feedback_icon = if self.has_feedback {
            eff_status.map(|st| {
                let (glyph, color, spin) = match st {
                    ValidateStatus::Success => (&crate::icons::CHECK_CIRCLE_FILLED, theme.success.base, false),
                    ValidateStatus::Warning => (&crate::icons::EXCLAMATION_CIRCLE_FILLED, theme.warning.base, false),
                    ValidateStatus::Error => (&crate::icons::CLOSE_CIRCLE_FILLED, theme.error.base, false),
                    ValidateStatus::Validating => (&crate::icons::LOADING, theme.primary.base, true),
                };
                let fb = el()
                    .key(format!("{}/feedback", self.key))
                    .w(20.0)
                    .h(control_h)
                    .center()
                    .child(AntIcon::new(glyph).size(14.0).color(color).spin(spin).build(cx));
                self.parts.apply_part(FormItemPart::Feedback, fb, theme)
            })
        } else {
            None
        };

        let control_wrap = self
            .parts
            .apply_part(FormItemPart::Control, built_control, theme);
        let control_row = if let Some(fb) = feedback_icon {
            let fb_row = if is_inline {
                row()
                    .center_y()
                    .gap(theme.padding_xs)
                    .child(el().child(control_wrap))
                    .child(fb)
            } else {
                row()
                    .w_full()
                    .center_y()
                    .gap(theme.padding_xs)
                    .child(el().grow(1.0).min_w(0.0).child(control_wrap))
                    .child(fb)
            };
            fb_row
                .transition(Transition::none())
                .frame_motion(Anim::INSTANT)
        } else {
            control_wrap
        };

        // Fixed-topology animated help/error disclosure (zero layout bounce + smooth collapse).
        let help_cache_key = format!("{}/help_cache", self.key);
        let has_help = resolved_help.is_some();
        let help_payload = if let Some(ref msg) = resolved_help {
            let entry = FormHelpCache {
                text: msg.clone(),
                status: eff_status,
            };
            cx.store().set(cx.scope(), &help_cache_key, entry.clone());
            Some(entry)
        } else {
            cx.store().get::<FormHelpCache>(cx.scope(), &help_cache_key)
        };

        let help_inner = if let Some(payload) = help_payload {
            let help_c = match payload.status {
                Some(ValidateStatus::Error) => theme.error.text,
                Some(ValidateStatus::Warning) => theme.warning.text,
                Some(ValidateStatus::Success) => theme.success.text,
                _ => theme.color_text_tertiary,
            };
            let mut msg = text(payload.text)
                .key(format!("{}/help", self.key))
                .font(theme.font_base())
                .color(help_c)
                .pt(2.0)
                .wrap();
            if has_help && payload.status == Some(ValidateStatus::Error) {
                msg = msg.role("alert").live_region(LiveRegion::Assertive);
            }
            self.parts.apply_part(FormItemPart::Help, msg, theme)
        } else {
            el().key(format!("{}/help-empty", self.key)).w_full().h(0.0)
        };
        let help_disclosure = MotionPrimitives::animated_disclosure_box(help_inner, has_help, theme)
            .key(format!("{}/help-box", self.key))
            .w_full();

        let mut field_col = if is_inline {
            col().items_start().gap(2.0)
        } else {
            col().w_full().min_w(0.0).items_start().gap(2.0)
        }
        .key(format!("{}/field", self.key))
        .instant_entrances()
        .child_exit(Transition::none())
        .transition(Transition::none())
        .frame_motion(Anim::INSTANT)
        .child(control_row)
        .child(help_disclosure);
        if let Some(extra) = self.extra {
            let ex_el = text(extra)
                .w_full()
                .font(theme.font_base())
                .color(theme.color_text_tertiary)
                .pt(2.0)
                .wrap();
            field_col = field_col.child(self.parts.apply_part(FormItemPart::Extra, ex_el, theme));
        }

        let item_mb = self.margin_bottom.unwrap_or(theme.margin_lg);
        let target_spacer_h = if effective_layout == FormLayout::Inline {
            0.0
        } else if has_help {
            (item_mb - 20.0).max(2.0)
        } else {
            item_mb
        };
        let spacer_state_key = format!("{}/spacer_state", self.key);
        let prev_spacer = cx
            .store()
            .get::<FormSpacerState>(cx.scope(), &spacer_state_key);
        cx.store().set(
            cx.scope(),
            &spacer_state_key,
            FormSpacerState {
                is_inline,
                has_help,
            },
        );
        let animate_spacer = theme.motion
            && !is_inline
            && prev_spacer.is_some_and(|p| !p.is_inline && p.has_help != has_help);
        let mut spacer = el()
            .key(format!("{}/spacer", self.key))
            .w_full()
            .h(target_spacer_h)
            .transition(Transition::none());
        if animate_spacer {
            spacer = spacer
                .animated_changes()
                .frame_motion(Curve::tween_proportional(DISCLOSURE_DURATION, SLIDE_EASING));
        } else {
            spacer = spacer.instant_changes().frame_motion(Anim::INSTANT);
        }

        let compute_col24_ctrl = |has_label: bool| -> (usize, usize) {
            let base_off = if has_label {
                col24_l_span
            } else if self.label_null {
                eff_label_col.unwrap_or(0) as usize
            } else {
                0
            };
            let ctrl_col = if has_label {
                (base_off + self.wrapper_offset.unwrap_or(0) as usize).min(23)
            } else {
                (self.wrapper_offset.map_or(base_off, |o| o as usize)).min(23)
            };
            let w_span = eff_wrapper_col
                .map(|w| w as usize)
                .unwrap_or(24 - ctrl_col)
                .min(24 - ctrl_col)
                .max(1);
            (ctrl_col, w_span)
        };

        let has_label = label_el.is_some();
        let (mut root, grid_label, is_pair) = match in_grid {
            Some(FormGridMode::TwoCol { grid_row, .. }) => {
                if has_label || self.label_null || self.wrapper_offset.is_some_and(|o| o > 0) {
                    (
                        col()
                            .key(self.key.clone())
                            .child(field_col)
                            .child(spacer)
                            .grid_place(1, 1, grid_row, 1),
                        label_el,
                        true,
                    )
                } else {
                    (
                        col()
                            .key(self.key.clone())
                            .child(field_col)
                            .child(spacer)
                            .grid_place(0, 2, grid_row, 1),
                        None,
                        false,
                    )
                }
            }
            Some(FormGridMode::Col24 { grid_row }) => {
                if col24_stacked {
                    (
                        col()
                            .key(self.key.clone())
                            .w_full()
                            .children(label_el)
                            .child(field_col)
                            .child(spacer)
                            .grid_place(0, 24, grid_row, 1),
                        None,
                        false,
                    )
                } else {
                    let (ctrl_col, w_span) = compute_col24_ctrl(has_label);
                    (
                        col()
                            .key(self.key.clone())
                            .min_w(0.0)
                            .child(field_col)
                            .child(spacer)
                            .grid_place(ctrl_col, w_span, grid_row, 1),
                        label_el,
                        true,
                    )
                }
            }
            None if is_inline => (
                row()
                    .key(self.key.clone())
                    .items_start()
                    .children(label_el)
                    .child(field_col),
                None,
                false,
            ),
            None if standalone_24 && !col24_stacked => {
                let (ctrl_col, w_span) = compute_col24_ctrl(has_label);
                (
                    el().key(self.key.clone())
                        .w_full()
                        .equal_columns(24)
                        .children(label_el)
                        .child(field_col.grid_place(ctrl_col, w_span, 0, 1))
                        .child(spacer.grid_place(0, 24, 1, 1)),
                    None,
                    false,
                )
            }
            None if effective_layout == FormLayout::Horizontal && !col24_stacked => {
                let c0 = eff_label_width.map_or_else(GridTrack::auto, GridTrack::fixed);
                let mut g = el()
                    .key(self.key.clone())
                    .w_full()
                    .grid_columns(&[c0, GridTrack::new(0.0, 1.0)]);
                if let Some(lbl) = label_el {
                    g = g.child(lbl.grid_place(0, 1, 0, 1));
                }
                g = g
                    .child(field_col.grid_place(
                        if has_label { 1 } else { 0 },
                        if has_label { 1 } else { 2 },
                        0,
                        1,
                    ))
                    .child(spacer.grid_place(0, 2, 1, 1));
                (g, None, false)
            }
            None => (
                col()
                    .key(self.key.clone())
                    .w_full()
                    .children(label_el)
                    .child(field_col)
                    .child(spacer),
                None,
                false,
            ),
        };
        if in_grid.is_none()
            && let Some(grid_mode) = grid
        {
            let r = match grid_mode {
                FormGridMode::TwoCol { grid_row, .. }
                | FormGridMode::Col24 { grid_row } => grid_row,
            };
            root = root.grid_place(0, span_cols, r, 1);
        }
        root = root
            .instant_entrances()
            .child_exit(Transition::none())
            .transition(Transition::none())
            .frame_motion(Anim::INSTANT);
        if let Some(fk) = self
            .form_key
            .or_else(|| inherited.and_then(|c| c.form_key))
        {
            let field_name = self.name.as_deref().unwrap_or(&self.key);
            root = register_form_item_target(
                cx.store(),
                cx.scope(),
                &fk,
                field_name,
                &self.key,
                self.control_key.as_deref(),
                root,
            );
        }
        let root = self.parts.apply_part(FormItemPart::Root, root, theme);
        let root = self.parts.apply_root(root, theme);
        if is_pair {
            FormGridRow::Pair {
                label: grid_label,
                control: root,
            }
        } else {
            FormGridRow::FullSpan(root)
        }
    }
}
