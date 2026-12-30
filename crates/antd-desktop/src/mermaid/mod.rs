//! Native Mermaid diagram viewer ([`Mermaid`] and [`SyntaxMermaid`]).
//!
//! Powered natively in pure Rust by `rune-mermaid` (17 diagram types, zero JS/WebView/network),
//! exposing all 16 built-in themes (`default` + 15 palettes), `Filled` / `Outlined` /
//! `Borderless` variants, `full_featured` collapsible chrome with source toggle & SVG export,
//! zero-flicker incremental streaming (`animated`), graceful `MermaidFallback`, and a zoomable /
//! pannable lightbox preview modal.

mod lightbox;
mod render;
mod themes;
mod web_queue;

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_tokens::theme::AntTheme;
use rune::{El, StateAccess, Tx, TxHandler};

pub use rune_mermaid::MermaidError;
pub use themes::{MermaidTheme, MermaidThemeMeta, mermaid_themes};
pub use web_queue::{
    mermaid_web_ready_generation, reset_web_queue as reset_mermaid_web_queue,
    tick_web_queue as tick_mermaid_web_queue,
};

pub(crate) fn set_web_coordinator_waker(
    store: &antd_primitives::store::WidgetStore,
    waker: rune::Waker,
) {
    web_queue::set_waker(store, waker);
}

#[cfg(test)]
pub(crate) fn web_queue_test_owner(scope: &str, key: &str) -> web_queue::MermaidOwnerKey {
    web_queue::MermaidOwnerKey::new(scope, key, false)
}

#[cfg(test)]
pub(crate) fn web_queue_test_job(
    src: &str,
    style: &rune_mermaid::DiagramStyle,
) -> web_queue::MermaidJobKey {
    web_queue::MermaidJobKey::new(
        src,
        style,
        rune_mermaid::Hover::Edges,
        rune::Color::WHITE,
        web_queue::MermaidJobKind::Card,
        1,
    )
}

#[cfg(test)]
pub(crate) fn web_queue_test_acquire(
    store: &antd_primitives::store::WidgetStore,
    owner: web_queue::MermaidOwnerKey,
    job: web_queue::MermaidJobKey,
) {
    let _ = web_queue::acquire(store, owner, job);
}

#[cfg(test)]
pub(crate) fn web_queue_test_state(
    store: &antd_primitives::store::WidgetStore,
) -> (
    Option<web_queue::MermaidJobKey>,
    usize,
    Option<web_queue::MermaidOwnerKey>,
) {
    web_queue::active_and_pending_for_test(store)
}

/// Visual container style variant for [`Mermaid`] and [`SyntaxMermaid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MermaidVariant {
    #[default]
    Filled,
    Outlined,
    Borderless,
}

/// Interactive hover highlighting mode on flowcharts, state, and class diagrams.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MermaidHover {
    Off,
    #[default]
    Edges,
    Neighbours,
}

/// Semantic sub-parts exposed by [`Mermaid`] and [`SyntaxMermaid`] for [`PartModifiers`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MermaidPart {
    Root,
    Header,
    Title,
    Actions,
    LanguageTag,
    Body,
    Diagram,
    Fallback,
    Lightbox,
    LightboxToolbar,
}

/// Context passed into [`Mermaid::actions_render`].
pub struct MermaidActionCtx {
    pub content: String,
    pub original_node: El,
    pub on_copy: Option<TxHandler>,
    pub on_preview: Option<TxHandler>,
    pub on_export_svg: Option<TxHandler>,
    pub svg: Option<String>,
}

/// Context passed into [`Mermaid::body_render`].
pub struct MermaidBodyCtx {
    pub content: String,
    pub original_node: El,
}

pub type MermaidActionsRenderFn = Rc<dyn Fn(&MermaidActionCtx, &UiCtx) -> El>;
pub type MermaidBodyRenderFn = Rc<dyn Fn(&MermaidBodyCtx, &UiCtx) -> El>;
pub type MermaidCopyFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type MermaidExportSvgFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type MermaidExpandChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;
pub type MermaidPreviewChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

/// Returns whether `src` parses as a Mermaid diagram type supported natively by `rune-mermaid`.
pub fn is_mermaid_supported(src: &str) -> bool {
    rune_mermaid::supported(src.trim())
}

/// Returns only complete newline-terminated lines from an actively streaming Mermaid source.
pub(crate) fn complete_streaming_prefix(src: &str) -> &str {
    render::complete_streaming_prefix(src)
}

/// Renders `src` to a self-contained framed-card SVG document using `theme` and `ant`.
pub fn render_mermaid_svg(
    src: &str,
    theme: MermaidTheme,
    ant: &AntTheme,
) -> Result<String, MermaidError> {
    let resolved = themes::resolve_mermaid_theme(
        theme,
        ant,
        MermaidVariant::Outlined,
        680.0,
        0.75,
        400,
        false,
    );
    rune_mermaid::try_render_svg(src.trim(), &resolved.style)
}

/// Renders `src` to a self-contained bare SVG document (without card frame or padding).
pub fn render_mermaid_svg_bare(
    src: &str,
    theme: MermaidTheme,
    ant: &AntTheme,
) -> Result<String, MermaidError> {
    let resolved = themes::resolve_mermaid_theme(
        theme,
        ant,
        MermaidVariant::Borderless,
        680.0,
        0.75,
        400,
        true,
    );
    rune_mermaid::try_render_svg_bare(src.trim(), &resolved.style)
}

/// Minimal bare Mermaid diagram canvas ([`SyntaxMermaid`]).
pub struct SyntaxMermaid {
    key: String,
    source: String,
    theme: MermaidTheme,
    variant: MermaidVariant,
    animated: bool,
    hover: MermaidHover,
    previewable: bool,
    max_width: Option<f32>,
    min_scale: f32,
    max_items: usize,
    on_copy: Option<MermaidCopyFn>,
    on_export_svg: Option<MermaidExportSvgFn>,
    on_preview_change: Option<MermaidPreviewChangeFn>,
    parts: PartModifiers<MermaidPart>,
}

impl SyntaxMermaid {
    pub fn new(key: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            source: source.into(),
            theme: MermaidTheme::Default,
            variant: MermaidVariant::Borderless,
            animated: false,
            hover: MermaidHover::Edges,
            previewable: true,
            max_width: None,
            min_scale: 0.75,
            max_items: 400,
            on_copy: None,
            on_export_svg: None,
            on_preview_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn theme(mut self, theme: MermaidTheme) -> Self {
        self.theme = theme;
        self
    }

    pub fn variant(mut self, variant: MermaidVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn hover(mut self, hover: MermaidHover) -> Self {
        self.hover = hover;
        self
    }

    pub fn previewable(mut self, previewable: bool) -> Self {
        self.previewable = previewable;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width.max(240.0));
        self
    }

    pub fn min_scale(mut self, scale: f32) -> Self {
        self.min_scale = scale.clamp(0.0, 1.0);
        self
    }

    pub fn max_items(mut self, limit: usize) -> Self {
        self.max_items = limit.clamp(1, 1500);
        self
    }

    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(move |sa, src, tx| f(sa.downcast::<S>(), src, tx)));
        self
    }

    pub fn on_export_svg<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_export_svg = Some(Rc::new(move |sa, svg, tx| f(sa.downcast::<S>(), svg, tx)));
        self
    }

    pub fn on_preview_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_preview_change = Some(Rc::new(move |sa, open, tx| {
            f(sa.downcast::<S>(), open, tx)
        }));
        self
    }

    pub fn on_preview_change_any(mut self, f: MermaidPreviewChangeFn) -> Self {
        self.on_preview_change = Some(f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<MermaidPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: MermaidPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn to_svg(&self, cx: &UiCtx) -> Result<String, MermaidError> {
        let resolved = themes::resolve_mermaid_theme(
            self.theme,
            cx.theme(),
            self.variant,
            self.max_width.unwrap_or(680.0),
            self.min_scale,
            self.max_items,
            false,
        );
        rune_mermaid::try_render_svg(self.source.trim(), &resolved.style)
    }

    pub fn to_svg_bare(&self, cx: &UiCtx) -> Result<String, MermaidError> {
        let resolved = themes::resolve_mermaid_theme(
            self.theme,
            cx.theme(),
            self.variant,
            self.max_width.unwrap_or(680.0),
            self.min_scale,
            self.max_items,
            true,
        );
        rune_mermaid::try_render_svg_bare(self.source.trim(), &resolved.style)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::render_mermaid(
            cx,
            render::MermaidRenderSpec {
                key: self.key,
                source: self.source,
                theme: self.theme,
                variant: self.variant,
                animated: self.animated,
                full_featured: false,
                copyable: false,
                exportable: false,
                previewable: self.previewable,
                show_code_toggle: false,
                show_language: false,
                language: "mermaid".into(),
                file_name: None,
                icon: None,
                shadow: false,
                default_expand: true,
                expanded: None,
                hover: self.hover,
                max_width: self.max_width,
                min_scale: self.min_scale,
                max_items: self.max_items,
                wrap_chrome: false,
                actions_render: None,
                body_render: None,
                on_copy: self.on_copy,
                on_export_svg: self.on_export_svg,
                on_expand_change: None,
                on_preview_change: self.on_preview_change,
                parts: self.parts,
            },
        )
    }
}

/// Full `<Mermaid />` component with hover actions, collapsible `full_featured`
/// header, streaming fence preservation, source toggle, SVG export, and interactive lightbox.
pub struct Mermaid {
    key: String,
    source: String,
    theme: MermaidTheme,
    variant: MermaidVariant,
    animated: bool,
    full_featured: bool,
    copyable: bool,
    exportable: bool,
    previewable: bool,
    show_code_toggle: bool,
    show_language: bool,
    language: String,
    file_name: Option<String>,
    icon: Option<IconSource>,
    shadow: bool,
    default_expand: bool,
    expanded: Option<bool>,
    hover: MermaidHover,
    max_width: Option<f32>,
    min_scale: f32,
    max_items: usize,
    actions_render: Option<MermaidActionsRenderFn>,
    body_render: Option<MermaidBodyRenderFn>,
    on_copy: Option<MermaidCopyFn>,
    on_export_svg: Option<MermaidExportSvgFn>,
    on_expand_change: Option<MermaidExpandChangeFn>,
    on_preview_change: Option<MermaidPreviewChangeFn>,
    parts: PartModifiers<MermaidPart>,
}

impl Mermaid {
    pub fn new(key: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            source: source.into(),
            theme: MermaidTheme::Default,
            variant: MermaidVariant::Filled,
            animated: false,
            full_featured: false,
            copyable: true,
            exportable: false,
            previewable: true,
            show_code_toggle: false,
            show_language: true,
            language: "mermaid".into(),
            file_name: None,
            icon: None,
            shadow: false,
            default_expand: true,
            expanded: None,
            hover: MermaidHover::Edges,
            max_width: None,
            min_scale: 0.75,
            max_items: 400,
            actions_render: None,
            body_render: None,
            on_copy: None,
            on_export_svg: None,
            on_expand_change: None,
            on_preview_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn theme(mut self, theme: MermaidTheme) -> Self {
        self.theme = theme;
        self
    }

    pub fn variant(mut self, variant: MermaidVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    pub fn full_featured(mut self, enabled: bool) -> Self {
        self.full_featured = enabled;
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn exportable(mut self, exportable: bool) -> Self {
        self.exportable = exportable;
        self
    }

    pub fn previewable(mut self, previewable: bool) -> Self {
        self.previewable = previewable;
        self
    }

    pub fn show_code_toggle(mut self, show: bool) -> Self {
        self.show_code_toggle = show;
        self
    }

    pub fn show_language(mut self, show: bool) -> Self {
        self.show_language = show;
        self
    }

    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = language.into();
        self
    }

    pub fn file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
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

    pub fn hover(mut self, hover: MermaidHover) -> Self {
        self.hover = hover;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = Some(width.max(240.0));
        self
    }

    pub fn min_scale(mut self, scale: f32) -> Self {
        self.min_scale = scale.clamp(0.0, 1.0);
        self
    }

    pub fn max_items(mut self, limit: usize) -> Self {
        self.max_items = limit.clamp(1, 1500);
        self
    }

    pub fn actions_render(mut self, f: impl Fn(&MermaidActionCtx, &UiCtx) -> El + 'static) -> Self {
        self.actions_render = Some(Rc::new(f));
        self
    }

    pub fn body_render(mut self, f: impl Fn(&MermaidBodyCtx, &UiCtx) -> El + 'static) -> Self {
        self.body_render = Some(Rc::new(f));
        self
    }

    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(move |sa, src, tx| f(sa.downcast::<S>(), src, tx)));
        self
    }

    pub fn on_copy_any(mut self, f: MermaidCopyFn) -> Self {
        self.on_copy = Some(f);
        self
    }

    pub fn on_export_svg<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &str, &mut Tx) + 'static,
    ) -> Self {
        self.on_export_svg = Some(Rc::new(move |sa, svg, tx| f(sa.downcast::<S>(), svg, tx)));
        self
    }

    pub fn on_export_svg_any(mut self, f: MermaidExportSvgFn) -> Self {
        self.on_export_svg = Some(f);
        self
    }

    pub fn on_expand_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_expand_change = Some(Rc::new(move |sa, exp, tx| f(sa.downcast::<S>(), exp, tx)));
        self
    }

    pub fn on_expand_change_any(mut self, f: MermaidExpandChangeFn) -> Self {
        self.on_expand_change = Some(f);
        self
    }

    pub fn on_preview_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, bool, &mut Tx) + 'static,
    ) -> Self {
        self.on_preview_change = Some(Rc::new(move |sa, open, tx| {
            f(sa.downcast::<S>(), open, tx)
        }));
        self
    }

    pub fn on_preview_change_any(mut self, f: MermaidPreviewChangeFn) -> Self {
        self.on_preview_change = Some(f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<MermaidPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: MermaidPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn to_svg(&self, cx: &UiCtx) -> Result<String, MermaidError> {
        let resolved = themes::resolve_mermaid_theme(
            self.theme,
            cx.theme(),
            self.variant,
            self.max_width.unwrap_or(680.0),
            self.min_scale,
            self.max_items,
            false,
        );
        rune_mermaid::try_render_svg(self.source.trim(), &resolved.style)
    }

    pub fn to_svg_bare(&self, cx: &UiCtx) -> Result<String, MermaidError> {
        let resolved = themes::resolve_mermaid_theme(
            self.theme,
            cx.theme(),
            self.variant,
            self.max_width.unwrap_or(680.0),
            self.min_scale,
            self.max_items,
            true,
        );
        rune_mermaid::try_render_svg_bare(self.source.trim(), &resolved.style)
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::render_mermaid(
            cx,
            render::MermaidRenderSpec {
                key: self.key,
                source: self.source,
                theme: self.theme,
                variant: self.variant,
                animated: self.animated,
                full_featured: self.full_featured,
                copyable: self.copyable,
                exportable: self.exportable,
                previewable: self.previewable,
                show_code_toggle: self.show_code_toggle,
                show_language: self.show_language,
                language: self.language,
                file_name: self.file_name,
                icon: self.icon,
                shadow: self.shadow,
                default_expand: self.default_expand,
                expanded: self.expanded,
                hover: self.hover,
                max_width: self.max_width,
                min_scale: self.min_scale,
                max_items: self.max_items,
                wrap_chrome: true,
                actions_render: self.actions_render,
                body_render: self.body_render,
                on_copy: self.on_copy,
                on_export_svg: self.on_export_svg,
                on_expand_change: self.on_expand_change,
                on_preview_change: self.on_preview_change,
                parts: self.parts,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_16_themes_roundtrip_and_keep_opaque_surface() {
        let list = mermaid_themes();
        assert_eq!(list.len(), 16);
        assert_eq!(list[0].theme, MermaidTheme::Default);
        assert_eq!(list[0].id, "default");
        assert!(list[0].background.is_none());

        for ant in [AntTheme::light(), AntTheme::dark()] {
            for meta in list {
                assert_eq!(MermaidTheme::from_id(meta.id), Some(meta.theme));
                for variant in [
                    MermaidVariant::Filled,
                    MermaidVariant::Outlined,
                    MermaidVariant::Borderless,
                ] {
                    let r = themes::resolve_mermaid_theme(
                        meta.theme,
                        &ant,
                        variant,
                        680.0,
                        0.75,
                        400,
                        false,
                    );
                    assert!(
                        (r.style.surface.a - 1.0).abs() < 1e-4,
                        "theme {} ({variant:?}) must keep opaque surface, got a={}",
                        meta.id,
                        r.style.surface.a
                    );
                }
            }
        }
    }

    #[test]
    fn supports_all_17_diagram_types_and_rejects_unsupported() {
        let samples = [
            "flowchart LR\n  A[Start] --> B[End]",
            "sequenceDiagram\n  Alice->>Bob: Hi",
            "stateDiagram-v2\n  [*] --> Idle",
            "classDiagram\n  Animal <|-- Duck",
            "erDiagram\n  USER ||--o{ ORDER : places",
            "gantt\n  dateFormat YYYY-MM-DD\n  section A\n  Task :a1, 2024-01-01, 3d",
            "pie title Pets\n  \"Dogs\" : 3\n  \"Cats\" : 2",
            "mindmap\n  root((Root))\n    Branch",
            "timeline\n  2024 : Launch",
            "journey\n  title Day\n  section Work\n    Code: 5: Me",
            "gitGraph\n  commit\n  branch dev\n  commit",
            "quadrantChart\n  x-axis Low --> High\n  y-axis Low --> High\n  A: [0.3, 0.7]",
            "xychart-beta\n  x-axis [a, b]\n  bar [10, 20]",
            "sankey-beta\n  A,B,10",
            "block-beta\n  columns 2\n  A B",
            "requirementDiagram\n  requirement req1 {\n    id: 1\n    text: ok\n  }",
            "C4Context\n  Person(u, \"User\")\n  System(s, \"App\")\n  Rel(u, s, \"Uses\")",
        ];
        let ant = AntTheme::light();
        for src in samples {
            assert!(is_mermaid_supported(src), "expected supported: {src}");
            let svg = render_mermaid_svg(src, MermaidTheme::Default, &ant)
                .unwrap_or_else(|e| panic!("failed for `{src}`: {e}"));
            assert!(svg.starts_with("<svg"), "invalid svg for `{src}`");
            let bare = render_mermaid_svg_bare(src, MermaidTheme::TokyoNight, &ant)
                .unwrap_or_else(|e| panic!("bare failed for `{src}`: {e}"));
            assert!(bare.starts_with("<svg"), "invalid bare svg for `{src}`");
        }
        assert!(!is_mermaid_supported("kanban\n  todo[Task]"));
        assert!(!is_mermaid_supported("architecture-beta\n  service db(database)[DB]"));
        assert!(matches!(
            render_mermaid_svg("", MermaidTheme::Default, &ant),
            Err(MermaidError::Empty)
        ));
    }

    #[test]
    fn complete_streaming_prefix_strips_incomplete_trailing_line() {
        assert_eq!(render::complete_streaming_prefix(""), "");
        assert_eq!(render::complete_streaming_prefix("flowchart TD"), "");
        assert_eq!(
            render::complete_streaming_prefix("flowchart TD\n  A[Start"),
            "flowchart TD"
        );
        assert_eq!(
            render::complete_streaming_prefix("flowchart TD\n  A --> B\n"),
            "flowchart TD\n  A --> B"
        );
        assert_eq!(
            render::complete_streaming_prefix("flowchart TD\n  A --> B\n  B --> C{"),
            "flowchart TD\n  A --> B"
        );
    }

    #[test]
    fn ui_state_defaults_zoom_to_one_and_fence_id_distinguishes_keys() {
        let st = render::MermaidUiState::default();
        assert!((st.zoom - 1.0).abs() < f32::EPSILON);
        assert_eq!(st.pan, [0.0, 0.0]);
        assert!(!st.was_streaming);
        assert!(st.settled_sig.is_none());

        let f_a = render::make_fence_id("scope-a", "mm-1");
        let f_b = render::make_fence_id("scope-a", "mm-2");
        let f_c = render::make_fence_id("scope-b", "mm-1");
        assert_ne!(f_a, f_b);
        assert_ne!(f_a, f_c);
        assert_ne!(f_b, f_c);
    }

    #[test]
    fn loading_placeholder_uses_status_role_not_error_alert() {
        use rune::{Cx, Env, Runtime};

        #[derive(Default)]
        struct S;
        fn view(_: &S, cx: &mut Cx<S>) -> El {
            let ant = AntTheme::light();
            let ui = UiCtx::standalone_with(&ant, &antd_tokens::locale::AntLocale::zh_cn());
            let resolved = themes::resolve_mermaid_theme(
                MermaidTheme::Default,
                &ant,
                MermaidVariant::Outlined,
                680.0,
                0.75,
                400,
                true,
            );
            let _ = cx;
            render::render_loading_placeholder(&ui, "mmd-cold", &resolved)
        }

        let mut rt = Runtime::new(S, view, (640.0, 240.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let a11y = rt.accessibility_json().to_string();
        assert!(a11y.contains("加载中"), "expected loading placeholder text, got {a11y}");
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("mmd-cold/loading")),
            "expected loading node key"
        );
        assert!(
            rt.elements()
                .iter()
                .all(|e| e.key.as_deref() != Some("mmd-cold/fallback")),
            "ModuleUnavailable placeholder must never render fallback error box"
        );
    }
}
