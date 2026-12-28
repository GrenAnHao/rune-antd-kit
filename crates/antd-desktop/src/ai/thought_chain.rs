//! Collapsible reasoning timeline ([`ThoughtChain`]) and summary wrapper ([`ThinkingPanel`])
//! displaying `Pending` / `Running` / `Success` / `Error` status icons, tabular durations,
//! expandable tool input/output details, and strict 0-FPS idle once finished.

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_tokens::alpha_over;
use rune::{Color, Cursor, El, StateAccess, TextStyle, Tx, TxHandler, col, el, row, text};

use super::code_snippet::render_inline_mono_box;
use crate::brand_icons::stroke_extra;
use crate::locale::DesktopLocale;
use crate::markdown::BlockVariant;

/// Execution status for a single step in [`ThoughtChain`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ThoughtStepStatus {
    #[default]
    Pending,
    Running,
    Success,
    Error,
}

/// Single step descriptor inside [`ThoughtChain`].
pub struct ThoughtStep {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub status: ThoughtStepStatus,
    pub duration_ms: Option<u64>,
    pub icon: Option<IconSource>,
    pub input: Option<String>,
    pub output: Option<String>,
    pub body: Option<El>,
    pub default_expand: bool,
    pub expandable: bool,
}

impl ThoughtStep {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: None,
            status: ThoughtStepStatus::Pending,
            duration_ms: None,
            icon: None,
            input: None,
            output: None,
            body: None,
            default_expand: false,
            expandable: true,
        }
    }

    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn status(mut self, status: ThoughtStepStatus) -> Self {
        self.status = status;
        self
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn input(mut self, input: impl Into<String>) -> Self {
        self.input = Some(input.into());
        self
    }

    pub fn output(mut self, output: impl Into<String>) -> Self {
        self.output = Some(output.into());
        self
    }

    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    pub fn default_expand(mut self, expand: bool) -> Self {
        self.default_expand = expand;
        self
    }

    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    fn has_details(&self) -> bool {
        self.description.is_some()
            || self.input.is_some()
            || self.output.is_some()
            || self.body.is_some()
    }
}

/// Semantic sub-parts exposed by [`ThoughtChain`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThoughtChainPart {
    Root,
    Step,
    StepHeader,
    StepBody,
}

#[derive(Clone, Debug, Default)]
struct ThoughtChainUiState {
    expanded_keys: HashSet<String>,
    initialized: bool,
}

/// Multi-step reasoning / tool-call timeline with expandable step input/output details.
pub struct ThoughtChain {
    key: String,
    steps: Vec<ThoughtStep>,
    parts: PartModifiers<ThoughtChainPart>,
}

impl ThoughtChain {
    pub fn new(key: impl Into<String>, steps: Vec<ThoughtStep>) -> Self {
        Self {
            key: key.into(),
            steps,
            parts: PartModifiers::new(),
        }
    }

    pub fn parts(mut self, parts: PartModifiers<ThoughtChainPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let mut ui = store
            .get::<ThoughtChainUiState>(&scope, &self.key)
            .unwrap_or_default();
        if !ui.initialized {
            ui.initialized = true;
            for step in &self.steps {
                if step.default_expand && step.has_details() {
                    ui.expanded_keys.insert(step.key.clone());
                }
            }
            store.set(&scope, &self.key, ui.clone());
        }

        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };
        let count = self.steps.len();
        let mut root = col().key(self.key.clone()).w_full().min_w(0.0);

        for (idx, step) in self.steps.into_iter().enumerate() {
            let is_last = idx + 1 == count;
            let has_details = step.expandable && step.has_details();
            let expanded = has_details && ui.expanded_keys.contains(&step.key);
            let step_key = format!("{}/step-{}", self.key, step.key);

            let (status_ic, status_fg, status_bg, spin) = match step.status {
                ThoughtStepStatus::Pending => (
                    &core_icons::CLOCK_CIRCLE,
                    theme.color_text_tertiary,
                    alpha_over(theme.color_fill_tertiary, surf_base),
                    false,
                ),
                ThoughtStepStatus::Running => (
                    &core_icons::LOADING,
                    theme.primary.text,
                    alpha_over(theme.primary.bg, surf_base),
                    true,
                ),
                ThoughtStepStatus::Success => (
                    &core_icons::CHECK_CIRCLE,
                    theme.success.text,
                    alpha_over(theme.success.bg, surf_base),
                    false,
                ),
                ThoughtStepStatus::Error => (
                    &core_icons::CLOSE_CIRCLE,
                    theme.error.text,
                    alpha_over(theme.error.bg, surf_base),
                    false,
                ),
            };
            let icon_src = step.icon.unwrap_or_else(|| status_ic.into());

            let node_dot = el()
                .size(22.0, 22.0)
                .radius(11.0)
                .fill(status_bg)
                .center()
                .shrink_by(0.0)
                .child(
                    AntIcon::new(icon_src)
                        .size(13.0)
                        .color(status_fg)
                        .spin(spin)
                        .build(cx),
                );

            let mut rail_col = col().w(22.0).items_center().shrink_by(0.0).child(node_dot);
            if !is_last {
                rail_col = rail_col.child(
                    el().w(1.5)
                        .grow(1.0)
                        .min_h(12.0)
                        .mt(3.0)
                        .mb(3.0)
                        .fill(theme.color_border_secondary),
                );
            }

            let mut header_row = row()
                .key(format!("{step_key}/hdr"))
                .w_full()
                .min_w(0.0)
                .min_h(24.0)
                .gap(8.0)
                .center_y()
                .justify_between();

            let mut title_cluster = row().grow(1.0).min_w(0.0).gap(6.0).center_y();
            title_cluster = title_cluster.child(
                text(step.title)
                    .font(theme.font_strong())
                    .color(if step.status == ThoughtStepStatus::Pending {
                        theme.color_text_secondary
                    } else {
                        theme.color_text
                    })
                    .truncate()
                    .shrink_by(1.0),
            );
            header_row = header_row.child(title_cluster);

            let mut meta_cluster = row().gap(6.0).center_y().shrink_by(0.0);
            if let Some(ms) = step.duration_ms {
                meta_cluster = meta_cluster.child(
                    el().px(6.0)
                        .h(18.0)
                        .radius(9.0)
                        .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                        .center()
                        .child(
                            text(format_duration_ms(ms))
                                .font(theme.font_tabular(11.0).lh(14.0))
                                .color(theme.color_text_secondary),
                        ),
                );
            }
            if has_details {
                meta_cluster = meta_cluster.child(
                    AntIcon::new(if expanded {
                        &core_icons::DOWN
                    } else {
                        &core_icons::RIGHT
                    })
                    .size(10.0)
                    .color(theme.color_text_tertiary)
                    .build(cx),
                );
            }
            header_row = header_row.child(meta_cluster);

            if has_details {
                let st = store.clone();
                let sc = scope.clone();
                let rk = self.key.clone();
                let sk = step.key.clone();
                header_row = header_row
                    .role("button")
                    .expanded(expanded)
                    .cursor(Cursor::Pointer)
                    .radius(theme.border_radius_sm)
                    .px(4.0)
                    .py(2.0)
                    .hover_fill(theme.color_fill_quaternary)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |_, _| {
                        st.update(&sc, &rk, ThoughtChainUiState::default, |s| {
                            s.initialized = true;
                            if !s.expanded_keys.remove(&sk) {
                                s.expanded_keys.insert(sk.clone());
                            }
                        });
                    }));
            }
            let header_row = self
                .parts
                .apply_part(ThoughtChainPart::StepHeader, header_row, theme);

            let mut content_col = col()
                .grow(1.0)
                .min_w(0.0)
                .pb(if is_last { 2.0 } else { 12.0 })
                .gap(6.0)
                .child(header_row);

            if expanded {
                let mut detail_box = col()
                    .key(format!("{step_key}/body"))
                    .w_full()
                    .min_w(0.0)
                    .pl(4.0)
                    .gap(6.0);
                if let Some(desc) = step.description {
                    detail_box = detail_box.child(
                        text(desc)
                            .font(theme.font_sm())
                            .color(theme.color_text_secondary)
                            .wrap(),
                    );
                }
                if let Some(inp) = step.input {
                    detail_box = detail_box.child(
                        col()
                            .w_full()
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text(loc.input_label.clone())
                                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                    .color(theme.color_text_tertiary),
                            )
                            .child(render_inline_mono_box(
                                cx,
                                format!("{step_key}/input"),
                                &inp,
                                140.0,
                            )),
                    );
                }
                if let Some(out) = step.output {
                    detail_box = detail_box.child(
                        col()
                            .w_full()
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                text(loc.output_label.clone())
                                    .font(TextStyle::new(11.0, 600.0).lh(14.0))
                                    .color(theme.color_text_tertiary),
                            )
                            .child(render_inline_mono_box(
                                cx,
                                format!("{step_key}/output"),
                                &out,
                                160.0,
                            )),
                    );
                }
                if let Some(body) = step.body {
                    detail_box = detail_box.child(body);
                }
                content_col = content_col.child(
                    self.parts
                        .apply_part(ThoughtChainPart::StepBody, detail_box, theme),
                );
            }

            let step_row = row()
                .key(step_key)
                .w_full()
                .min_w(0.0)
                .gap(10.0)
                .child(rail_col)
                .child(content_col);
            root = root.child(self.parts.apply_part(ThoughtChainPart::Step, step_row, theme));
        }

        self.parts.apply_root(root, theme)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ThinkingPanelUiState {
    expanded: Option<bool>,
}

/// Semantic sub-parts exposed by [`ThinkingPanel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThinkingPanelPart {
    Root,
    Header,
    Body,
}

pub type ThinkingExpandFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Collapsible deep-thinking summary container wrapping a [`ThoughtChain`] (or custom body).
/// Stops spinning immediately and settles to strict `0-FPS` idle once `thinking == false`.
pub struct ThinkingPanel {
    key: String,
    title: Option<String>,
    thinking: bool,
    total_duration_ms: Option<u64>,
    steps: Vec<ThoughtStep>,
    body: Option<El>,
    variant: BlockVariant,
    default_expand: bool,
    expanded: Option<bool>,
    on_expand_change: Option<ThinkingExpandFn>,
    parts: PartModifiers<ThinkingPanelPart>,
}

impl ThinkingPanel {
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: None,
            thinking: false,
            total_duration_ms: None,
            steps: Vec::new(),
            body: None,
            variant: BlockVariant::Filled,
            default_expand: false,
            expanded: None,
            on_expand_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn thinking(mut self, thinking: bool) -> Self {
        self.thinking = thinking;
        self
    }

    pub fn total_duration_ms(mut self, ms: u64) -> Self {
        self.total_duration_ms = Some(ms);
        self
    }

    pub fn steps(mut self, steps: Vec<ThoughtStep>) -> Self {
        self.steps = steps;
        self
    }

    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn default_expand(mut self, expand: bool) -> Self {
        self.default_expand = expand;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    pub fn on_expand_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_expand_change = Some(Rc::new(move |sa, exp, tx| {
            f(sa.downcast::<S>(), exp, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ThinkingPanelPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store
            .get::<ThinkingPanelUiState>(&scope, &self.key)
            .unwrap_or_default();
        let is_ctrl = self.expanded.is_some();
        let expanded = self
            .expanded
            .unwrap_or_else(|| ui.expanded.unwrap_or(self.default_expand));

        let computed_ms = self.total_duration_ms.or_else(|| {
            let sum: u64 = self.steps.iter().filter_map(|s| s.duration_ms).sum();
            (sum > 0).then_some(sum)
        });
        let step_count = self.steps.len();
        let any_running = self.thinking
            || self
                .steps
                .iter()
                .any(|s| s.status == ThoughtStepStatus::Running);

        let header_title = self.title.unwrap_or_else(|| {
            if any_running {
                loc.thinking.clone()
            } else if let Some(ms) = computed_ms {
                loc.format_thought_duration(&format_duration_ms(ms))
            } else {
                loc.thought_complete.clone()
            }
        });

        let (outer_fill, _, border_c) =
            crate::markdown::block_chrome_surfaces(theme, self.variant);
        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };

        let st = store;
        let sc = scope;
        let k = self.key.clone();
        let cb = self.on_expand_change;
        let next_exp = !expanded;
        let toggle_h = TxHandler::from_erased(move |sa, tx| {
            if !is_ctrl {
                st.update(&sc, &k, ThinkingPanelUiState::default, |s| {
                    s.expanded = Some(next_exp);
                });
            }
            if let Some(f) = &cb {
                f(sa, next_exp, tx);
            }
        });

        let mut hdr_right = row().gap(6.0).center_y().shrink_by(0.0);
        if step_count > 0 {
            hdr_right = hdr_right.child(
                el().px(6.0)
                    .h(18.0)
                    .radius(9.0)
                    .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                    .center()
                    .child(
                        text(loc.format_steps_count(step_count))
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.color_text_secondary),
                    ),
            );
        }
        if let Some(ms) = computed_ms
            && !any_running
        {
            hdr_right = hdr_right.child(
                el().px(6.0)
                    .h(18.0)
                    .radius(9.0)
                    .fill(alpha_over(theme.primary.bg, surf_base))
                    .center()
                    .child(
                        text(format_duration_ms(ms))
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.primary.text),
                    ),
            );
        }
        hdr_right = hdr_right.child(
            AntIcon::new(if expanded {
                &core_icons::DOWN
            } else {
                &core_icons::RIGHT
            })
            .size(11.0)
            .color(theme.color_text_tertiary)
            .build(cx),
        );

        let header = row()
            .key(format!("{}/header", self.key))
            .role("button")
            .label(header_title.clone())
            .expanded(expanded)
            .w_full()
            .min_w(0.0)
            .px(if self.variant == BlockVariant::Borderless {
                2.0
            } else {
                12.0
            })
            .py(8.0)
            .gap(8.0)
            .center_y()
            .justify_between()
            .cursor(Cursor::Pointer)
            .hover_fill(theme.color_fill_quaternary)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(toggle_h)
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        AntIcon::new(if any_running {
                            &core_icons::LOADING
                        } else {
                            &stroke_extra::THINK
                        })
                        .size(15.0)
                        .color(if any_running {
                            theme.primary.text
                        } else {
                            theme.color_text_secondary
                        })
                        .spin(any_running)
                        .build(cx),
                    )
                    .child(
                        text(header_title)
                            .font(theme.font_strong())
                            .color(theme.color_text)
                            .truncate()
                            .shrink_by(1.0),
                    ),
            )
            .child(hdr_right);
        let header = self
            .parts
            .apply_part(ThinkingPanelPart::Header, header, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .radius(theme.border_radius_lg)
            .clip_rounded(theme.border_radius_lg)
            .child(header);

        match self.variant {
            BlockVariant::Filled => root = root.fill(outer_fill),
            BlockVariant::Outlined => {
                root = root
                    .fill(surf_base)
                    .border(1.0, border_c)
                    .border_layout();
            }
            BlockVariant::Borderless => {}
        }

        if expanded {
            let mut body_wrap = col()
                .key(format!("{}/body", self.key))
                .w_full()
                .min_w(0.0)
                .px(if self.variant == BlockVariant::Borderless {
                    4.0
                } else {
                    12.0
                })
                .py(10.0)
                .gap(8.0);
            if self.variant != BlockVariant::Borderless {
                body_wrap = body_wrap.border_sides([1.0, 0.0, 0.0, 0.0], border_c.alpha(0.65));
            }
            if !self.steps.is_empty() {
                body_wrap = body_wrap
                    .child(ThoughtChain::new(format!("{}/chain", self.key), self.steps).build(cx));
            }
            if let Some(extra) = self.body {
                body_wrap = body_wrap.child(extra);
            }
            root = root.child(
                self.parts
                    .apply_part(ThinkingPanelPart::Body, body_wrap, theme),
            );
        }

        self.parts.apply_root(root, theme)
    }
}

/// Formats elapsed milliseconds concisely (`142 ms` / `2.4 s`).
pub fn format_duration_ms(ms: u64) -> String {
    if ms >= 1000 {
        format!("{:.1} s", ms as f64 / 1000.0)
    } else {
        format!("{ms} ms")
    }
}

#[allow(dead_code)]
fn _keep_types(_: Color) {}
