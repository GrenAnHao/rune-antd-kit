//! Shared rendering, streaming fence lifecycle, action handlers, and default/full-featured
//! chrome for [`super::Mermaid`] and [`super::SyntaxMermaid`].

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::host::{FileDialogOptions, FileFilter};
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::{IconSource, PartModifiers};
use rune::{
    Anim, Color, Cursor, Curve, Easing, El, Shadow, Transition, TxHandler, col, el, row, text,
};
use rune_mermaid::{DiagramStyle, FenceId, Hover, MermaidError};

use super::lightbox::{LightboxArgs, build_lightbox_modal};
use super::themes::{ResolvedMermaidTheme, resolve_mermaid_theme};
use super::{
    MermaidActionCtx, MermaidActionsRenderFn, MermaidBodyCtx, MermaidBodyRenderFn, MermaidCopyFn,
    MermaidExpandChangeFn, MermaidExportSvgFn, MermaidHover, MermaidPart, MermaidPreviewChangeFn,
    MermaidTheme, MermaidVariant,
};

const DEFAULT_MAX_WIDTH: f32 = 680.0;

#[derive(Clone, Debug)]
pub(crate) struct MermaidUiState {
    pub(crate) expanded: Option<bool>,
    pub(crate) show_code: bool,
    pub(crate) copied_hash: Option<u64>,
    pub(crate) preview_open: bool,
    pub(crate) zoom: f32,
    pub(crate) pan: [f32; 2],
    pub(crate) measured_width: Option<f32>,
    pub(crate) was_streaming: bool,
    pub(crate) settled_sig: Option<u64>,
    pub(crate) cached_svg: Option<(u64, String)>,
}

impl Default for MermaidUiState {
    fn default() -> Self {
        Self {
            expanded: None,
            show_code: false,
            copied_hash: None,
            preview_open: false,
            zoom: 1.0,
            pan: [0.0, 0.0],
            measured_width: None,
            was_streaming: false,
            settled_sig: None,
            cached_svg: None,
        }
    }
}

pub(crate) struct MermaidRenderSpec {
    pub(crate) key: String,
    pub(crate) source: String,
    pub(crate) theme: MermaidTheme,
    pub(crate) variant: MermaidVariant,
    pub(crate) animated: bool,
    pub(crate) full_featured: bool,
    pub(crate) copyable: bool,
    pub(crate) exportable: bool,
    pub(crate) previewable: bool,
    pub(crate) show_code_toggle: bool,
    pub(crate) show_language: bool,
    pub(crate) language: String,
    pub(crate) file_name: Option<String>,
    pub(crate) icon: Option<IconSource>,
    pub(crate) shadow: bool,
    pub(crate) default_expand: bool,
    pub(crate) expanded: Option<bool>,
    pub(crate) hover: MermaidHover,
    pub(crate) max_width: Option<f32>,
    pub(crate) min_scale: f32,
    pub(crate) max_items: usize,
    pub(crate) wrap_chrome: bool,
    pub(crate) actions_render: Option<MermaidActionsRenderFn>,
    pub(crate) body_render: Option<MermaidBodyRenderFn>,
    pub(crate) on_copy: Option<MermaidCopyFn>,
    pub(crate) on_export_svg: Option<MermaidExportSvgFn>,
    pub(crate) on_expand_change: Option<MermaidExpandChangeFn>,
    pub(crate) on_preview_change: Option<MermaidPreviewChangeFn>,
    pub(crate) parts: PartModifiers<MermaidPart>,
}

pub(crate) fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

pub(crate) fn make_fence_id(scope: &str, key: &str) -> FenceId {
    let kh = hash_str(key);
    FenceId {
        document: hash_str(scope),
        index: (kh >> 32) as usize,
        offset: (kh & 0xFFFF_FFFF) as usize,
    }
}

fn settled_signature(
    src_hash: u64,
    theme: MermaidTheme,
    variant: MermaidVariant,
    dark: bool,
    avail_w: f32,
) -> u64 {
    let mut h = DefaultHasher::new();
    (src_hash, theme, variant, dark, avail_w.round() as u32).hash(&mut h);
    h.finish()
}

pub(crate) fn make_diagram_hover(hover: MermaidHover) -> Hover {
    match hover {
        MermaidHover::Off => Hover::Off,
        MermaidHover::Edges => Hover::Edges,
        MermaidHover::Neighbours => Hover::Neighbours,
    }
}

/// Returns only complete newline-terminated lines from an actively streaming Mermaid source.
pub(crate) fn complete_streaming_prefix(src: &str) -> &str {
    let norm = src.trim_start_matches(['\r', '\n']);
    if norm.is_empty() {
        return "";
    }
    if norm.ends_with('\n') {
        norm.trim_end_matches(['\r', '\n'])
    } else {
        norm.rfind('\n')
            .map(|i| norm[..i].trim_end_matches(['\r', '\n']))
            .unwrap_or("")
    }
}

pub(crate) fn copy_text_handler(
    cx: &UiCtx,
    key: &str,
    content: String,
    src_hash: u64,
    on_copy: Option<MermaidCopyFn>,
) -> TxHandler {
    let host = cx.host().clone();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let k = key.to_owned();
    TxHandler::from_erased(move |sa, tx| {
        let _ = host.request_write_clipboard(&content, tx);
        store.update(&scope, &k, MermaidUiState::default, |s| {
            s.copied_hash = Some(src_hash);
        });
        if let Some(cb) = &on_copy {
            cb(sa, &content, tx);
        }
    })
}

pub(crate) fn copy_svg_handler(
    cx: &UiCtx,
    key: &str,
    settled_sig: u64,
    content: String,
    style: DiagramStyle,
    _hover: Hover,
) -> TxHandler {
    let host = cx.host().clone();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let k = key.to_owned();
    TxHandler::from_erased(move |_, tx| {
        if let Ok(svg) = rune_mermaid::try_render_svg(&content, &style) {
            store.update_silent(&scope, &k, MermaidUiState::default, |s| {
                s.cached_svg = Some((settled_sig, svg.clone()));
            });
            let _ = host.request_write_clipboard(&svg, tx);
        } else {
            tx.live_only();
        }
    })
}

pub(crate) fn export_svg_handler(
    cx: &UiCtx,
    key: &str,
    settled_sig: u64,
    content: String,
    file_name: Option<String>,
    style: DiagramStyle,
    on_export_svg: Option<MermaidExportSvgFn>,
) -> TxHandler {
    let host = cx.host().clone();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let k = key.to_owned();
    let suggested = file_name
        .map(|n| {
            if let Some(stem) = n.strip_suffix(".mmd").or_else(|| n.strip_suffix(".mermaid")) {
                format!("{stem}.svg")
            } else if n.ends_with(".svg") {
                n
            } else {
                format!("{n}.svg")
            }
        })
        .unwrap_or_else(|| "diagram.svg".to_owned());
    TxHandler::from_erased(move |mut sa, tx| {
        let Ok(svg) = rune_mermaid::try_render_svg(&content, &style) else {
            tx.live_only();
            return;
        };
        store.update_silent(&scope, &k, MermaidUiState::default, |s| {
            s.cached_svg = Some((settled_sig, svg.clone()));
        });
        if let Some(cb) = &on_export_svg {
            cb(sa.reborrow(), &svg, tx);
        }
        let opts = FileDialogOptions::new()
            .file_name(suggested.clone())
            .filter(FileFilter::new("SVG", ["svg"]));
        let svg_for_save = svg;
        host.request_save_file(
            antd_primitives::host::HostState::Access(sa),
            &opts,
            tx,
            Box::new(move |_, path_opt, _| {
                if let Some(path) = path_opt {
                    let _ = std::fs::write(path, svg_for_save.as_bytes());
                }
            }),
        );
    })
}

fn render_fallback(
    cx: &UiCtx,
    key: &str,
    message: String,
    source: &str,
    resolved: &ResolvedMermaidTheme,
    parts: &PartModifiers<MermaidPart>,
    reserve_tag_right: bool,
) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().mermaid;
    let code_bg = if resolved.is_dark {
        Color::BLACK.alpha(0.28)
    } else {
        ant.color_fill_tertiary
    };
    let title = row()
        .w_full()
        .min_w(0.0)
        .pr(if reserve_tag_right { 76.0 } else { 0.0 })
        .child(
            text(format!("{}: {message}", loc.error_title))
                .font(ant.font_sm())
                .color(ant.error.text)
                .grow(1.0)
                .min_w(0.0)
                .selectable(true)
                .wrap(),
        );
    let fb = col()
        .key(format!("{key}/fallback"))
        .role("alert")
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .gap(8.0)
        .child(title)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .padding(10.0)
                .radius(ant.border_radius_sm)
                .fill(code_bg)
                .border(1.0, resolved.border.alpha(0.6))
                .child(
                    text(source.to_owned())
                        .font(ant.font_sm().mono())
                        .color(resolved.text)
                        .selectable(true)
                        .wrap(),
                ),
        );
    parts.apply_part(MermaidPart::Fallback, fb, ant)
}

fn render_status_box(cx: &UiCtx, key: &str, msg: &str, resolved: &ResolvedMermaidTheme) -> El {
    let ant = cx.theme();
    col()
        .key(format!("{key}/status"))
        .role("status")
        .w_full()
        .min_h(56.0)
        .padding(16.0)
        .center()
        .child(
            text(msg.to_owned())
                .font(ant.font_sm())
                .color(resolved.muted),
        )
}

fn render_source_code(cx: &UiCtx, key: &str, source: &str, resolved: &ResolvedMermaidTheme) -> El {
    let ant = cx.theme();
    let bg = if resolved.is_dark {
        Color::BLACK.alpha(0.22)
    } else {
        ant.color_fill_quaternary
    };
    col()
        .key(format!("{key}/source"))
        .w_full()
        .min_w(0.0)
        .padding(16.0)
        .fill(bg)
        .child(
            text(source.to_owned())
                .font(ant.font_sm().mono())
                .color(resolved.text)
                .selectable(true)
                .wrap(),
        )
}

fn render_icon_action(
    cx: &UiCtx,
    key: String,
    label: String,
    icon: IconSource,
    tint: Option<Color>,
    resolved: &ResolvedMermaidTheme,
    on_press: TxHandler,
) -> El {
    let ant = cx.theme();
    let fg = tint.unwrap_or(resolved.muted);
    let hover_bg = if resolved.is_dark {
        Color::WHITE.alpha(0.10)
    } else {
        ant.color_fill_secondary
    };
    let mut ic = AntIcon::new(icon).size(14.0).color(fg);
    if tint.is_none() {
        ic = ic.group_color(resolved.text);
    }
    el()
        .key(key)
        .role("button")
        .label(label)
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
        .child(ic.build(cx))
}

fn streaming_holder(key: &str) -> El {
    // Match official `rune-kit-core/src/markdown/render/code.rs`: bare `Transition::none()` holder
    // keeps its place while an open streaming fence awaits its first complete drawing, and lets
    // the card mount and grow inside without shifting outer padding or layout topology.
    col()
        .key(format!("{key}/diagram-host"))
        .w_full()
        .min_w(0.0)
        .transition(Transition::none())
}

fn wrap_diagram_card(key: &str, card: El, motion: bool) -> El {
    let card = if motion {
        card
    } else {
        card.instant_changes().instant_entrances()
    }
    .key(format!("{key}/card"));
    let scroll = el()
        .key(format!("{key}/diagram-scroll"))
        .w_full()
        .scroll_x()
        .child(card);
    streaming_holder(key).child(scroll)
}

pub(crate) fn render_loading_placeholder(cx: &UiCtx, key: &str, resolved: &ResolvedMermaidTheme) -> El {
    let ant = cx.theme();
    let msg = if antd_tokens::locale::is_zh_cn_tag(cx.locale().lang_tag()) {
        "加载中…"
    } else {
        "Loading…"
    };
    col()
        .key(format!("{key}/loading"))
        .role("status")
        .w_full()
        .min_h(72.0)
        .padding(16.0)
        .center()
        .child(
            text(msg)
                .font(ant.font_sm())
                .color(resolved.muted),
        )
}

fn render_diagram_content(
    cx: &UiCtx,
    spec: &MermaidRenderSpec,
    trimmed: &str,
    settled_sig: u64,
    resolved: &ResolvedMermaidTheme,
    state: &MermaidUiState,
) -> (El, bool) {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().mermaid;
    let store = cx.store();
    let scope = cx.scope();
    let fence_id = make_fence_id(scope, &spec.key);
    let hover = make_diagram_hover(spec.hover);

    if spec.animated {
        if !state.was_streaming || state.settled_sig.is_some() {
            store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
                s.was_streaming = true;
                s.settled_sig = None;
            });
        }
        // Official `rune-mermaid` / `rune-kit-core` streaming pipeline:
        // strip any unfinished trailing line before calling BOTH `try_render_streaming_fence`
        // and `may_draw` so partial headers (e.g. `"flo"`) never flash an error fallback.
        // Motion only controls transitions (`instant_changes` + `instant_entrances`): an open
        // fence still streams line by line through `FenceId` so steady layout and `held` stay
        // intact even under reduced motion.
        let prefix = complete_streaming_prefix(spec.source.trim_start());
        let fence_err = if !prefix.is_empty() {
            #[cfg(target_arch = "wasm32")]
            {
                let job_key = super::web_queue::MermaidJobKey::new(
                    prefix,
                    &resolved.style,
                    hover,
                    resolved.accent,
                    super::web_queue::MermaidJobKind::Fence(fence_id),
                    rune::text::font_epoch(),
                );
                let owner_key = super::web_queue::MermaidOwnerKey::new(scope, &spec.key, false);
                match super::web_queue::acquire(store, owner_key, job_key.clone()) {
                    super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Card(card)) => {
                        return (wrap_diagram_card(&spec.key, card, ant.motion), true);
                    }
                    super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Error(err)) => {
                        Some(err)
                    }
                    super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Drawing { el, .. }) => {
                        return (wrap_diagram_card(&spec.key, el, ant.motion), true);
                    }
                    super::web_queue::AcquireStatus::Queued => {
                        return (render_loading_placeholder(cx, &spec.key, resolved), false);
                    }
                    super::web_queue::AcquireStatus::Active { attempt } => {
                        let dispatch_style = super::web_queue::style_for_attempt(resolved.style, attempt);
                        match rune_mermaid::try_render_streaming_fence(
                            prefix,
                            &dispatch_style,
                            hover,
                            resolved.accent,
                            fence_id,
                        ) {
                            Ok(fd) => {
                                super::web_queue::complete(
                                    store,
                                    job_key,
                                    super::web_queue::SettledDiagram::Card(fd.el.clone()),
                                );
                                return (wrap_diagram_card(&spec.key, fd.el, ant.motion), true);
                            }
                            Err(MermaidError::ModuleUnavailable) => {
                                return (render_loading_placeholder(cx, &spec.key, resolved), false);
                            }
                            Err(err) => {
                                if super::web_queue::complete(
                                    store,
                                    job_key,
                                    super::web_queue::SettledDiagram::Error(err.clone()),
                                ) {
                                    return (render_loading_placeholder(cx, &spec.key, resolved), false);
                                }
                                Some(err)
                            }
                        }
                    }
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            match rune_mermaid::try_render_streaming_fence(
                prefix,
                &resolved.style,
                hover,
                resolved.accent,
                fence_id,
            ) {
                Ok(fd) => return (wrap_diagram_card(&spec.key, fd.el, ant.motion), true),
                Err(MermaidError::ModuleUnavailable) => {
                    return (render_loading_placeholder(cx, &spec.key, resolved), false);
                }
                Err(err) => Some(err),
            }
        } else {
            None
        };
        if rune_mermaid::may_draw(prefix) {
            return (streaming_holder(&spec.key), false);
        }
        let err = fence_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| loc.error_title.clone());
        return (
            render_fallback(
                cx,
                &spec.key,
                err,
                trimmed,
                resolved,
                &spec.parts,
                spec.wrap_chrome && !spec.full_featured && spec.show_language,
            ),
            false,
        );
    }

    if trimmed.is_empty() {
        if state.was_streaming || state.settled_sig.is_some() {
            if state.was_streaming {
                rune_mermaid::forget_fence(fence_id);
                #[cfg(target_arch = "wasm32")]
                super::web_queue::forget_fence(store, fence_id);
            }
            store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
                s.was_streaming = false;
                s.settled_sig = None;
            });
        }
        #[cfg(target_arch = "wasm32")]
        super::web_queue::release_owner(
            store,
            &super::web_queue::MermaidOwnerKey::new(scope, &spec.key, false),
        );
        return (render_status_box(cx, &spec.key, &loc.empty_text, resolved), false);
    }

    // Stream settled: forget the open-fence slot and settle in one glide via `render_streamed`
    // (keyed on source + theme/variant/polarity/width so style changes return to static rendering).
    // Static renders keep identical `CARD_PAD = 16` spacing and `diagram-host -> diagram-scroll -> card`
    // topology; `Borderless` uses `try_render_drawing` so its background stays truly transparent.
    let use_streamed = state.was_streaming || state.settled_sig == Some(settled_sig);
    if state.was_streaming {
        rune_mermaid::forget_fence(fence_id);
        #[cfg(target_arch = "wasm32")]
        super::web_queue::forget_fence(store, fence_id);
        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
            s.was_streaming = false;
            s.settled_sig = Some(settled_sig);
        });
    } else if state.settled_sig.is_some_and(|h| h != settled_sig) {
        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
            s.settled_sig = None;
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    if use_streamed
        && let Some(card) =
            rune_mermaid::render_streamed(trimmed, &resolved.style, hover, resolved.accent)
    {
        return (wrap_diagram_card(&spec.key, card, ant.motion), true);
    }

    #[cfg(target_arch = "wasm32")]
    {
        let job_kind = if spec.variant == MermaidVariant::Borderless {
            super::web_queue::MermaidJobKind::Drawing
        } else {
            super::web_queue::MermaidJobKind::Card
        };
        let job_key = super::web_queue::MermaidJobKey::new(
            trimmed,
            &resolved.style,
            hover,
            resolved.accent,
            job_kind,
            rune::text::font_epoch(),
        );
        let owner_key = super::web_queue::MermaidOwnerKey::new(scope, &spec.key, false);
        match super::web_queue::acquire(store, owner_key, job_key.clone()) {
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Card(card)) => {
                return (wrap_diagram_card(&spec.key, card, use_streamed && ant.motion), true);
            }
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Drawing { el, .. }) => {
                let card = col().w_full().items_center().padding(16.0).child(el);
                return (wrap_diagram_card(&spec.key, card, use_streamed && ant.motion), true);
            }
            super::web_queue::AcquireStatus::Cached(super::web_queue::SettledDiagram::Error(err)) => {
                return (
                    render_fallback(
                        cx,
                        &spec.key,
                        err.to_string(),
                        trimmed,
                        resolved,
                        &spec.parts,
                        spec.wrap_chrome && !spec.full_featured && spec.show_language,
                    ),
                    false,
                );
            }
            super::web_queue::AcquireStatus::Queued => {
                return (render_loading_placeholder(cx, &spec.key, resolved), false);
            }
            super::web_queue::AcquireStatus::Active { attempt } => {
                let dispatch_style = super::web_queue::style_for_attempt(resolved.style, attempt);
                if spec.variant == MermaidVariant::Borderless {
                    return match rune_mermaid::try_render_drawing(
                        trimmed,
                        &dispatch_style,
                        hover,
                        resolved.accent,
                    ) {
                        Ok(drawing) => {
                            let size = drawing.size;
                            let el = drawing.el;
                            super::web_queue::complete(
                                store,
                                job_key,
                                super::web_queue::SettledDiagram::Drawing {
                                    el: el.clone(),
                                    size,
                                },
                            );
                            let card = col().w_full().items_center().padding(16.0).child(el);
                            (wrap_diagram_card(&spec.key, card, false), true)
                        }
                        Err(MermaidError::ModuleUnavailable) => {
                            (render_loading_placeholder(cx, &spec.key, resolved), false)
                        }
                        Err(err) => {
                            if super::web_queue::complete(
                                store,
                                job_key,
                                super::web_queue::SettledDiagram::Error(err.clone()),
                            ) {
                                return (render_loading_placeholder(cx, &spec.key, resolved), false);
                            }
                            (
                                render_fallback(
                                    cx,
                                    &spec.key,
                                    err.to_string(),
                                    trimmed,
                                    resolved,
                                    &spec.parts,
                                    spec.wrap_chrome && !spec.full_featured && spec.show_language,
                                ),
                                false,
                            )
                        }
                    };
                }
                if use_streamed
                    && let Some(card) =
                        rune_mermaid::render_streamed(trimmed, &dispatch_style, hover, resolved.accent)
                {
                    super::web_queue::complete(
                        store,
                        job_key,
                        super::web_queue::SettledDiagram::Card(card.clone()),
                    );
                    return (wrap_diagram_card(&spec.key, card, ant.motion), true);
                }
                return match rune_mermaid::try_render_with_hover(
                    trimmed,
                    &dispatch_style,
                    hover,
                    resolved.accent,
                ) {
                    Ok(card) => {
                        super::web_queue::complete(
                            store,
                            job_key,
                            super::web_queue::SettledDiagram::Card(card.clone()),
                        );
                        (wrap_diagram_card(&spec.key, card, false), true)
                    }
                    Err(MermaidError::ModuleUnavailable) => {
                        (render_loading_placeholder(cx, &spec.key, resolved), false)
                    }
                    Err(err) => {
                        if super::web_queue::complete(
                            store,
                            job_key,
                            super::web_queue::SettledDiagram::Error(err.clone()),
                        ) {
                            return (render_loading_placeholder(cx, &spec.key, resolved), false);
                        }
                        (
                            render_fallback(
                                cx,
                                &spec.key,
                                err.to_string(),
                                trimmed,
                                resolved,
                                &spec.parts,
                                spec.wrap_chrome && !spec.full_featured && spec.show_language,
                            ),
                            false,
                        )
                    }
                };
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    if spec.variant == MermaidVariant::Borderless {
        return match rune_mermaid::try_render_drawing(
            trimmed,
            &resolved.style,
            hover,
            resolved.accent,
        ) {
            Ok(drawing) => {
                let card = col()
                    .w_full()
                    .items_center()
                    .padding(16.0)
                    .child(drawing.el);
                (wrap_diagram_card(&spec.key, card, false), true)
            }
            Err(MermaidError::ModuleUnavailable) => {
                (render_loading_placeholder(cx, &spec.key, resolved), false)
            }
            Err(err) => (
                render_fallback(
                    cx,
                    &spec.key,
                    err.to_string(),
                    trimmed,
                    resolved,
                    &spec.parts,
                    spec.wrap_chrome && !spec.full_featured && spec.show_language,
                ),
                false,
            ),
        };
    }

    #[cfg(not(target_arch = "wasm32"))]
    match rune_mermaid::try_render_with_hover(trimmed, &resolved.style, hover, resolved.accent) {
        Ok(card) => (wrap_diagram_card(&spec.key, card, false), true),
        Err(MermaidError::ModuleUnavailable) => {
            (render_loading_placeholder(cx, &spec.key, resolved), false)
        }
        Err(err) => (
            render_fallback(
                cx,
                &spec.key,
                err.to_string(),
                trimmed,
                resolved,
                &spec.parts,
                spec.wrap_chrome && !spec.full_featured && spec.show_language,
            ),
            false,
        ),
    }
}

pub(crate) fn render_mermaid(cx: &UiCtx, spec: MermaidRenderSpec) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().mermaid;
    let store = cx.store();
    let scope = cx.scope();
    let trimmed = spec.source.trim();
    let src_hash = hash_str(trimmed);

    let mut ui_state = store
        .get::<MermaidUiState>(scope, &spec.key)
        .unwrap_or_default();
    if ui_state.copied_hash.is_some_and(|h| h != src_hash) {
        ui_state.copied_hash = None;
        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
            s.copied_hash = None;
        });
    }
    if spec.animated && ui_state.preview_open {
        ui_state.preview_open = false;
        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
            s.preview_open = false;
        });
    }

    let vp_fallback = if ant.viewport_width < 768.0 {
        (ant.viewport_width - 96.0).clamp(240.0, DEFAULT_MAX_WIDTH)
    } else {
        (ant.viewport_width - 32.0).clamp(240.0, DEFAULT_MAX_WIDTH)
    };
    // `rune-mermaid` already subtracts `2 * CARD_PAD + 2` inside `room(paint)`; only deduct the
    // outer `Outlined` chrome border so medium diagrams are not prematurely shrunk.
    let border_x = if spec.variant == MermaidVariant::Outlined {
        2.0
    } else {
        0.0
    };
    let avail_w = (spec
        .max_width
        .or(ui_state.measured_width)
        .unwrap_or(vp_fallback)
        - border_x)
        .clamp(240.0, 2400.0);
    let settled_sig = settled_signature(src_hash, spec.theme, spec.variant, ant.dark, avail_w);

    // Always keep `surface_border = Color::TRANSPARENT` inside embedded cards so outer chrome
    // provides the single crisp border (zero double borders).
    let resolved = resolve_mermaid_theme(
        spec.theme,
        ant,
        spec.variant,
        avail_w,
        spec.min_scale,
        spec.max_items,
        true,
    );
    let svg_style = resolve_mermaid_theme(
        spec.theme,
        ant,
        spec.variant,
        avail_w,
        spec.min_scale,
        spec.max_items,
        false,
    )
    .style;

    let expanded = spec
        .expanded
        .unwrap_or_else(|| ui_state.expanded.unwrap_or(spec.default_expand));
    let trigger_key = format!("{}/diagram-trigger", spec.key);

    if !spec.animated
        && (!expanded || (spec.full_featured && ui_state.show_code))
        && (ui_state.was_streaming || ui_state.settled_sig.is_some())
    {
        if ui_state.was_streaming {
            rune_mermaid::forget_fence(make_fence_id(scope, &spec.key));
            #[cfg(target_arch = "wasm32")]
            super::web_queue::forget_fence(store, make_fence_id(scope, &spec.key));
        }
        ui_state.was_streaming = false;
        ui_state.settled_sig = None;
        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
            s.was_streaming = false;
            s.settled_sig = None;
        });
    }

    let open_preview_h = {
        let st = store.clone();
        let sc = scope.to_owned();
        let k = spec.key.clone();
        let cb = spec.on_preview_change.clone();
        TxHandler::from_erased(move |sa, tx| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.preview_open = true;
                s.zoom = 1.0;
                s.pan = [0.0, 0.0];
            });
            if let Some(f) = &cb {
                f(sa, true, tx);
            }
        })
    };

    let (diagram_el, has_diagram) = if !spec.full_featured || expanded {
        if spec.full_featured && ui_state.show_code {
            #[cfg(target_arch = "wasm32")]
            super::web_queue::release_owner(
                store,
                &super::web_queue::MermaidOwnerKey::new(scope, &spec.key, false),
            );
            (render_source_code(cx, &spec.key, trimmed, &resolved), false)
        } else {
            render_diagram_content(cx, &spec, trimmed, settled_sig, &resolved, &ui_state)
        }
    } else {
        #[cfg(target_arch = "wasm32")]
        super::web_queue::release_owner(
            store,
            &super::web_queue::MermaidOwnerKey::new(scope, &spec.key, false),
        );
        (el().key(format!("{}/diagram-empty", spec.key)), false)
    };

    let diagram_wrapped = if has_diagram && spec.previewable {
        let mut inner = el()
            .key(trigger_key.clone())
            .w_full()
            .min_w(0.0);
        if !spec.animated {
            inner = inner
                .role("button")
                .label(loc.preview.clone())
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(open_preview_h.clone());
        }
        spec.parts
            .apply_part(MermaidPart::Diagram, inner.child(diagram_el), ant)
    } else if has_diagram {
        spec.parts.apply_part(MermaidPart::Diagram, diagram_el, ant)
    } else {
        diagram_el
    };

    let body_node = if let Some(body_render) = &spec.body_render {
        let ctx = MermaidBodyCtx {
            content: trimmed.to_owned(),
            original_node: diagram_wrapped,
        };
        body_render(&ctx, cx)
    } else {
        diagram_wrapped
    };

    if spec.previewable && ui_state.preview_open && !trimmed.is_empty() && !spec.animated {
        let lb = build_lightbox_modal(
            cx,
            LightboxArgs {
                key: &spec.key,
                source: trimmed,
                trigger_key: &trigger_key,
                file_name: spec.file_name.as_deref(),
                theme: spec.theme,
                variant: spec.variant,
                hover: spec.hover,
                min_scale: spec.min_scale,
                max_items: spec.max_items,
                state: &ui_state,
                on_copy: spec.on_copy.clone(),
                on_export_svg: spec.on_export_svg.clone(),
                on_preview_change: spec.on_preview_change.clone(),
                parts: &spec.parts,
            },
        );
        cx.push_modal(lb);
    } else {
        #[cfg(target_arch = "wasm32")]
        super::web_queue::release_owner(
            store,
            &super::web_queue::MermaidOwnerKey::new(scope, &spec.key, true),
        );
    }

    if !spec.wrap_chrome {
        let mut bare = col()
            .key(spec.key.clone())
            .w_full()
            .min_w(0.0)
            .radius(ant.border_radius_lg)
            .clip_rounded(ant.border_radius_lg);
        if spec.variant == MermaidVariant::Filled {
            bare = bare.fill(resolved.container_bg);
        } else if spec.variant == MermaidVariant::Outlined {
            bare = bare.fill(resolved.container_bg).border(1.0, resolved.border);
        }
        bare = attach_width_observer(bare, store, scope, &spec.key, spec.max_width.is_none());
        bare = bare.child(spec.parts.apply_part(MermaidPart::Body, body_node, ant));
        return spec.parts.apply_root(bare, ant);
    }

    let is_copied = ui_state.copied_hash == Some(src_hash);
    let copy_h = copy_text_handler(cx, &spec.key, trimmed.to_owned(), src_hash, spec.on_copy.clone());
    let export_h = export_svg_handler(
        cx,
        &spec.key,
        settled_sig,
        trimmed.to_owned(),
        spec.file_name.clone(),
        svg_style,
        spec.on_export_svg.clone(),
    );

    let mut default_actions = row().gap(4.0).center_y();
    if spec.copyable {
        let copy_btn = render_icon_action(
            cx,
            format!("{}/copy", spec.key),
            if is_copied {
                loc.copied.clone()
            } else {
                loc.copy_code.clone()
            },
            if is_copied {
                (&core_icons::CHECK).into()
            } else {
                (&core_icons::COPY).into()
            },
            is_copied.then_some(ant.success.base),
            &resolved,
            copy_h.clone(),
        );
        default_actions = default_actions.child(copy_btn);
    }
    if spec.full_featured && spec.show_code_toggle {
        let st = store.clone();
        let sc = scope.to_owned();
        let k = spec.key.clone();
        let toggle_code_h = TxHandler::from_erased(move |_, _| {
            st.update(&sc, &k, MermaidUiState::default, |s| {
                s.show_code = !s.show_code;
                s.expanded = Some(true);
            });
        });
        let code_btn = render_icon_action(
            cx,
            format!("{}/code-toggle", spec.key),
            if ui_state.show_code {
                loc.show_diagram.clone()
            } else {
                loc.show_code.clone()
            },
            if ui_state.show_code {
                (&core_icons::EYE).into()
            } else {
                (&core_icons::CODE).into()
            },
            ui_state.show_code.then_some(resolved.accent),
            &resolved,
            toggle_code_h,
        );
        default_actions = default_actions.child(code_btn);
    }
    if spec.exportable && !trimmed.is_empty() {
        let export_btn = render_icon_action(
            cx,
            format!("{}/export", spec.key),
            loc.export_svg.clone(),
            (&core_icons::DOWNLOAD).into(),
            None,
            &resolved,
            export_h.clone(),
        );
        default_actions = default_actions.child(export_btn);
    }
    if spec.previewable && has_diagram && !spec.animated {
        let prev_btn = render_icon_action(
            cx,
            format!("{}/preview-btn", spec.key),
            loc.preview.clone(),
            (&core_icons::EYE).into(),
            None,
            &resolved,
            open_preview_h.clone(),
        );
        default_actions = default_actions.child(prev_btn);
    }

    let actions_el = if let Some(actions_render) = &spec.actions_render {
        let cached_svg = if !spec.animated && !trimmed.is_empty() && has_diagram {
            if let Some((sig, ref svg)) = ui_state.cached_svg
                && sig == settled_sig
            {
                Some(svg.clone())
            } else {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    if let Ok(svg) = rune_mermaid::try_render_svg(trimmed, &resolved.style) {
                        store.update_silent(scope, &spec.key, MermaidUiState::default, |s| {
                            s.cached_svg = Some((settled_sig, svg.clone()));
                        });
                        Some(svg)
                    } else {
                        None
                    }
                }
                #[cfg(target_arch = "wasm32")]
                {
                    // Never invoke synchronous `try_render_svg` during view build on wasm32:
                    // it blocks the main thread while the Mermaid Web Worker awaits measures,
                    // triggering a 500ms timeout cascade. SVG is generated on demand on click.
                    None
                }
            }
        } else {
            None
        };
        let ctx = MermaidActionCtx {
            content: trimmed.to_owned(),
            original_node: default_actions,
            on_copy: spec.copyable.then_some(copy_h),
            on_preview: (spec.previewable && has_diagram && !spec.animated)
                .then_some(open_preview_h),
            on_export_svg: (!trimmed.is_empty()).then_some(export_h),
            svg: cached_svg,
        };
        actions_render(&ctx, cx)
    } else {
        default_actions
    };
    let actions_el = spec
        .parts
        .apply_part(MermaidPart::Actions, actions_el, ant);

    let radius = ant.border_radius_lg;
    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .radius(radius)
        .clip_rounded(radius)
        .hover_group_pointer();
    match spec.variant {
        MermaidVariant::Filled => {
            root = root.fill(resolved.container_bg);
        }
        MermaidVariant::Outlined => {
            root = root
                .fill(resolved.container_bg)
                .border(1.0, resolved.border);
        }
        MermaidVariant::Borderless => {}
    }
    if spec.shadow {
        root = root.box_shadow(Shadow {
            y: 2.0,
            blur: 8.0,
            color: Color::BLACK.alpha(if ant.dark { 0.34 } else { 0.08 }),
            ..Shadow::default()
        });
    }

    // Clear copy checkmark on pointer leave (zero timers, 0-FPS idle).
    if is_copied {
        let st = store.clone();
        let sc = scope.to_owned();
        let k = spec.key.clone();
        root = root.on_hover_change_any(move |entered, tx| {
            if !entered {
                st.update(&sc, &k, MermaidUiState::default, |s| {
                    s.copied_hash = None;
                });
            } else {
                tx.live_only();
            }
        });
    }

    root = attach_width_observer(root, store, scope, &spec.key, spec.max_width.is_none());

    if spec.full_featured {
        let toggle_expand_h = {
            let st = store.clone();
            let sc = scope.to_owned();
            let k = spec.key.clone();
            let cb = spec.on_expand_change.clone();
            let next_exp = !expanded;
            let controlled = spec.expanded.is_some();
            TxHandler::from_erased(move |sa, tx| {
                if !controlled {
                    st.update(&sc, &k, MermaidUiState::default, |s| {
                        s.expanded = Some(next_exp);
                    });
                }
                if let Some(f) = &cb {
                    f(sa, next_exp, tx);
                }
            })
        };

        let title_area = if spec.show_language {
            let title_text = spec
                .file_name
                .clone()
                .unwrap_or_else(|| loc.default_title.clone());
            let icon_src = spec
                .icon
                .clone()
                .unwrap_or_else(|| (&core_icons::FILE_TEXT).into());
            let t_row = row()
                .key(format!("{}/header-toggle", spec.key))
                .role("button")
                .label(if expanded {
                    loc.collapse.clone()
                } else {
                    loc.expand.clone()
                })
                .grow(1.0)
                .min_w(0.0)
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(toggle_expand_h.clone())
                .child(AntIcon::new(icon_src).size(15.0).color(resolved.accent).build(cx))
                .child(
                    text(title_text)
                        .font(ant.font_sm())
                        .color(resolved.text)
                        .truncate()
                        .shrink_by(1.0),
                );
            spec.parts.apply_part(MermaidPart::Title, t_row, ant)
        } else {
            el().grow(1.0).min_w(0.0)
        };

        let expand_btn = render_icon_action(
            cx,
            format!("{}/expand-toggle", spec.key),
            if expanded {
                loc.collapse.clone()
            } else {
                loc.expand.clone()
            },
            if expanded {
                (&core_icons::DOWN).into()
            } else {
                (&core_icons::RIGHT).into()
            },
            None,
            &resolved,
            toggle_expand_h,
        );

        let right_actions = row()
            .key(format!("{}/header-actions", spec.key))
            .gap(4.0)
            .center_y()
            .child(actions_el)
            .child(expand_btn);

        let header = row()
            .key(format!("{}/header", spec.key))
            .w_full()
            .min_w(0.0)
            .px(if spec.variant == MermaidVariant::Borderless {
                0.0
            } else {
                6.0
            })
            .py(4.0)
            .gap(8.0)
            .center_y()
            .justify_between()
            .child(title_area)
            .child(right_actions);
        let header = spec.parts.apply_part(MermaidPart::Header, header, ant);
        root = root.child(header);

        if expanded {
            let mut body = col().key(format!("{}/body", spec.key)).w_full().min_w(0.0);
            if spec.variant != MermaidVariant::Borderless {
                body = body.border_sides([1.0, 0.0, 0.0, 0.0], resolved.border.alpha(0.65));
            }
            body = body.child(body_node);
            root = root.child(spec.parts.apply_part(MermaidPart::Body, body, ant));
        }
    } else {
        let mut body = col().key(format!("{}/body", spec.key)).w_full().min_w(0.0);
        body = body.child(body_node);
        root = root.child(spec.parts.apply_part(MermaidPart::Body, body, ant));

        let fade = if ant.motion {
            Anim::from(Curve::tween(0.18, Easing::EASE_IN_OUT))
        } else {
            Anim::INSTANT
        };
        if spec.show_language {
            let lang_bg = if resolved.is_dark {
                Color::WHITE.alpha(0.08)
            } else {
                ant.color_fill_tertiary
            };
            let lang_tag = el()
                .key(format!("{}/language", spec.key))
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
                    text(spec.language.to_ascii_lowercase())
                        .font(ant.font_sm())
                        .color(if resolved.is_dark {
                            Color::WHITE.alpha(0.75)
                        } else {
                            resolved.muted
                        }),
                );
            root = root.child(spec.parts.apply_part(MermaidPart::LanguageTag, lang_tag, ant));
        }

        let action_bg = if resolved.is_dark {
            Color::BLACK.alpha(0.45)
        } else {
            ant.color_bg_container.alpha(0.92)
        };
        let floating_actions = row()
            .key(format!("{}/actions", spec.key))
            .pin(None, Some(8.0), Some(8.0), None)
            .px(4.0)
            .py(2.0)
            .gap(2.0)
            .radius(ant.border_radius_sm)
            .fill(action_bg)
            .border(1.0, resolved.border.alpha(0.55))
            .group_opacity(0.0, 1.0)
            .group_motion(fade, fade)
            .child(actions_el);
        root = root.child(floating_actions);
    }

    spec.parts.apply_root(root, ant)
}

fn attach_width_observer(
    mut el_node: El,
    store: &antd_primitives::store::WidgetStore,
    scope: &str,
    key: &str,
    enabled: bool,
) -> El {
    if !enabled {
        return el_node;
    }
    let st = store.clone();
    let sc = scope.to_owned();
    let k = key.to_owned();
    el_node = el_node.on_layout_any(move |rect, tx| {
        let w = rect[2].round().clamp(240.0, 1600.0);
        if rect[2].is_finite() && rect[2] >= 240.0 {
            let prev = st
                .get::<MermaidUiState>(&sc, &k)
                .and_then(|s| s.measured_width);
            if prev.is_none_or(|p| (p - w).abs() > 4.0) {
                st.update_silent(&sc, &k, MermaidUiState::default, |s| {
                    s.measured_width = Some(w);
                });
                return;
            }
        }
        tx.live_only();
    });
    el_node
}
