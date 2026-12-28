//! Universal collapsible block chrome ([`BlockChrome`]) shared across Markdown code fences,
//! diffs, disabled Mermaid fallbacks, custom fenced sub-renderers, and custom block tags.
//!
//! Unified collapsible `Highlighter/FullFeatured` and `Mermaid/FullFeatured` surface math:
//! - `Filled` (default): opaque `color_fill_quaternary` surface over `color_bg_container`, no
//!   outer border, subtle hairline divider between header and body when expanded.
//! - `Outlined`: opaque `color_bg_container` surface with a single `1px color_border_secondary`
//!   frame (zero double borders inside `rune-kit-core` cards).
//! - `Borderless`: transparent root with `0px` horizontal header padding and no divider.
//! - Zero-timer copy feedback reset on pointer leave (`on_hover_change_any` + `tx.live_only()`),
//!   preserving strict 0-FPS static idle.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use antd_tokens::alpha_over;
use antd_tokens::theme::AntTheme;
use antd_tokens::types::hex;
use rune::{
    Anim, Color, Cursor, Curve, Easing, El, Shadow, StateAccess, Tx, TxHandler, col, el, row, text,
};

use crate::mermaid::MermaidVariant;

/// Visual container style variant shared by [`BlockChrome`], [`super::Markdown`], and
/// [`crate::mermaid::Mermaid`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlockVariant {
    #[default]
    Filled,
    Outlined,
    Borderless,
}

impl From<MermaidVariant> for BlockVariant {
    fn from(v: MermaidVariant) -> Self {
        match v {
            MermaidVariant::Filled => Self::Filled,
            MermaidVariant::Outlined => Self::Outlined,
            MermaidVariant::Borderless => Self::Borderless,
        }
    }
}

impl From<BlockVariant> for MermaidVariant {
    fn from(v: BlockVariant) -> Self {
        match v {
            BlockVariant::Filled => Self::Filled,
            BlockVariant::Outlined => Self::Outlined,
            BlockVariant::Borderless => Self::Borderless,
        }
    }
}

/// Semantic sub-parts exposed by [`BlockChrome`] for [`PartModifiers`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockChromePart {
    Root,
    Header,
    Title,
    Actions,
    LanguageTag,
    Body,
}

/// Context passed into [`BlockChrome::actions_render`] and
/// [`super::MarkdownComponents::code_actions_render`].
pub struct BlockActionCtx<'a> {
    pub key: &'a str,
    pub copy_text: Option<&'a str>,
    pub is_copied: bool,
    pub expanded: bool,
    pub full_featured: bool,
    pub default_actions: El,
    pub on_copy: Option<TxHandler>,
    pub on_toggle_expand: Option<TxHandler>,
}

/// Context passed into [`BlockChrome::body_render`] and
/// [`super::MarkdownComponents::code_body_render`].
pub struct BlockBodyCtx<'a> {
    pub key: &'a str,
    pub expanded: bool,
    pub full_featured: bool,
    pub default_body: El,
}

pub type BlockActionsRenderFn = Rc<dyn Fn(&BlockActionCtx<'_>, &UiCtx) -> El>;
pub type BlockBodyRenderFn = Rc<dyn Fn(&BlockBodyCtx<'_>, &UiCtx) -> El>;
pub type BlockCopyFn = Rc<dyn Fn(StateAccess<'_>, &str, &mut Tx)>;
pub type BlockExpandChangeFn = Rc<dyn Fn(StateAccess<'_>, bool, &mut Tx)>;

#[derive(Clone, Debug, Default)]
struct BlockChromeUiState {
    expanded: Option<bool>,
    copied_hash: Option<u64>,
}

pub(crate) fn hash_text(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn ensure_opaque(color: Color, fallback: Color) -> Color {
    if color.a >= 0.999 {
        color
    } else {
        let comp = alpha_over(color, fallback);
        Color { a: 1.0, ..comp }
    }
}

/// Resolves `(outer_fill, opaque_code_fill, border_color)` for `variant`.
///
/// `opaque_code_fill` always carries exact composited light/dark surface RGB so `rune-kit-core`'s
/// `diff()` (`Color { a: 1.0, ..s.code_block_fill }`) never turns translucent `color_fill_*`
/// into solid `#000000` (light mode) or `#FFFFFF` (dark mode).
pub(crate) fn resolve_block_surfaces(ant: &AntTheme, variant: BlockVariant) -> (Color, Color, Color) {
    let base_container = ensure_opaque(
        ant.color_bg_container,
        if ant.dark { hex(0x141414) } else { Color::WHITE },
    );
    let opaque_filled = ensure_opaque(ant.color_fill_quaternary, base_container);
    match variant {
        BlockVariant::Filled => (opaque_filled, opaque_filled, ant.color_border_secondary),
        BlockVariant::Outlined => (base_container, base_container, ant.color_border_secondary),
        BlockVariant::Borderless => (
            Color::TRANSPARENT,
            Color {
                a: 0.0,
                ..base_container
            },
            ant.color_border_secondary,
        ),
    }
}

/// Returns a canonical human-readable display name for common fenced code languages.
pub fn pretty_language_name(lang: &str) -> Option<&'static str> {
    match lang.trim().to_ascii_lowercase().as_str() {
        "rs" | "rust" => Some("Rust"),
        "ts" | "typescript" => Some("TypeScript"),
        "tsx" => Some("TSX"),
        "js" | "javascript" => Some("JavaScript"),
        "jsx" => Some("JSX"),
        "py" | "python" => Some("Python"),
        "sh" | "bash" | "zsh" | "shell" | "console" | "terminal" => Some("Shell"),
        "ps1" | "powershell" => Some("PowerShell"),
        "json" | "jsonc" => Some("JSON"),
        "toml" => Some("TOML"),
        "yaml" | "yml" => Some("YAML"),
        "sql" => Some("SQL"),
        "html" | "htm" => Some("HTML"),
        "css" | "scss" | "less" => Some("CSS"),
        "wgsl" => Some("WGSL"),
        "glsl" => Some("GLSL"),
        "c" => Some("C"),
        "cpp" | "cc" | "cxx" | "c++" => Some("C++"),
        "go" | "golang" => Some("Go"),
        "java" => Some("Java"),
        "kotlin" | "kt" => Some("Kotlin"),
        "swift" => Some("Swift"),
        "md" | "markdown" => Some("Markdown"),
        "xml" | "svg" => Some("XML"),
        "diff" | "patch" => Some("Diff"),
        "mermaid" | "mmd" => Some("Mermaid"),
        "math" | "latex" | "tex" => Some("LaTeX"),
        "text" | "txt" | "plain" | "plaintext" | "" => Some("Plain Text"),
        _ => None,
    }
}

/// Formats a header title for a block: prefers non-empty `explicit_title` (e.g., fence
/// `title="src/lib.rs"`), otherwise uses [`pretty_language_name`] or capitalizes `lang`.
pub fn format_block_title(lang: &str, explicit_title: Option<&str>) -> String {
    if let Some(title) = explicit_title.map(str::trim).filter(|t| !t.is_empty()) {
        return title.to_owned();
    }
    if let Some(pretty) = pretty_language_name(lang) {
        return pretty.to_owned();
    }
    let trimmed = lang.trim();
    if trimmed.is_empty() {
        return "Plain Text".to_owned();
    }
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Plain Text".to_owned(),
    }
}

/// Shared `26×26` keyboard-focus-only icon action button used inside [`BlockChrome`] headers,
/// floating hover toolbars, and custom `actions_render` hooks.
pub fn block_icon_button(
    cx: &UiCtx,
    key: impl Into<String>,
    label: impl Into<String>,
    icon: impl Into<IconSource>,
    tint: Option<Color>,
    on_press: TxHandler,
) -> El {
    let ant = cx.theme();
    let fg = tint.unwrap_or(ant.color_text_secondary);
    let hover_bg = if ant.dark {
        Color::WHITE.alpha(0.10)
    } else {
        ant.color_fill_secondary
    };
    el().key(key.into())
        .role("button")
        .label(label.into())
        .size(26.0, 26.0)
        .radius(ant.border_radius_sm)
        .center()
        .hover_group_pointer()
        .hover_fill(hover_bg)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(on_press)
        .child(AntIcon::new(icon.into()).size(13.0).color(fg).build(cx))
}

/// Universal collapsible card container for Markdown blocks and custom sub-renderers.
pub struct BlockChrome {
    key: String,
    title: String,
    variant: BlockVariant,
    full_featured: bool,
    collapsible: Option<bool>,
    default_expand: bool,
    expanded: Option<bool>,
    icon: Option<IconSource>,
    show_icon: bool,
    icon_color: Option<Color>,
    language_badge: Option<String>,
    show_language: bool,
    shadow: bool,
    copy_text: Option<String>,
    copyable: bool,
    extra_actions: Vec<El>,
    actions_render: Option<BlockActionsRenderFn>,
    body: Option<El>,
    body_render: Option<BlockBodyRenderFn>,
    on_copy: Option<BlockCopyFn>,
    on_expand_change: Option<BlockExpandChangeFn>,
    parts: PartModifiers<BlockChromePart>,
}

impl BlockChrome {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            variant: BlockVariant::Filled,
            full_featured: true,
            collapsible: None,
            default_expand: true,
            expanded: None,
            icon: None,
            show_icon: true,
            icon_color: None,
            language_badge: None,
            show_language: true,
            shadow: false,
            copy_text: None,
            copyable: true,
            extra_actions: Vec::new(),
            actions_render: None,
            body: None,
            body_render: None,
            on_copy: None,
            on_expand_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn variant(mut self, variant: BlockVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn full_featured(mut self, enabled: bool) -> Self {
        self.full_featured = enabled;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = Some(collapsible);
        self
    }

    pub fn default_expand(mut self, expanded: bool) -> Self {
        self.default_expand = expanded;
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
        self.on_expand_change = Some(Rc::new(move |sa, next, tx| {
            f(sa.downcast::<S>(), next, tx)
        }));
        self
    }

    pub fn on_expand_change_any(mut self, f: BlockExpandChangeFn) -> Self {
        self.on_expand_change = Some(f);
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self.show_icon = true;
        self
    }

    pub fn show_icon(mut self, show: bool) -> Self {
        self.show_icon = show;
        self
    }

    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub fn language_badge(mut self, badge: impl Into<String>) -> Self {
        self.language_badge = Some(badge.into());
        self
    }

    pub fn show_language(mut self, show: bool) -> Self {
        self.show_language = show;
        self
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn copy_text(mut self, content: impl Into<String>) -> Self {
        self.copy_text = Some(content.into());
        self
    }

    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    pub fn on_copy<S: 'static>(mut self, f: impl Fn(&mut S, &str, &mut Tx) + 'static) -> Self {
        self.on_copy = Some(Rc::new(move |sa, content, tx| {
            f(sa.downcast::<S>(), content, tx)
        }));
        self
    }

    pub fn on_copy_any(mut self, f: BlockCopyFn) -> Self {
        self.on_copy = Some(f);
        self
    }

    pub fn extra_action(mut self, action: El) -> Self {
        self.extra_actions.push(action);
        self
    }

    pub fn actions_render(
        mut self,
        f: impl Fn(&BlockActionCtx<'_>, &UiCtx) -> El + 'static,
    ) -> Self {
        self.actions_render = Some(Rc::new(f));
        self
    }

    pub fn actions_render_rc(mut self, f: BlockActionsRenderFn) -> Self {
        self.actions_render = Some(f);
        self
    }

    pub fn body(mut self, body: El) -> Self {
        self.body = Some(body);
        self
    }

    pub fn body_render(mut self, f: impl Fn(&BlockBodyCtx<'_>, &UiCtx) -> El + 'static) -> Self {
        self.body_render = Some(Rc::new(f));
        self
    }

    pub fn body_render_rc(mut self, f: BlockBodyRenderFn) -> Self {
        self.body_render = Some(f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<BlockChromePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: BlockChromePart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let ant = cx.theme();
        let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
        let store = cx.store();
        let scope = cx.scope().to_owned();

        let (outer_fill, _, border_color) = resolve_block_surfaces(ant, self.variant);
        let radius = if self.variant == BlockVariant::Borderless {
            0.0
        } else {
            ant.border_radius_lg
        };
        let collapsible = self.collapsible.unwrap_or(self.full_featured);

        let mut ui_state = store
            .get::<BlockChromeUiState>(&scope, &self.key)
            .unwrap_or_default();
        let copy_hash = self.copy_text.as_deref().map(hash_text);
        if ui_state
            .copied_hash
            .is_some_and(|h| Some(h) != copy_hash)
        {
            ui_state.copied_hash = None;
            store.update(&scope, &self.key, BlockChromeUiState::default, |s| {
                s.copied_hash = None;
            });
        }

        let expanded = self
            .expanded
            .unwrap_or_else(|| ui_state.expanded.unwrap_or(self.default_expand));
        let is_copied = copy_hash.is_some() && ui_state.copied_hash == copy_hash;

        let copy_handler = if self.copyable
            && let (Some(content), Some(ch)) = (self.copy_text.clone(), copy_hash)
        {
            let host = cx.host().clone();
            let st = store.clone();
            let sc = scope.clone();
            let k = self.key.clone();
            let cb = self.on_copy.clone();
            Some(TxHandler::from_erased(move |sa, tx| {
                let _ = host.request_write_clipboard(&content, tx);
                st.update(&sc, &k, BlockChromeUiState::default, |s| {
                    s.copied_hash = Some(ch);
                });
                if let Some(f) = &cb {
                    f(sa, &content, tx);
                }
            }))
        } else {
            None
        };

        let toggle_expand_h = if collapsible {
            let st = store.clone();
            let sc = scope.clone();
            let k = self.key.clone();
            let cb = self.on_expand_change.clone();
            let next_exp = !expanded;
            let controlled = self.expanded.is_some();
            Some(TxHandler::from_erased(move |sa, tx| {
                if !controlled {
                    st.update(&sc, &k, BlockChromeUiState::default, |s| {
                        s.expanded = Some(next_exp);
                    });
                }
                if let Some(f) = &cb {
                    f(sa, next_exp, tx);
                }
            }))
        } else {
            None
        };

        let mut default_actions = row().gap(2.0).center_y();
        let mut action_count = 0usize;
        for act in self.extra_actions {
            default_actions = default_actions.child(act);
            action_count += 1;
        }
        if let Some(ch) = copy_handler.clone() {
            let copy_btn = block_icon_button(
                cx,
                format!("{}/copy", self.key),
                if is_copied {
                    loc.copied.clone()
                } else {
                    loc.copy_code.clone()
                },
                if is_copied {
                    &core_icons::CHECK
                } else {
                    &core_icons::COPY
                },
                is_copied.then_some(ant.success.base),
                ch,
            );
            default_actions = default_actions.child(copy_btn);
            action_count += 1;
        }

        let has_custom_actions = self.actions_render.is_some();
        let actions_el = if let Some(render_actions) = &self.actions_render {
            let actx = BlockActionCtx {
                key: &self.key,
                copy_text: self.copy_text.as_deref(),
                is_copied,
                expanded,
                full_featured: self.full_featured,
                default_actions,
                on_copy: copy_handler,
                on_toggle_expand: toggle_expand_h.clone(),
            };
            render_actions(&actx, cx)
        } else {
            default_actions
        };
        let actions_el = self
            .parts
            .apply_part(BlockChromePart::Actions, actions_el, ant);

        let raw_body = self
            .body
            .unwrap_or_else(|| el().key(format!("{}/empty-body", self.key)));
        let rendered_body = if let Some(render_body) = &self.body_render {
            let bctx = BlockBodyCtx {
                key: &self.key,
                expanded,
                full_featured: self.full_featured,
                default_body: raw_body,
            };
            render_body(&bctx, cx)
        } else {
            raw_body
        };

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .radius(radius)
            .clip_rounded(radius)
            .hover_group_pointer();

        match self.variant {
            BlockVariant::Filled => {
                root = root.fill(outer_fill);
            }
            BlockVariant::Outlined => {
                root = root.fill(outer_fill).border(1.0, border_color);
            }
            BlockVariant::Borderless => {}
        }
        if self.shadow && self.variant != BlockVariant::Borderless {
            root = root.box_shadow(Shadow {
                y: 2.0,
                blur: 8.0,
                color: Color::BLACK.alpha(if ant.dark { 0.34 } else { 0.08 }),
                ..Shadow::default()
            });
        }

        // Clear copied checkmark on pointer leave (zero timers, 0-FPS idle).
        if is_copied {
            let st = store.clone();
            let sc = scope;
            let k = self.key.clone();
            root = root.on_hover_change_any(move |entered, tx| {
                if !entered {
                    st.update(&sc, &k, BlockChromeUiState::default, |s| {
                        s.copied_hash = None;
                    });
                } else {
                    tx.live_only();
                }
            });
        }

        if self.full_featured {
            let icon_tint = self.icon_color.unwrap_or(ant.color_text_secondary);
            let icon_src = self.icon.unwrap_or_else(|| (&core_icons::CODE).into());
            let mut title_inner = row()
                .grow(1.0)
                .min_w(0.0)
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .center_y();
            if self.show_icon {
                title_inner = title_inner.child(
                    AntIcon::new(icon_src)
                        .size(15.0)
                        .color(icon_tint)
                        .build(cx),
                );
            }
            title_inner = title_inner.child(
                text(self.title)
                    .font(ant.font_sm())
                    .color(ant.color_text)
                    .truncate()
                    .shrink_by(1.0),
            );
            let title_area = if let Some(th) = toggle_expand_h.clone() {
                title_inner
                    .key(format!("{}/header-toggle", self.key))
                    .role("button")
                    .label(if expanded {
                        loc.collapse_code.clone()
                    } else {
                        loc.expand_code.clone()
                    })
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(th)
            } else {
                title_inner.key(format!("{}/title", self.key))
            };
            let title_area = self
                .parts
                .apply_part(BlockChromePart::Title, title_area, ant);

            let mut right_cluster = row()
                .key(format!("{}/header-actions", self.key))
                .gap(4.0)
                .center_y()
                .child(actions_el);
            if let Some(th) = toggle_expand_h {
                let expand_btn = block_icon_button(
                    cx,
                    format!("{}/expand-toggle", self.key),
                    if expanded {
                        loc.collapse_code.clone()
                    } else {
                        loc.expand_code.clone()
                    },
                    if expanded {
                        &core_icons::DOWN
                    } else {
                        &core_icons::RIGHT
                    },
                    None,
                    th,
                );
                right_cluster = right_cluster.child(expand_btn);
            }

            let header = row()
                .key(format!("{}/header", self.key))
                .w_full()
                .min_w(0.0)
                .px(if self.variant == BlockVariant::Borderless {
                    0.0
                } else {
                    6.0
                })
                .py(4.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .child(title_area)
                .child(right_cluster);
            let header = self
                .parts
                .apply_part(BlockChromePart::Header, header, ant);
            root = root.child(header);

            if expanded {
                let mut body = col()
                    .key(format!("{}/body", self.key))
                    .w_full()
                    .min_w(0.0);
                if self.variant != BlockVariant::Borderless {
                    body = body.border_sides([1.0, 0.0, 0.0, 0.0], border_color.alpha(0.65));
                }
                body = body.child(rendered_body);
                root = root.child(self.parts.apply_part(BlockChromePart::Body, body, ant));
            }
        } else {
            let body = col()
                .key(format!("{}/body", self.key))
                .w_full()
                .min_w(0.0)
                .child(rendered_body);
            root = root.child(self.parts.apply_part(BlockChromePart::Body, body, ant));

            let fade = if ant.motion {
                Anim::from(Curve::tween(0.18, Easing::EASE_IN_OUT))
            } else {
                Anim::INSTANT
            };
            let badge_label = self
                .language_badge
                .unwrap_or(self.title)
                .trim()
                .to_ascii_lowercase();
            if self.show_language && !badge_label.is_empty() {
                let lang_bg = if ant.dark {
                    Color::WHITE.alpha(0.08)
                } else {
                    ant.color_fill_tertiary
                };
                let lang_tag = el()
                    .key(format!("{}/language", self.key))
                    .pin(None, Some(8.0), Some(8.0), None)
                    .px(8.0)
                    .h(22.0)
                    .radius(ant.border_radius_sm)
                    .fill(lang_bg)
                    .center()
                    .group_opacity(1.0, 0.0)
                    .group_motion(fade, fade)
                    .a11y_hidden()
                    .child(
                        text(badge_label)
                            .font(ant.font_sm())
                            .color(ant.color_text_tertiary),
                    );
                root = root.child(
                    self.parts
                        .apply_part(BlockChromePart::LanguageTag, lang_tag, ant),
                );
            }

            if action_count > 0 || has_custom_actions {
                let action_bg = if ant.dark {
                    Color::BLACK.alpha(0.45)
                } else {
                    ant.color_bg_container.alpha(0.92)
                };
                let floating_actions = row()
                    .key(format!("{}/actions", self.key))
                    .pin(None, Some(8.0), Some(8.0), None)
                    .px(4.0)
                    .py(2.0)
                    .gap(2.0)
                    .radius(ant.border_radius_sm)
                    .fill(action_bg)
                    .border(1.0, border_color.alpha(0.55))
                    .group_opacity(0.0, 1.0)
                    .group_motion(fade, fade)
                    .child(actions_el);
                root = root.child(floating_actions);
            }
        }

        self.parts.apply_root(root, ant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_names_and_explicit_title_precedence() {
        assert_eq!(pretty_language_name("rs"), Some("Rust"));
        assert_eq!(pretty_language_name("TS"), Some("TypeScript"));
        assert_eq!(pretty_language_name("diff"), Some("Diff"));
        assert_eq!(pretty_language_name("mermaid"), Some("Mermaid"));
        assert_eq!(pretty_language_name("customlang"), None);

        assert_eq!(format_block_title("rust", None), "Rust");
        assert_eq!(
            format_block_title("rust", Some("src/render_answer.rs")),
            "src/render_answer.rs"
        );
        assert_eq!(format_block_title("metric", None), "Metric");
        assert_eq!(format_block_title("", None), "Plain Text");
    }

    #[test]
    fn resolved_surfaces_keep_opaque_rgb_in_light_and_dark() {
        let light = AntTheme::light();
        let (outer_l, code_l, _) = resolve_block_surfaces(&light, BlockVariant::Filled);
        assert_eq!(outer_l.a, 1.0);
        assert_eq!(code_l.a, 1.0);
        assert!(code_l.r > 0.85, "light filled surface must not crush to black: {code_l:?}");

        let dark = AntTheme::dark();
        let (outer_d, code_d, _) = resolve_block_surfaces(&dark, BlockVariant::Filled);
        assert_eq!(outer_d.a, 1.0);
        assert_eq!(code_d.a, 1.0);
        assert!(code_d.r < 0.25, "dark filled surface must not turn white: {code_d:?}");

        let (bl_outer_d, bl_code_d, _) = resolve_block_surfaces(&dark, BlockVariant::Borderless);
        assert_eq!(bl_outer_d.a, 0.0);
        assert!(bl_code_d.r < 0.25, "borderless dark RGB base must stay dark for diff blend");
    }
}
