//! Native Markdown renderer ([`Markdown`] and [`SyntaxMarkdown`]).
//!
//! Powered in pure Rust by `rune-kit-core` (`markdown`, `syntax`, `mermaid`, `math`) and
//! integrated with `AntTheme`, `UiCtx`, `WidgetStore`, `DesktopLocale`, the universal
//! [`BlockChrome`] base, an extensible [`MarkdownComponents`] sub-renderer registry, and native
//! [`Mermaid`](crate::mermaid::Mermaid) rendering:
//! - `Default` (`16px / 1.8 / 1.0 / 2.0`) and `Chat` (`14px / 1.6 / 0.25 / 1.0`) variants
//! - Incremental streaming (`animated`, `reveal`, `reveal_unit`, flicker-free open fences)
//! - Universal [`BlockChrome`] across `code`, `diff`, disabled `mermaid`, and custom fences/tags
//! - Open [`MarkdownComponents`] registry: custom `fence_renderer`, `fence_placeholder`,
//!   HTML/XML `tag_renderer` (`<antThinking>`, `<antArtifact>`), `alert_renderer`, Mermaid/math
//!   overrides, and `code_actions_render` / `code_body_render` hooks
//! - GFM pipe tables with horizontal scrolling and hover Copy Table (TSV)
//! - Interactive task list checkboxes (including inside `<details>`/alerts/tags), GFM &
//!   custom alerts, sandboxed off-UI-thread LaTeX math, footnotes, citations, and lightbox preview

mod block_chrome;
mod extensions;
mod lightbox;
mod render;
mod segments;
mod style;

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use antd_tokens::theme::AntTheme;
use rune::{El, InlineImage, Image, StateAccess, Tx};
use rune_kit_core::syntax::Highlighter;

pub use block_chrome::{
    BlockActionCtx, BlockActionsRenderFn, BlockBodyCtx, BlockBodyRenderFn, BlockChrome,
    BlockChromePart, BlockCopyFn, BlockExpandChangeFn, BlockVariant, block_icon_button,
    format_block_title, pretty_language_name,
};
#[cfg(feature = "ai")]
pub(crate) use block_chrome::resolve_block_surfaces as block_chrome_surfaces;
#[cfg(feature = "ai")]
pub(crate) use style::build_syntax_theme as build_markdown_syntax_theme;
pub use extensions::{
    MarkdownAlertCtx, MarkdownAlertRenderFn, MarkdownCodeActionsRenderFn,
    MarkdownCodeBodyRenderFn, MarkdownCodeMeta, MarkdownComponents, MarkdownFenceCtx,
    MarkdownFenceRenderFn, MarkdownInlineMathCtx, MarkdownInlineMathRenderFn, MarkdownTagCtx,
    MarkdownTagRenderFn,
};
pub use rune_kit_core::markdown::{
    Case as MarkdownCase, Dialect as MarkdownDialect, Highlight as MarkdownHighlight,
    find as find_markdown_matches,
};
pub use style::MarkdownTypography;

use crate::mermaid::{MermaidTheme, MermaidVariant};

/// Density and typographic variant for [`Markdown`] and [`SyntaxMarkdown`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownVariant {
    #[default]
    Default,
    Chat,
}

/// Reveal animation granularity for streaming text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MarkdownRevealUnit {
    #[default]
    Word,
    Grapheme,
}

/// Standard GFM Alert callout kind (`> [!NOTE]` .. `> [!CAUTION]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkdownAlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

/// Search result / AI citation metadata rendered as inline `[n]` pills and footer cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownCitation {
    pub title: String,
    pub url: String,
    pub domain: Option<String>,
    pub snippet: Option<String>,
}

impl MarkdownCitation {
    pub fn new(title: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            url: url.into(),
            domain: None,
            snippet: None,
        }
    }

    pub fn domain(mut self, domain: impl Into<String>) -> Self {
        self.domain = Some(domain.into());
        self
    }

    pub fn snippet(mut self, snippet: impl Into<String>) -> Self {
        self.snippet = Some(snippet.into());
        self
    }
}

/// Semantic sub-parts exposed by [`Markdown`] and [`SyntaxMarkdown`] for [`PartModifiers`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkdownPart {
    Root,
    CodeBlock,
    CodeHeader,
    Table,
    Alert,
    Details,
    Citations,
    Footnotes,
    Lightbox,
}

pub type MarkdownCopyCodeFn = Rc<dyn Fn(StateAccess<'_>, &str, &str, &mut Tx)>;
pub type MarkdownCitationClickFn = Rc<dyn Fn(StateAccess<'_>, &MarkdownCitation, &mut Tx)>;
pub type MarkdownPreviewChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type MarkdownCustomRenderFn = Rc<dyn Fn(&str, El, &UiCtx) -> El>;

pub(crate) type MarkdownLinkWireFn =
    Rc<dyn Fn(rune_kit_core::Markdown, &WidgetStore, &str, &str) -> rune_kit_core::Markdown>;
pub(crate) type MarkdownTaskWireFn =
    Rc<dyn Fn(rune_kit_core::Markdown, &WidgetStore, &str, &str, &str) -> rune_kit_core::Markdown>;

/// Minimal `<SyntaxMarkdown />` renderer (lightweight defaults, no full-featured
/// code headers, citations, or footnotes unless explicitly opted in).
pub struct SyntaxMarkdown {
    inner: Markdown,
}

impl SyntaxMarkdown {
    pub fn new(key: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            inner: Markdown::new(key, source)
                .variant(MarkdownVariant::Chat)
                .full_featured_code_block(false)
                .enable_alerts(false)
                .enable_details(false)
                .enable_footnotes(false),
        }
    }

    pub fn variant(mut self, variant: MarkdownVariant) -> Self {
        self.inner = self.inner.variant(variant);
        self
    }

    pub fn code_variant(mut self, variant: BlockVariant) -> Self {
        self.inner = self.inner.code_variant(variant);
        self
    }

    pub fn components(mut self, components: MarkdownComponents) -> Self {
        self.inner = self.inner.components(components);
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.inner = self.inner.animated(animated);
        self
    }

    pub fn enable_latex(mut self, enabled: bool) -> Self {
        self.inner = self.inner.enable_latex(enabled);
        self
    }

    pub fn enable_mermaid(mut self, enabled: bool) -> Self {
        self.inner = self.inner.enable_mermaid(enabled);
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.inner = self.inner.max_width(width);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        self.inner.build(cx)
    }
}

/// Full native Markdown renderer built on `rune-kit-core`.
pub struct Markdown {
    key: String,
    source: String,
    variant: MarkdownVariant,
    typography: Option<MarkdownTypography>,
    code_variant: BlockVariant,
    full_featured_code_block: bool,
    wrap_code: bool,
    scroll_wide: bool,
    animated: bool,
    streaming_motion: bool,
    reveal: f32,
    reveal_unit: MarkdownRevealUnit,
    selectable: bool,
    copy_source: bool,
    enable_latex: bool,
    enable_mermaid: bool,
    enable_alerts: bool,
    enable_details: bool,
    enable_footnotes: bool,
    enable_image_preview: bool,
    enable_link_icons: bool,
    math_scale: f32,
    max_width: Option<f32>,
    mermaid_theme: MermaidTheme,
    mermaid_variant_override: Option<MermaidVariant>,
    dialect: MarkdownDialect,
    highlighter: Option<Highlighter>,
    search_highlight: Option<(String, MarkdownCase)>,
    citations: Vec<MarkdownCitation>,
    image_resolver: Option<MarkdownImageResolver>,
    interactive_tasks: bool,
    on_link: Option<MarkdownLinkWireFn>,
    on_task: Option<MarkdownTaskWireFn>,
    on_copy_code: Option<MarkdownCopyCodeFn>,
    on_citation_click: Option<MarkdownCitationClickFn>,
    on_image_preview_change: Option<MarkdownPreviewChangeFn>,
    custom_render: Option<MarkdownCustomRenderFn>,
    components: MarkdownComponents,
    parts: PartModifiers<MarkdownPart>,
}

pub(crate) type MarkdownImageResolver = Rc<dyn Fn(&str) -> Option<Image>>;

impl Markdown {
    pub fn new(key: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            source: source.into(),
            variant: MarkdownVariant::Default,
            typography: None,
            code_variant: BlockVariant::Filled,
            full_featured_code_block: false,
            wrap_code: false,
            scroll_wide: true,
            animated: false,
            streaming_motion: true,
            reveal: -1.0,
            reveal_unit: MarkdownRevealUnit::Word,
            selectable: true,
            copy_source: false,
            enable_latex: true,
            enable_mermaid: true,
            enable_alerts: true,
            enable_details: true,
            enable_footnotes: true,
            enable_image_preview: true,
            enable_link_icons: false,
            math_scale: 2.0,
            max_width: None,
            mermaid_theme: MermaidTheme::Default,
            mermaid_variant_override: None,
            dialect: MarkdownDialect::default(),
            highlighter: None,
            search_highlight: None,
            citations: Vec::new(),
            image_resolver: None,
            interactive_tasks: false,
            on_link: None,
            on_task: None,
            on_copy_code: None,
            on_citation_click: None,
            on_image_preview_change: None,
            custom_render: None,
            components: MarkdownComponents::new(),
            parts: PartModifiers::new(),
        }
    }

    /// Attaches a window [`rune::Waker`] to the shared background LaTeX worker client stored in
    /// `store` so newly rasterized equations wake the UI thread immediately.
    pub fn attach_waker(store: &WidgetStore, waker: rune::Waker) {
        render::attach_math_waker(store, waker);
    }

    /// Polls the background LaTeX math worker client in `store`; returns `true` and marks `tx`
    /// animated when finished equation bitmaps are ready to paint.
    pub fn tick(store: &WidgetStore, tx: &mut Tx) -> bool {
        render::tick_math_client(store, tx)
    }

    pub fn variant(mut self, variant: MarkdownVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn typography(mut self, typography: MarkdownTypography) -> Self {
        self.typography = Some(typography);
        self
    }

    /// Sets the visual variant (`Filled` / `Outlined` / `Borderless`) shared across code, diff,
    /// and embedded Mermaid blocks (unless overridden via [`Self::mermaid_variant`]).
    pub fn code_variant(mut self, variant: BlockVariant) -> Self {
        self.code_variant = variant;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        let mut t = self
            .typography
            .unwrap_or_else(|| MarkdownTypography::for_variant(self.variant));
        t.font_size = size;
        self.typography = Some(t);
        self
    }

    pub fn line_height(mut self, mult: f32) -> Self {
        let mut t = self
            .typography
            .unwrap_or_else(|| MarkdownTypography::for_variant(self.variant));
        t.line_height = mult;
        self.typography = Some(t);
        self
    }

    pub fn header_multiple(mut self, mult: f32) -> Self {
        let mut t = self
            .typography
            .unwrap_or_else(|| MarkdownTypography::for_variant(self.variant));
        t.header_multiple = mult;
        self.typography = Some(t);
        self
    }

    pub fn margin_multiple(mut self, mult: f32) -> Self {
        let mut t = self
            .typography
            .unwrap_or_else(|| MarkdownTypography::for_variant(self.variant));
        t.margin_multiple = mult;
        self.typography = Some(t);
        self
    }

    pub fn full_featured_code_block(mut self, enabled: bool) -> Self {
        self.full_featured_code_block = enabled;
        self
    }

    pub fn wrap_code(mut self, wrap: bool) -> Self {
        self.wrap_code = wrap;
        self
    }

    pub fn scroll_wide(mut self, scroll: bool) -> Self {
        self.scroll_wide = scroll;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn streaming_motion(mut self, enabled: bool) -> Self {
        self.streaming_motion = enabled;
        self
    }

    pub fn reveal(mut self, seconds: f32) -> Self {
        self.reveal = seconds;
        self
    }

    pub fn reveal_unit(mut self, unit: MarkdownRevealUnit) -> Self {
        self.reveal_unit = unit;
        self
    }

    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    pub fn copy_source(mut self, copy_source: bool) -> Self {
        self.copy_source = copy_source;
        self
    }

    pub fn enable_latex(mut self, enabled: bool) -> Self {
        self.enable_latex = enabled;
        self
    }

    pub fn enable_mermaid(mut self, enabled: bool) -> Self {
        self.enable_mermaid = enabled;
        self
    }

    pub fn enable_alerts(mut self, enabled: bool) -> Self {
        self.enable_alerts = enabled;
        self
    }

    pub fn enable_details(mut self, enabled: bool) -> Self {
        self.enable_details = enabled;
        self
    }

    pub fn enable_footnotes(mut self, enabled: bool) -> Self {
        self.enable_footnotes = enabled;
        self
    }

    pub fn enable_image_preview(mut self, enabled: bool) -> Self {
        self.enable_image_preview = enabled;
        self
    }

    pub fn enable_link_icons(mut self, enabled: bool) -> Self {
        self.enable_link_icons = enabled;
        self
    }

    pub fn math_scale(mut self, scale: f32) -> Self {
        self.math_scale = if scale.is_finite() {
            scale.clamp(1.0, 3.0)
        } else {
            2.0
        };
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = (width.is_finite() && width > 120.0).then_some(width);
        self
    }

    pub fn mermaid_theme(mut self, theme: MermaidTheme) -> Self {
        self.mermaid_theme = theme;
        self
    }

    /// Explicitly overrides embedded Mermaid's variant independently of [`Self::code_variant`].
    pub fn mermaid_variant(mut self, variant: MermaidVariant) -> Self {
        self.mermaid_variant_override = Some(variant);
        self
    }

    pub fn dialect(mut self, dialect: MarkdownDialect) -> Self {
        self.dialect = dialect;
        self
    }

    pub fn highlighter(mut self, highlighter: Highlighter) -> Self {
        self.highlighter = Some(highlighter);
        self
    }

    pub fn search_highlight(mut self, query: impl Into<String>, case: MarkdownCase) -> Self {
        self.search_highlight = Some((query.into(), case));
        self
    }

    pub fn citations(mut self, citations: impl IntoIterator<Item = MarkdownCitation>) -> Self {
        self.citations = citations.into_iter().collect();
        self
    }

    pub fn image_resolver(mut self, resolver: impl Fn(&str) -> Option<Image> + 'static) -> Self {
        self.image_resolver = Some(Rc::new(resolver));
        self
    }

    /// Attaches a reusable [`MarkdownComponents`] sub-renderer registry.
    pub fn components(mut self, components: MarkdownComponents) -> Self {
        self.components = components;
        self
    }

    pub fn fence_renderer(
        mut self,
        lang: impl Into<String>,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        self.components = self.components.fence_renderer(lang, f);
        self
    }

    pub fn fence_placeholder(
        mut self,
        lang: impl Into<String>,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        self.components = self.components.fence_placeholder(lang, f);
        self
    }

    pub fn tag_renderer(
        mut self,
        tag_name: impl Into<String>,
        f: impl Fn(&MarkdownTagCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        self.components = self.components.tag_renderer(tag_name, f);
        self
    }

    pub fn alert_renderer(
        mut self,
        f: impl Fn(&MarkdownAlertCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        self.components = self.components.alert_renderer(f);
        self
    }

    pub fn diagram_renderer(
        mut self,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        self.components = self.components.diagram_renderer(f);
        self
    }

    pub fn math_renderer(
        mut self,
        f: impl Fn(&MarkdownFenceCtx<'_>, &UiCtx) -> Option<El> + 'static,
    ) -> Self {
        self.components = self.components.math_renderer(f);
        self
    }

    pub fn inline_math_renderer(
        mut self,
        f: impl Fn(&MarkdownInlineMathCtx<'_>) -> Option<InlineImage> + 'static,
    ) -> Self {
        self.components = self.components.inline_math_renderer(f);
        self
    }

    pub fn code_actions_render(
        mut self,
        f: impl Fn(&MarkdownCodeMeta<'_>, &BlockActionCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        self.components = self.components.code_actions_render(f);
        self
    }

    pub fn code_body_render(
        mut self,
        f: impl Fn(&MarkdownCodeMeta<'_>, &BlockBodyCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        self.components = self.components.code_body_render(f);
        self
    }

    /// Registers a typed link activation handler (`on_link` avoids attaching a wrong-type
    /// `downcast::<()>` stub when omitted).
    pub fn on_link<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        let f = Rc::new(f);
        self.on_link = Some(Rc::new(move |md, _store, _scope, _rk| {
            let cb = f.clone();
            md.on_link_tx(move |s: &mut S, url, tx| cb(s, url, tx))
        }));
        self
    }

    /// Registers a typed GFM task checkbox toggle handler (`(state, offset, checked, tx)`).
    pub fn on_task<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, bool, &mut Tx) + 'static,
    ) -> Self {
        let f = Rc::new(f);
        self.on_task = Some(Rc::new(move |md, _store, _scope, _rk, _seg_tag| {
            let cb = f.clone();
            md.on_task_tx(move |s: &mut S, _blk_key, offset, checked, tx| cb(s, offset, checked, tx))
        }));
        self
    }

    /// Enables uncontrolled interactive GFM task checkboxes backed by `WidgetStore` byte-offset
    /// overrides (requires caller's app state type `S` so Rune's `on_press` handler downcasts safely).
    pub fn interactive_tasks<S: 'static>(mut self) -> Self {
        self.interactive_tasks = true;
        self.on_task = Some(Rc::new(move |md, store, scope, rk, seg_tag| {
            let st = store.clone();
            let sc = scope.to_owned();
            let key = rk.to_owned();
            let stg = seg_tag.to_owned();
            md.on_task_tx(move |_s: &mut S, _blk_key, offset, checked, _tx| {
                st.update(&sc, &key, render::MarkdownUiState::default, |ui| {
                    ui.task_overrides.insert((stg.clone(), offset), checked);
                });
            })
        }));
        self
    }

    pub fn on_copy_code<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_copy_code = Some(Rc::new(move |sa, lang, code, tx| {
            f(sa.downcast::<S>(), lang, code, tx)
        }));
        self
    }

    pub fn on_copy_code_any(mut self, f: MarkdownCopyCodeFn) -> Self {
        self.on_copy_code = Some(f);
        self
    }

    pub fn on_citation_click<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &MarkdownCitation, &mut Tx) + 'static,
    ) -> Self {
        self.on_citation_click = Some(Rc::new(move |sa, cite, tx| {
            f(sa.downcast::<S>(), cite, tx)
        }));
        self
    }

    pub fn on_citation_click_any(mut self, f: MarkdownCitationClickFn) -> Self {
        self.on_citation_click = Some(f);
        self
    }

    pub fn on_image_preview_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_image_preview_change = Some(Rc::new(move |sa, open, tx| {
            f(sa.downcast::<S>(), open, tx)
        }));
        self
    }

    pub fn custom_render(mut self, f: impl Fn(&str, El, &UiCtx) -> El + 'static) -> Self {
        self.custom_render = Some(Rc::new(f));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<MarkdownPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: MarkdownPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let typography = self
            .typography
            .unwrap_or_else(|| MarkdownTypography::for_variant(self.variant));
        let mermaid_variant = self
            .mermaid_variant_override
            .unwrap_or_else(|| self.code_variant.into());
        render::render_markdown(
            cx,
            render::MarkdownRenderSpec {
                key: self.key,
                source: self.source,
                variant: self.variant,
                typography,
                code_variant: self.code_variant,
                full_featured_code_block: self.full_featured_code_block,
                wrap_code: self.wrap_code,
                scroll_wide: self.scroll_wide,
                animated: self.animated,
                streaming_motion: self.streaming_motion,
                reveal: self.reveal,
                reveal_unit: self.reveal_unit,
                selectable: self.selectable,
                copy_source: self.copy_source,
                enable_latex: self.enable_latex,
                enable_mermaid: self.enable_mermaid,
                enable_alerts: self.enable_alerts,
                enable_details: self.enable_details,
                enable_footnotes: self.enable_footnotes,
                enable_image_preview: self.enable_image_preview,
                enable_link_icons: self.enable_link_icons,
                math_scale: self.math_scale,
                max_width: self.max_width,
                mermaid_theme: self.mermaid_theme,
                mermaid_variant,
                dialect: self.dialect,
                highlighter: self.highlighter,
                search_highlight: self.search_highlight,
                citations: self.citations,
                image_resolver: self.image_resolver,
                interactive_tasks: self.interactive_tasks,
                on_link: self.on_link,
                on_task: self.on_task,
                on_copy_code: self.on_copy_code,
                on_citation_click: self.on_citation_click,
                on_image_preview_change: self.on_image_preview_change,
                custom_render: self.custom_render,
                components: self.components,
                parts: self.parts,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_typography_metrics_match_defaults() {
        let def = MarkdownTypography::for_variant(MarkdownVariant::Default);
        assert_eq!(def.font_size, 16.0);
        assert_eq!(def.line_height, 1.8);
        assert_eq!(def.header_multiple, 1.0);
        assert_eq!(def.margin_multiple, 2.0);

        let chat = MarkdownTypography::for_variant(MarkdownVariant::Chat);
        assert_eq!(chat.font_size, 14.0);
        assert_eq!(chat.line_height, 1.6);
        assert_eq!(chat.header_multiple, 0.25);
        assert_eq!(chat.margin_multiple, 1.0);
    }

    #[test]
    fn decodes_base64_and_percent_encoded_data_image_uris() {
        let svg_uri =
            "data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%224%22%20height%3D%224%22%2F%3E";
        let (mime, bytes) = lightbox::decode_data_image_uri(svg_uri).expect("percent-decoded svg");
        assert_eq!(mime, "image/svg+xml");
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(text.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));

        let b64_uri = "data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iOCIgaGVpZ2h0PSI4Ii8+";
        let (mime2, bytes2) = lightbox::decode_data_image_uri(b64_uri).expect("base64 svg");
        assert_eq!(mime2, "image/svg+xml");
        assert_eq!(
            std::str::from_utf8(&bytes2).unwrap(),
            "<svg width=\"8\" height=\"8\"/>"
        );

        assert!(lightbox::decode_data_image_uri("data:text/plain;base64,SGVsbG8=").is_none());
    }

    #[test]
    fn markdown_with_mermaid_and_data_uri_renders_without_scope_revision_loop() {
        use antd_primitives::app_root::AntApp;
        use antd_primitives::context::UiCtx;
        use antd_primitives::store::WidgetStore;
        use antd_tokens::locale::AntLocale;
        use rune::{Cx, Env, Runtime};

        struct S {
            store: WidgetStore,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let ant = AntTheme::light();
            antd_primitives::app_root::configure_cx(cx, &ant);
            let ui = UiCtx::new(
                ant,
                AntLocale::zh_cn(),
                s.store.clone(),
                std::rc::Rc::new(antd_primitives::host::HeadlessHost::new()),
            );
            let src = r#"### Pipeline

```rust
fn run() -> bool { true }
```

```mermaid
flowchart LR
  A[Input] --> B[Output]
```

> [!NOTE]
> Stable render path.

![Badge](data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%2216%22%20height%3D%2216%22%2F%3E)
"#;
            let body = Markdown::new("md-stab", src)
                .variant(MarkdownVariant::Chat)
                .full_featured_code_block(true)
                .build(&ui);
            AntApp::new(body).build(&ui)
        }

        let store = WidgetStore::new();
        let mut rt = Runtime::new(S { store: store.clone() }, view, (960.0, 720.0), Env::new(false, 1.0));
        rt.frame(0.0);
        // Allow initial `on_layout_any` width measurement to settle once.
        rt.frame(0.016);
        let rev_settled = store.scope_revision("");
        for _ in 0..5 {
            rt.frame(0.016);
        }
        let rev_after_idle = store.scope_revision("");
        assert_eq!(
            rev_settled, rev_after_idle,
            "static Markdown with Mermaid/code/data-URI must not churn scope_revision after initial layout"
        );
        assert!(rt.duplicate_keys().is_empty());
    }

    #[test]
    fn markdown_tick_wakes_once_when_mermaid_coordinator_generation_advances() {
        use antd_primitives::store::WidgetStore;
        use rune::{App, AppSpec, Cx, Env, el};

        struct S {
            store: WidgetStore,
            tick_results: Vec<bool>,
        }
        fn init() -> S {
            S {
                store: WidgetStore::new(),
                tick_results: Vec::new(),
            }
        }
        fn view(_: &S, _cx: &mut Cx<S>) -> El {
            el().key("root")
        }
        let app = App::new(AppSpec {
            poll: Some(|st: &mut S, _now, tx| {
                let changed = Markdown::tick(&st.store, tx);
                st.tick_results.push(changed);
                changed
            }),
            ..AppSpec::new("md-tick-test", (200.0, 100.0), init, view)
        });
        let mut rt = app.headless_runtime((200.0, 100.0), Env::new(false, 1.0));
        rt.frame(0.0);
        // Initialize coordinator handle, enqueue a job, then clear it via reset_web_queue
        // so generation bumps 0 -> 1 only when active/pending work actually existed.
        let store = rt.state.store.clone();
        crate::mermaid::set_web_coordinator_waker(&store, std::sync::Arc::new(|| {}));
        crate::mermaid::reset_mermaid_web_queue(&store);
        assert_eq!(crate::mermaid::mermaid_web_ready_generation(&store).1, 0);
        let style = rune_mermaid::DiagramStyle::neutral(false);
        let owner = crate::mermaid::web_queue_test_owner("doc", "diag");
        let job = crate::mermaid::web_queue_test_job("flowchart LR\n A-->B", &style);
        crate::mermaid::web_queue_test_acquire(&store, owner, job);
        crate::mermaid::reset_mermaid_web_queue(&store);
        assert_eq!(crate::mermaid::mermaid_web_ready_generation(&store).1, 1);

        let before = rt.state.tick_results.len();
        rt.frame(0.016);
        rt.frame(0.016);
        let slice = &rt.state.tick_results[before..];
        assert!(
            slice.len() >= 2 && slice[0] && !slice[1],
            "Markdown::tick must wake once on generation bump then settle false, got {slice:?}"
        );
    }

    #[test]
    fn markdown_embedded_mermaid_blocks_use_distinct_owners_and_serialize_via_web_queue() {
        use antd_primitives::store::WidgetStore;

        let store = WidgetStore::new();
        let style = rune_mermaid::DiagramStyle::neutral(false);
        let o_flow = crate::mermaid::web_queue_test_owner(
            "doc/desktop-markdown/demo/dmd-streaming/dmd-streaming-view/seg-0/mmd-0",
            "dmd-streaming-view/seg-0/mmd-0",
        );
        let o_seq = crate::mermaid::web_queue_test_owner(
            "doc/desktop-markdown/demo/dmd-code-mermaid/dmd-code-mermaid-view/seg-0/mmd-0",
            "dmd-code-mermaid-view/seg-0/mmd-0",
        );
        assert_ne!(o_flow, o_seq);

        let k_flow = crate::mermaid::web_queue_test_job(
            "flowchart LR\n  P[Prompt] --> G[GPU Frame]",
            &style,
        );
        let k_seq = crate::mermaid::web_queue_test_job(
            "sequenceDiagram\n  User->>Agent: Render Markdown",
            &style,
        );
        crate::mermaid::web_queue_test_acquire(&store, o_flow.clone(), k_flow.clone());
        crate::mermaid::web_queue_test_acquire(&store, o_seq.clone(), k_seq);

        let (active, pending, primary) = crate::mermaid::web_queue_test_state(&store);
        assert_eq!(active, Some(k_flow));
        assert_eq!(pending, 1);
        assert_eq!(primary, Some(o_flow));
    }

    #[test]
    fn markdown_vector_architecture_badge_resolves_and_opens_lightbox() {
        use antd_primitives::app_root::AntApp;
        use antd_primitives::context::UiCtx;
        use antd_primitives::store::WidgetStore;
        use antd_tokens::locale::AntLocale;
        use rune::{Cx, Env, Key, KeyEvent, Runtime};

        const BADGE_MD: &str = r#"![Vector Architecture Badge](data:image/svg+xml,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%20width%3D%22420%22%20height%3D%22132%22%20viewBox%3D%220%200%20420%20132%22%3E%3Cdefs%3E%3ClinearGradient%20id%3D%22g%22%20x1%3D%220%22%20y1%3D%220%22%20x2%3D%221%22%20y2%3D%221%22%3E%3Cstop%20offset%3D%220%25%22%20stop-color%3D%22%231677ff%22%2F%3E%3Cstop%20offset%3D%22100%25%22%20stop-color%3D%22%23722ed1%22%2F%3E%3C%2FlinearGradient%3E%3C%2Fdefs%3E%3Crect%20width%3D%22420%22%20height%3D%22132%22%20rx%3D%2214%22%20fill%3D%22url(%23g)%22%2F%3E%3Crect%20x%3D%2222%22%20y%3D%2222%22%20width%3D%22376%22%20height%3D%2288%22%20rx%3D%2210%22%20fill%3D%22rgba(255%2C255%2C255%2C0.14)%22%20stroke%3D%22rgba(255%2C255%2C255%2C0.32)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2242%22%20width%3D%22140%22%20height%3D%2212%22%20rx%3D%226%22%20fill%3D%22rgba(255%2C255%2C255%2C0.92)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2264%22%20width%3D%22210%22%20height%3D%228%22%20rx%3D%224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.62)%22%2F%3E%3Crect%20x%3D%2244%22%20y%3D%2280%22%20width%3D%22170%22%20height%3D%228%22%20rx%3D%224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.42)%22%2F%3E%3Ccircle%20cx%3D%22340%22%20cy%3D%2266%22%20r%3D%2224%22%20fill%3D%22rgba(255%2C255%2C255%2C0.20)%22%20stroke%3D%22rgba(255%2C255%2C255%2C0.65)%22%20stroke-width%3D%222%22%2F%3E%3Ccircle%20cx%3D%22337%22%20cy%3D%2263%22%20r%3D%228%22%20fill%3D%22none%22%20stroke%3D%22%23ffffff%22%20stroke-width%3D%222.5%22%2F%3E%3Cline%20x1%3D%22343%22%20y1%3D%2269%22%20x2%3D%22350%22%20y2%3D%2276%22%20stroke%3D%22%23ffffff%22%20stroke-width%3D%222.5%22%20stroke-linecap%3D%22round%22%2F%3E%3C%2Fsvg%3E)"#;

        struct S {
            store: WidgetStore,
        }
        fn view(s: &S, cx: &mut Cx<S>) -> El {
            let ant = AntTheme::light();
            antd_primitives::app_root::configure_cx(cx, &ant);
            let ui = UiCtx::new(
                ant,
                AntLocale::zh_cn(),
                s.store.clone(),
                std::rc::Rc::new(antd_primitives::host::HeadlessHost::new()),
            );
            let body = Markdown::new("md-badge", BADGE_MD)
                .variant(MarkdownVariant::Chat)
                .enable_image_preview(true)
                .build(&ui);
            AntApp::new(body).build(&ui)
        }

        let store = WidgetStore::new();
        let mut rt = Runtime::new(
            S { store: store.clone() },
            view,
            (640.0, 360.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.016);

        // Must render the framed preview button (only emitted when `Image` is ready with no error),
        // never the broken-image fallback row (`text("Vector Architecture Badge")`).
        let els = rt.elements();
        let img_btn = els
            .iter()
            .find(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("md-badge/img-"))
            })
            .expect("Vector Architecture Badge must render ready image frame, not broken fallback");
        assert!(
            img_btn.rect[2] >= 400.0 && img_btn.rect[3] >= 120.0,
            "expected full 420x132 badge rect, got {:?}",
            img_btn.rect
        );
        assert!(
            !els.iter()
                .any(|e| e.text.as_deref() == Some("Vector Architecture Badge")),
            "broken-image alt text must not be shown when SVG data URI decodes cleanly"
        );

        let (bx, by) = (
            img_btn.rect[0] + img_btn.rect[2] * 0.5,
            img_btn.rect[1] + img_btn.rect[3] * 0.5,
        );
        rt.pointer_down(bx, by);
        rt.pointer_up(bx, by);
        rt.frame(0.016);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("md-badge/lightbox")),
            "clicking badge must open lightbox modal"
        );

        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(0.016);
        rt.frame(0.30);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some("md-badge/lightbox")),
            "Escape must close lightbox cleanly"
        );
    }

    #[test]
    fn markdown_tick_wakes_once_when_media_generation_advances() {
        use antd_primitives::store::WidgetStore;
        use rune::{App, AppSpec, Cx, Env, el};

        struct S {
            store: WidgetStore,
            tick_results: Vec<bool>,
        }
        fn init() -> S {
            S {
                store: WidgetStore::new(),
                tick_results: Vec::new(),
            }
        }
        fn view(_: &S, _cx: &mut Cx<S>) -> El {
            el().key("root")
        }
        let app = App::new(AppSpec {
            poll: Some(|st: &mut S, _now, tx| {
                let changed = Markdown::tick(&st.store, tx);
                st.tick_results.push(changed);
                changed
            }),
            ..AppSpec::new("md-media-tick-test", (200.0, 100.0), init, view)
        });
        let mut rt = app.headless_runtime((200.0, 100.0), Env::new(false, 1.0));
        rt.frame(0.0);

        let store = rt.state.store.clone();
        Markdown::attach_waker(&store, std::sync::Arc::new(|| {}));
        let (_, media_gen) = render::media_waker_handle(&store).expect("media waker installed");
        media_gen.fetch_add(1, std::sync::atomic::Ordering::Release);

        let before = rt.state.tick_results.len();
        rt.frame(0.016);
        rt.frame(0.016);
        let slice = &rt.state.tick_results[before..];
        assert!(
            slice.len() >= 2 && slice[0] && !slice[1],
            "Markdown::tick must wake once when media_gen advances then settle false, got {slice:?}"
        );
    }
}
