//! Open, extensible sub-renderer registry ([`MarkdownComponents`]) for [`super::Markdown`] and
//! [`super::SyntaxMarkdown`].
//!
//! Plugin registry modeled on `components` + `MarkdownElements` so applications can bundle
//! custom fenced code renderers (```` ```metric ````, ```` ```chart ````), streaming fence
//! placeholders, custom HTML/XML block tags (`<antThinking>`, `<antArtifact>`), custom `[!TAG]`
//! alerts, Mermaid/math overrides, and `BlockChrome` action/body hooks once and share the handle
//! across every message or document instance.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use rune::{Color, El, InlineImage};

use super::MarkdownAlertKind;
use super::block_chrome::{BlockActionCtx, BlockBodyCtx, BlockVariant};

/// Metadata passed into [`MarkdownComponents::fence_renderer`], `fence_placeholder`,
/// `diagram_renderer`, and `math_renderer`.
pub struct MarkdownFenceCtx<'a> {
    pub key: String,
    pub index: usize,
    pub language: &'a str,
    pub info: &'a str,
    pub title: Option<&'a str>,
    pub source: &'a str,
    pub open: bool,
    pub streaming: bool,
    pub full_featured: bool,
    pub variant: BlockVariant,
    pub available_width: Option<f32>,
}

/// Context passed into [`MarkdownComponents::tag_renderer`] for HTML/XML block elements such as
/// `<antThinking>`, `<antArtifact ...>`, or custom `<details>` overrides.
pub struct MarkdownTagCtx<'a> {
    pub key: String,
    pub tag: &'a str,
    pub attrs: &'a BTreeMap<String, String>,
    pub summary: Option<&'a str>,
    pub inner: &'a str,
    pub unclosed: bool,
    pub streaming: bool,
    pub(crate) render_inner_fn: &'a dyn Fn(&str, &UiCtx) -> El,
}

impl MarkdownTagCtx<'_> {
    /// Recursively renders `self.inner` as nested Markdown (supporting code blocks, Mermaid,
    /// alerts, math, and interactive task checkboxes).
    pub fn render_inner(&self, cx: &UiCtx) -> El {
        (self.render_inner_fn)(self.inner, cx)
    }

    /// Recursively renders an arbitrary Markdown snippet using the enclosing document's style,
    /// extensions, and `WidgetStore` scope.
    pub fn render_markdown(&self, markdown_src: &str, cx: &UiCtx) -> El {
        (self.render_inner_fn)(markdown_src, cx)
    }
}

/// Context passed into [`MarkdownComponents::alert_renderer`] for standard GFM callout alerts
/// (`[!NOTE]`..`[!CAUTION]`) and custom `[!TAG]` callouts.
pub struct MarkdownAlertCtx<'a> {
    pub key: String,
    pub kind_tag: &'a str,
    pub kind: Option<MarkdownAlertKind>,
    pub title: Option<&'a str>,
    pub body: &'a str,
    pub streaming: bool,
    pub(crate) render_body_fn: &'a dyn Fn(&str, &UiCtx) -> El,
}

impl MarkdownAlertCtx<'_> {
    /// Recursively renders `self.body` as nested Markdown inside the alert container.
    pub fn render_body(&self, cx: &UiCtx) -> El {
        (self.render_body_fn)(self.body, cx)
    }
}

/// Context passed into [`MarkdownComponents::inline_math_renderer`].
pub struct MarkdownInlineMathCtx<'a> {
    pub source: &'a str,
    pub display_style: bool,
    pub font_size: f32,
    pub color: Color,
}

/// Metadata passed alongside [`BlockActionCtx`] / [`BlockBodyCtx`] into
/// [`MarkdownComponents::code_actions_render`] and [`MarkdownComponents::code_body_render`].
pub struct MarkdownCodeMeta<'a> {
    pub key: &'a str,
    pub language: &'a str,
    pub title: Option<&'a str>,
    pub source: &'a str,
    pub is_diff: bool,
    pub wrapped: bool,
    pub open: bool,
}

pub type MarkdownFenceRenderFn = Rc<dyn Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El>>;
pub type MarkdownTagRenderFn = Rc<dyn Fn(&MarkdownTagCtx<'_>, &UiCtx) -> El>;
pub type MarkdownAlertRenderFn = Rc<dyn Fn(&MarkdownAlertCtx<'_>, &UiCtx) -> Option<El>>;
pub type MarkdownInlineMathRenderFn = Rc<dyn Fn(&MarkdownInlineMathCtx<'_>) -> Option<InlineImage>>;
pub type MarkdownCodeActionsRenderFn =
    Rc<dyn Fn(&MarkdownCodeMeta<'_>, &BlockActionCtx<'_>, &UiCtx) -> El>;
pub type MarkdownCodeBodyRenderFn =
    Rc<dyn Fn(&MarkdownCodeMeta<'_>, &BlockBodyCtx<'_>, &UiCtx) -> El>;

#[derive(Clone, Default)]
struct RegistryInner {
    fences: BTreeMap<String, MarkdownFenceRenderFn>,
    fence_placeholders: BTreeMap<String, MarkdownFenceRenderFn>,
    tags: BTreeMap<String, MarkdownTagRenderFn>,
    alert: Option<MarkdownAlertRenderFn>,
    diagram: Option<MarkdownFenceRenderFn>,
    math: Option<MarkdownFenceRenderFn>,
    inline_math: Option<MarkdownInlineMathRenderFn>,
    code_actions: Option<MarkdownCodeActionsRenderFn>,
    code_body: Option<MarkdownCodeBodyRenderFn>,
}

/// Cheaply cloneable registry of custom sub-renderers attached via
/// [`super::Markdown::components`].
#[derive(Clone, Default)]
pub struct MarkdownComponents {
    inner: Rc<RegistryInner>,
}

impl MarkdownComponents {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        let r = &self.inner;
        r.fences.is_empty()
            && r.fence_placeholders.is_empty()
            && r.tags.is_empty()
            && r.alert.is_none()
            && r.diagram.is_none()
            && r.math.is_none()
            && r.inline_math.is_none()
            && r.code_actions.is_none()
            && r.code_body.is_none()
    }

    /// Registers a custom renderer for fenced code blocks matching `lang` (ASCII case-insensitive).
    /// Returning `None` gracefully falls back to the built-in [`super::BlockChrome`] code block.
    pub fn fence_renderer(
        mut self,
        lang: impl Into<String>,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner)
            .fences
            .insert(lang.into().trim().to_ascii_lowercase(), Rc::new(f));
        self
    }

    /// Registers a placeholder rendered for `lang` fences while no active renderer handles them.
    pub fn fence_placeholder(
        mut self,
        lang: impl Into<String>,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner)
            .fence_placeholders
            .insert(lang.into().trim().to_ascii_lowercase(), Rc::new(f));
        self
    }

    /// Registers a custom block tag renderer (case-insensitive HTML/XML tag name such as
    /// `"antThinking"`, `"antArtifact"`, or overriding `"details"`).
    pub fn tag_renderer(
        mut self,
        tag_name: impl Into<String>,
        f: impl Fn(&MarkdownTagCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner)
            .tags
            .insert(tag_name.into().trim().to_ascii_lowercase(), Rc::new(f));
        self
    }

    /// Registers a custom alert renderer for standard GFM callout alerts and custom `[!TAG]` callouts.
    /// Returning `None` falls back to default alert rendering for the 5 standard kinds.
    pub fn alert_renderer(
        mut self,
        f: impl Fn(&MarkdownAlertCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).alert = Some(Rc::new(f));
        self
    }

    /// Overrides the built-in native Mermaid diagram renderer.
    pub fn diagram_renderer(
        mut self,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).diagram = Some(Rc::new(f));
        self
    }

    /// Overrides display math fences (```` ```math ````, ```` ```latex ````, `$$...$$`).
    pub fn math_renderer(
        mut self,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).math = Some(Rc::new(f));
        self
    }

    /// Overrides inline math rendering (`$...$`, `\(...\)`).
    pub fn inline_math_renderer(
        mut self,
        f: impl Fn(&MarkdownInlineMathCtx<'_>) -> Option<InlineImage> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).inline_math = Some(Rc::new(f));
        self
    }

    /// Customizes or augments action buttons inside built-in `code` and `diff` [`super::BlockChrome`]
    /// headers.
    pub fn code_actions_render(
        mut self,
        f: impl Fn(&MarkdownCodeMeta<'_>, &BlockActionCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).code_actions = Some(Rc::new(f));
        self
    }

    /// Wraps or replaces the body inside built-in `code` and `diff` [`super::BlockChrome`] cards.
    pub fn code_body_render(
        mut self,
        f: impl Fn(&MarkdownCodeMeta<'_>, &BlockBodyCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.inner).code_body = Some(Rc::new(f));
        self
    }

    pub fn registered_tags(&self) -> BTreeSet<String> {
        self.inner.tags.keys().cloned().collect()
    }

    pub fn has_custom_alert_renderer(&self) -> bool {
        self.inner.alert.is_some()
    }

    pub fn fence_langs(&self) -> impl Iterator<Item = &str> {
        self.inner.fences.keys().map(String::as_str)
    }

    pub(crate) fn fence_entries(&self) -> impl Iterator<Item = (&str, &MarkdownFenceRenderFn)> {
        self.inner.fences.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub(crate) fn placeholder_entries(&self) -> impl Iterator<Item = (&str, &MarkdownFenceRenderFn)> {
        self.inner
            .fence_placeholders
            .iter()
            .map(|(k, v)| (k.as_str(), v))
    }

    pub(crate) fn tag_renderer_for(&self, tag: &str) -> Option<&MarkdownTagRenderFn> {
        self.inner.tags.get(&tag.to_ascii_lowercase())
    }

    pub(crate) fn alert_renderer_ref(&self) -> Option<&MarkdownAlertRenderFn> {
        self.inner.alert.as_ref()
    }

    pub(crate) fn diagram_renderer_ref(&self) -> Option<&MarkdownFenceRenderFn> {
        self.inner.diagram.as_ref()
    }

    pub(crate) fn math_renderer_ref(&self) -> Option<&MarkdownFenceRenderFn> {
        self.inner.math.as_ref()
    }

    pub(crate) fn inline_math_renderer_ref(&self) -> Option<&MarkdownInlineMathRenderFn> {
        self.inner.inline_math.as_ref()
    }

    pub(crate) fn code_actions_ref(&self) -> Option<&MarkdownCodeActionsRenderFn> {
        self.inner.code_actions.as_ref()
    }

    pub(crate) fn code_body_ref(&self) -> Option<&MarkdownCodeBodyRenderFn> {
        self.inner.code_body.as_ref()
    }
}
