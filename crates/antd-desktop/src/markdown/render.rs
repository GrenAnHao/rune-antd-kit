//! Segment rendering, universal [`BlockChrome`] integration for code/diff/disabled-Mermaid,
//! custom [`MarkdownComponents`] dispatch, LaTeX math client lifecycle, GFM & custom alerts,
//! `<details>` & custom HTML/XML block tags, footnotes, and AI citation cards.

use std::collections::{BTreeMap, HashMap};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_primitives::store::WidgetStore;
use rune::{
    Anim, Color, Cursor, Curve, Easing, El, TextStyle, Transition, Tx, TxHandler, col, el,
    row, text,
};
use rune_kit_core::markdown::Dialect;
use rune_kit_core::syntax::Highlighter;
use rune_kit_core::{Case as MdCase, InputEdit, InputTransform, MarkdownRenderers};

use super::block_chrome::{
    BlockChrome, BlockVariant, block_icon_button, format_block_title,
};
use super::extensions::{
    MarkdownAlertCtx, MarkdownCodeMeta, MarkdownComponents, MarkdownFenceCtx,
    MarkdownInlineMathCtx, MarkdownTagCtx,
};
use super::lightbox::{ImageLightboxArgs, build_image_lightbox_modal, resolve_image_cached};
use super::segments::{
    DocSegment, FenceInfoMeta, FootnoteDef, SegmentConfig, extract_fence_infos, segment_document,
    with_ref_defs,
};
use super::style::{MarkdownTypography, build_markdown_style};
use super::{
    MarkdownAlertKind, MarkdownCitation, MarkdownCitationClickFn, MarkdownCopyCodeFn,
    MarkdownCustomRenderFn, MarkdownLinkWireFn, MarkdownPart, MarkdownPreviewChangeFn,
    MarkdownRevealUnit, MarkdownTaskWireFn, MarkdownVariant,
};
use crate::mermaid::{Mermaid, MermaidTheme, MermaidVariant};

const MATH_STORE_SCOPE: &str = "__markdown_math";
const MATH_CLIENT_KEY: &str = "client";
const MEDIA_WAKER_KEY: &str = "media_waker";
const WEB_GENS_KEY: &str = "web_gens";
const MAX_TAG_DEPTH: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LastWebGens {
    mermaid: (u64, u64),
    syntax: u64,
    media: u64,
}

/// Stored window waker + instance-isolated generation counter used by `MarkdownMediaCache` so
/// async `wasm32` image decodes wake Rune and trigger a commit to swap in decoded pixels.
#[derive(Clone)]
pub(crate) struct SharedMediaWaker {
    pub(crate) waker: rune::Waker,
    pub(crate) media_gen: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

/// Wrapper around `!Clone` `rune_kit_core::math::Client` so it can live in `WidgetStore`.
#[derive(Clone)]
pub(crate) struct SharedMathClient(pub(crate) Rc<rune_kit_core::math::Client>);

impl Default for SharedMathClient {
    fn default() -> Self {
        Self(Rc::new(rune_kit_core::math::Client::default()))
    }
}

/// Ensures the shared `math::Client` exists in `store` and returns a handle to it.
pub(crate) fn ensure_math_client(store: &WidgetStore) -> Rc<rune_kit_core::math::Client> {
    store.preserve_scope(MATH_STORE_SCOPE);
    let existing = store
        .get::<SharedMathClient>(MATH_STORE_SCOPE, MATH_CLIENT_KEY)
        .map(|c| Rc::clone(&c.0));
    if let Some(client) = existing {
        client.hold();
        return client;
    }
    let client = SharedMathClient::default();
    let rc = Rc::clone(&client.0);
    store.set(MATH_STORE_SCOPE, MATH_CLIENT_KEY, client);
    rc
}

pub(crate) fn media_waker_handle(
    store: &WidgetStore,
) -> Option<(rune::Waker, std::sync::Arc<std::sync::atomic::AtomicU64>)> {
    store
        .get::<SharedMediaWaker>(MATH_STORE_SCOPE, MEDIA_WAKER_KEY)
        .map(|w| (w.waker, std::sync::Arc::clone(&w.media_gen)))
}

/// Attaches a window [`rune::Waker`] to the shared background LaTeX worker client as well as
/// browser `wasm32` Mermaid (upstream + serialized coordinator), Syntax Highlighting, and media
/// image decoders so cold-start readiness wakes Rune automatically and upgrades placeholders.
pub(crate) fn attach_math_waker(store: &WidgetStore, waker: rune::Waker) {
    let client = ensure_math_client(store);
    client.set_waker(waker.clone());
    let media_gen = store
        .get::<SharedMediaWaker>(MATH_STORE_SCOPE, MEDIA_WAKER_KEY)
        .map(|w| std::sync::Arc::clone(&w.media_gen))
        .unwrap_or_else(|| std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)));
    store.set_silent(
        MATH_STORE_SCOPE,
        MEDIA_WAKER_KEY,
        SharedMediaWaker {
            waker: waker.clone(),
            media_gen,
        },
    );
    crate::mermaid::set_web_coordinator_waker(store, waker.clone());
    let mmd_waker = waker.clone();
    rune_mermaid::set_web_waker(move || mmd_waker());
    let syn_waker = waker;
    rune_kit_core::syntax::set_web_waker(move || syn_waker());
}

/// Polls the background LaTeX worker client and browser `wasm32` Mermaid / Syntax / Media readiness
/// generations, scheduling a commit when any off-thread result arrives.
pub(crate) fn tick_math_client(store: &WidgetStore, tx: &mut Tx) -> bool {
    let mut changed = store
        .get::<SharedMathClient>(MATH_STORE_SCOPE, MATH_CLIENT_KEY)
        .is_some_and(|client| client.0.changed());
    let media_gen = store
        .get::<SharedMediaWaker>(MATH_STORE_SCOPE, MEDIA_WAKER_KEY)
        .map(|w| w.media_gen.load(std::sync::atomic::Ordering::Acquire))
        .unwrap_or(0);
    let cur = LastWebGens {
        mermaid: crate::mermaid::mermaid_web_ready_generation(store),
        syntax: rune_kit_core::syntax::web_ready_generation(),
        media: media_gen,
    };
    let prev = store
        .get::<LastWebGens>(MATH_STORE_SCOPE, WEB_GENS_KEY)
        .unwrap_or_default();
    if cur != prev {
        store.set_silent(MATH_STORE_SCOPE, WEB_GENS_KEY, cur);
        changed = true;
    }
    if changed {
        tx.animated();
    }
    changed
}

/// Instance-isolated interactive state for one [`super::Markdown`] view stored in `WidgetStore`.
#[derive(Clone, Debug)]
pub(crate) struct MarkdownUiState {
    pub(crate) copied_table: Option<String>,
    pub(crate) wrapped_codes: HashMap<String, bool>,
    pub(crate) details_open: HashMap<String, bool>,
    pub(crate) task_overrides: HashMap<(String, usize), bool>,
    pub(crate) lb_open: bool,
    pub(crate) lb_src: String,
    pub(crate) lb_alt: String,
    pub(crate) lb_trigger_key: String,
    pub(crate) lb_zoom: f32,
    pub(crate) lb_pan: [f32; 2],
    pub(crate) measured_width: Option<f32>,
}

impl Default for MarkdownUiState {
    fn default() -> Self {
        Self {
            copied_table: None,
            wrapped_codes: HashMap::new(),
            details_open: HashMap::new(),
            task_overrides: HashMap::new(),
            lb_open: false,
            lb_src: String::new(),
            lb_alt: String::new(),
            lb_trigger_key: String::new(),
            lb_zoom: 1.0,
            lb_pan: [0.0, 0.0],
            measured_width: None,
        }
    }
}

pub(crate) struct MarkdownRenderSpec {
    pub(crate) key: String,
    pub(crate) source: String,
    pub(crate) variant: MarkdownVariant,
    pub(crate) typography: MarkdownTypography,
    pub(crate) code_variant: BlockVariant,
    pub(crate) full_featured_code_block: bool,
    pub(crate) wrap_code: bool,
    pub(crate) scroll_wide: bool,
    pub(crate) animated: bool,
    pub(crate) streaming_motion: bool,
    pub(crate) reveal: f32,
    pub(crate) reveal_unit: MarkdownRevealUnit,
    pub(crate) selectable: bool,
    pub(crate) copy_source: bool,
    pub(crate) enable_latex: bool,
    pub(crate) enable_mermaid: bool,
    pub(crate) enable_alerts: bool,
    pub(crate) enable_details: bool,
    pub(crate) enable_footnotes: bool,
    pub(crate) enable_image_preview: bool,
    pub(crate) enable_link_icons: bool,
    pub(crate) math_scale: f32,
    pub(crate) max_width: Option<f32>,
    pub(crate) mermaid_theme: MermaidTheme,
    pub(crate) mermaid_variant: MermaidVariant,
    pub(crate) dialect: Dialect,
    pub(crate) highlighter: Option<Highlighter>,
    pub(crate) search_highlight: Option<(String, MdCase)>,
    pub(crate) citations: Vec<MarkdownCitation>,
    pub(crate) image_resolver: Option<super::MarkdownImageResolver>,
    pub(crate) interactive_tasks: bool,
    pub(crate) on_link: Option<MarkdownLinkWireFn>,
    pub(crate) on_task: Option<MarkdownTaskWireFn>,
    pub(crate) on_copy_code: Option<MarkdownCopyCodeFn>,
    pub(crate) on_citation_click: Option<MarkdownCitationClickFn>,
    pub(crate) on_image_preview_change: Option<MarkdownPreviewChangeFn>,
    pub(crate) custom_render: Option<MarkdownCustomRenderFn>,
    pub(crate) components: MarkdownComponents,
    pub(crate) parts: PartModifiers<MarkdownPart>,
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn alert_palette(
    kind: MarkdownAlertKind,
    ant: &antd_tokens::theme::AntTheme,
    loc: &crate::locale::MarkdownLocale,
) -> (Color, Color, &'static rune::Icon, String) {
    match kind {
        MarkdownAlertKind::Note => (
            ant.info.text,
            ant.info.bg,
            &core_icons::INFO_CIRCLE,
            loc.alert_note.clone(),
        ),
        MarkdownAlertKind::Tip => (
            ant.success.text,
            ant.success.bg,
            &core_icons::BULB,
            loc.alert_tip.clone(),
        ),
        MarkdownAlertKind::Important => {
            let accent = if ant.dark {
                Color::srgb(0xB37FEB)
            } else {
                Color::srgb(0x722ED1)
            };
            (
                accent,
                accent.alpha(if ant.dark { 0.14 } else { 0.08 }),
                &core_icons::INFO_CIRCLE,
                loc.alert_important.clone(),
            )
        }
        MarkdownAlertKind::Warning => (
            if ant.dark {
                ant.warning.text
            } else {
                ant.warning.steps[8]
            },
            ant.warning.bg,
            &core_icons::WARNING,
            loc.alert_warning.clone(),
        ),
        MarkdownAlertKind::Caution => (
            if ant.dark {
                ant.error.text
            } else {
                ant.error.steps[7]
            },
            ant.error.bg,
            &core_icons::CLOSE_CIRCLE,
            loc.alert_caution.clone(),
        ),
    }
}

// Private builder populating MarkdownFenceCtx from parsed fence metadata.
#[allow(clippy::too_many_arguments)]
fn make_fence_ctx<'a>(
    key: String,
    index: usize,
    language: &'a str,
    meta: Option<&'a FenceInfoMeta>,
    source: &'a str,
    open: bool,
    streaming: bool,
    full_featured: bool,
    variant: BlockVariant,
    available_width: Option<f32>,
) -> MarkdownFenceCtx<'a> {
    let info = meta
        .map(|m| m.raw_info.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(language);
    let title = meta.and_then(|m| m.title.as_deref());
    MarkdownFenceCtx {
        key,
        index,
        language,
        info,
        title,
        source,
        open,
        streaming,
        full_featured,
        variant,
        available_width,
    }
}

// Private code-block chrome builder sharing render options and modifier hooks.
#[allow(clippy::too_many_arguments)]
fn build_code_frame(
    cx: &UiCtx,
    root_key: &str,
    seg_tag: &str,
    block_idx: usize,
    is_diff: bool,
    language: Option<&str>,
    fence_title: Option<&str>,
    source: &str,
    card: El,
    wrapped: bool,
    open: bool,
    full_featured: bool,
    code_variant: BlockVariant,
    on_copy: Option<MarkdownCopyCodeFn>,
    components: &MarkdownComponents,
    parts: &PartModifiers<MarkdownPart>,
) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let store = cx.store();
    let scope = cx.scope().to_owned();

    let kind_tag = if is_diff { "diff" } else { "code" };
    let block_id = format!("{kind_tag}-{seg_tag}-{block_idx}");
    let block_key = format!("{root_key}/{block_id}");
    let lang_label = language
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .unwrap_or(if is_diff { "diff" } else { "text" })
        .to_owned();
    let title = format_block_title(&lang_label, fence_title);
    let icon_src = if is_diff || fence_title.is_some() {
        &core_icons::FILE_TEXT
    } else {
        &core_icons::CODE
    };

    let mut chrome = BlockChrome::new(block_key.clone(), title)
        .variant(code_variant)
        .full_featured(full_featured)
        .icon(icon_src)
        .language_badge(lang_label.clone())
        .copy_text(source.to_owned())
        .body(card);

    if let Some(cb) = on_copy {
        let lang_for_cb = lang_label.clone();
        chrome = chrome.on_copy_any(Rc::new(move |sa, content, tx| {
            cb(sa, &lang_for_cb, content, tx);
        }));
    }

    if !is_diff {
        let st = store.clone();
        let sc = scope;
        let rk = root_key.to_owned();
        let bid = block_id.clone();
        let next_wrap = !wrapped;
        let wrap_h = TxHandler::from_erased(move |_, _| {
            st.update(&sc, &rk, MarkdownUiState::default, |s| {
                s.wrapped_codes.insert(bid.clone(), next_wrap);
            });
        });
        let wrap_btn = block_icon_button(
            cx,
            format!("{block_key}/wrap"),
            if wrapped {
                loc.unwrap_lines.clone()
            } else {
                loc.wrap_lines.clone()
            },
            &core_icons::COLUMN_WIDTH,
            wrapped.then_some(ant.primary.base),
            wrap_h,
        );
        chrome = chrome.extra_action(wrap_btn);
    }

    if let Some(actions_cb) = components.code_actions_ref().cloned() {
        let bk = block_key.clone();
        let lang_m = lang_label.clone();
        let title_m = fence_title.map(str::to_owned);
        let src_m = source.to_owned();
        chrome = chrome.actions_render(move |actx, inner_cx| {
            let meta = MarkdownCodeMeta {
                key: &bk,
                language: &lang_m,
                title: title_m.as_deref(),
                source: &src_m,
                is_diff,
                wrapped,
                open,
            };
            actions_cb(&meta, actx, inner_cx)
        });
    }

    if let Some(body_cb) = components.code_body_ref().cloned() {
        let bk = block_key;
        let lang_m = lang_label;
        let title_m = fence_title.map(str::to_owned);
        let src_m = source.to_owned();
        chrome = chrome.body_render(move |bctx, inner_cx| {
            let meta = MarkdownCodeMeta {
                key: &bk,
                language: &lang_m,
                title: title_m.as_deref(),
                source: &src_m,
                is_diff,
                wrapped,
                open,
            };
            body_cb(&meta, bctx, inner_cx)
        });
    }

    let built = chrome.build(cx);
    parts.apply_part(MarkdownPart::CodeBlock, built, ant)
}

fn build_sub_markdown(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    seg_tag: &str,
    text_src: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
) -> El {
    let ant = cx.theme();
    let root_key = spec.key.clone();
    let seg_key = format!("{root_key}/seg-{seg_tag}");
    let seg_tag_owned = seg_tag.to_owned();
    let fence_infos = Rc::new(extract_fence_infos(text_src));

    let mut md = rune_kit_core::Markdown::new(text_src)
        .key(seg_key)
        .dialect(spec.dialect)
        .streaming(spec.animated && is_last_seg)
        .streaming_motion(spec.streaming_motion)
        .reveal(if is_last_seg { spec.reveal } else { -1.0 })
        .reveal_unit(match spec.reveal_unit {
            MarkdownRevealUnit::Word => rune::RevealUnit::Word,
            MarkdownRevealUnit::Grapheme => rune::RevealUnit::Grapheme,
        })
        .selectable(spec.selectable)
        .copy_source(spec.copy_source)
        .scroll_wide(spec.scroll_wide)
        .wrap_code(spec.wrap_code);

    if let Some(h) = &spec.highlighter {
        md = md.highlighter(h.clone());
    }

    if let Some((query, case)) = &spec.search_highlight
        && !query.is_empty()
    {
        let ranges = rune_kit_core::markdown::find_with(text_src, query, *case, spec.dialect);
        md = md.highlights(ranges);
    }

    // Apply interactive task overrides from WidgetStore via InputTransform (works everywhere,
    // including inside `<details>`, alerts, and custom tags).
    if spec.interactive_tasks {
        let overrides: Vec<(usize, bool)> = ui_state
            .task_overrides
            .iter()
            .filter_map(|((s, off), &checked)| (s == seg_tag).then_some((*off, checked)))
            .collect();
        if !overrides.is_empty() {
            let mut key_hash = DefaultHasher::new();
            let mut sorted = overrides;
            sorted.sort_by_key(|&(off, _)| off);
            sorted.hash(&mut key_hash);
            let tf_key = key_hash.finish();
            md = md.input_transform(
                InputTransform::new(move |slice| {
                    let mut edits = Vec::new();
                    for &(off, checked) in &sorted {
                        if slice.as_bytes().get(off) == Some(&b'[')
                            && slice.as_bytes().get(off + 2) == Some(&b']')
                            && let Some(ch) = slice.get(off + 1..off + 2)
                        {
                            let want = if checked { "x" } else { " " };
                            if ch != want {
                                edits.push(InputEdit::new(off + 1..off + 2, want));
                            }
                        }
                    }
                    edits
                })
                .key(tf_key),
            );
        }
    }

    // Configure per-segment renderers: Mermaid / custom diagram override, custom fences &
    // placeholders, and optional LaTeX overrides or disabling.
    let mut renderers = MarkdownRenderers::new();
    {
        let mmd_cx = cx.clone();
        let mmd_rk = root_key.clone();
        let mmd_seg = seg_tag_owned.clone();
        let mmd_theme = spec.mermaid_theme;
        let mmd_variant = spec.mermaid_variant;
        let mmd_code_variant = spec.code_variant;
        let mmd_full = spec.full_featured_code_block;
        let mmd_max_w = spec.max_width;
        let mmd_enable = spec.enable_mermaid;
        let mmd_infos = Rc::clone(&fence_infos);
        let custom_diag = spec.components.diagram_renderer_ref().cloned();
        let copy_cb = spec.on_copy_code.clone();
        let fallback_code_size = (spec.typography.font_size * 0.875).clamp(11.0, 16.0);
        let fallback_font = TextStyle {
            size: fallback_code_size,
            weight: 400.0,
            line_height: (fallback_code_size * 1.58).round(),
            family: rune::Family::Mono,
            ..ant.font_base()
        };
        let fallback_text_color = ant.color_text;

        renderers = renderers.with_diagram(move |src, fctx| {
            let avail = fctx.available_width.or(mmd_max_w).unwrap_or(680.0);
            let mmd_key = format!("{mmd_rk}/seg-{mmd_seg}/mmd-{}", fctx.index);
            let meta = mmd_infos.source_infos.get(fctx.index);
            if let Some(cb) = &custom_diag {
                let ctx = make_fence_ctx(
                    mmd_key,
                    fctx.index,
                    fctx.language,
                    meta,
                    src,
                    fctx.open,
                    fctx.streaming,
                    mmd_full,
                    mmd_code_variant,
                    Some(avail),
                );
                return cb(&ctx, &mmd_cx);
            }
            if mmd_enable {
                // Avoid flashing an empty Mermaid header bar while an open fence awaits its first
                // complete drawable diagram line during live streaming.
                if fctx.streaming && fctx.open {
                    let prefix = crate::mermaid::complete_streaming_prefix(src);
                    if prefix.is_empty()
                        || (!crate::mermaid::is_mermaid_supported(prefix)
                            && rune_mermaid::may_draw(prefix))
                    {
                        return Some(
                            col()
                                .key(format!("{mmd_key}/hold"))
                                .w_full()
                                .transition(Transition::none()),
                        );
                    }
                }
                let built = if fctx.streaming && fctx.open {
                    let mut mmd = Mermaid::new(mmd_key, src)
                        .theme(mmd_theme)
                        .variant(mmd_variant)
                        .full_featured(mmd_full)
                        .exportable(true)
                        .previewable(true)
                        .max_width(avail)
                        .animated(true);
                    if let Some(title) = meta.and_then(|m| m.title.as_deref()) {
                        mmd = mmd.file_name(title);
                    }
                    mmd.build(&mmd_cx)
                } else {
                    let block_cx = mmd_cx.with_scope(&mmd_key);
                    let rev = block_cx.store().scope_revision(block_cx.scope());
                    let mut h = DefaultHasher::new();
                    src.hash(&mut h);
                    let src_hash = h.finish();
                    let title_opt = meta.and_then(|m| m.title.as_deref()).map(str::to_owned);
                    let theme_ref = block_cx.theme();
                    let deps = (
                        (
                            src_hash,
                            src.len(),
                            mmd_theme,
                            mmd_variant,
                            mmd_full,
                            avail.to_bits(),
                            crate::mermaid::mermaid_web_ready_generation(block_cx.store()),
                        ),
                        (
                            title_opt.clone(),
                            theme_ref.dark,
                            theme_ref.density,
                            theme_ref.font_size.to_bits(),
                            theme_ref.border_radius.to_bits(),
                            block_cx.locale().lang_tag(),
                            rev,
                        ),
                    );
                    let node = block_cx.memo("diag", deps, |mcx| {
                        let mut mmd = Mermaid::new(mmd_key, src)
                            .theme(mmd_theme)
                            .variant(mmd_variant)
                            .full_featured(mmd_full)
                            .exportable(true)
                            .previewable(true)
                            .max_width(avail)
                            .animated(false);
                        if let Some(ref title) = title_opt {
                            mmd = mmd.file_name(title.as_str());
                        }
                        col().w_full().min_w(0.0).child(mmd.build(mcx))
                    });
                    block_cx.store().touch_scope(block_cx.scope());
                    node
                };
                Some(built)
            } else {
                let title = format_block_title("mermaid", meta.and_then(|m| m.title.as_deref()));
                let body = el()
                    .w_full()
                    .px(12.0)
                    .py(10.0)
                    .child(
                        text(src.to_owned())
                            .font(fallback_font)
                            .color(fallback_text_color)
                            .selectable(true)
                            .wrap(),
                    );
                let mut chrome = BlockChrome::new(mmd_key, title)
                    .variant(mmd_code_variant)
                    .full_featured(mmd_full)
                    .icon(&core_icons::CODE)
                    .language_badge("mermaid")
                    .copy_text(src.to_owned())
                    .body(body);
                if let Some(cb) = &copy_cb {
                    let cb = Rc::clone(cb);
                    chrome = chrome.on_copy_any(Rc::new(move |sa, content, tx| {
                        cb(sa, "mermaid", content, tx);
                    }));
                }
                Some(chrome.build(&mmd_cx))
            }
        });
    }

    for (lang, renderer) in spec.components.fence_entries() {
        let f_cx = cx.with_scope(cx.scope());
        let f_rk = root_key.clone();
        let f_seg = seg_tag_owned.clone();
        let f_infos = Rc::clone(&fence_infos);
        let f_full = spec.full_featured_code_block;
        let f_var = spec.code_variant;
        let f_max_w = spec.max_width;
        let cb = Rc::clone(renderer);
        renderers = renderers.with_fence(lang, move |src, fctx| {
            let meta = f_infos.source_infos.get(fctx.index);
            let ctx = make_fence_ctx(
                format!("{f_rk}/seg-{f_seg}/fence-{}", fctx.index),
                fctx.index,
                fctx.language,
                meta,
                src,
                fctx.open,
                fctx.streaming,
                f_full,
                f_var,
                fctx.available_width.or(f_max_w),
            );
            cb(&ctx, &f_cx)
        });
    }

    for (lang, placeholder) in spec.components.placeholder_entries() {
        let p_cx = cx.with_scope(cx.scope());
        let p_rk = root_key.clone();
        let p_seg = seg_tag_owned.clone();
        let p_infos = Rc::clone(&fence_infos);
        let p_full = spec.full_featured_code_block;
        let p_var = spec.code_variant;
        let p_max_w = spec.max_width;
        let cb = Rc::clone(placeholder);
        renderers = renderers.with_fence_placeholder(lang, move |src, fctx| {
            let meta = p_infos.source_infos.get(fctx.index);
            let ctx = make_fence_ctx(
                format!("{p_rk}/seg-{p_seg}/fence-ph-{}", fctx.index),
                fctx.index,
                fctx.language,
                meta,
                src,
                fctx.open,
                fctx.streaming,
                p_full,
                p_var,
                fctx.available_width.or(p_max_w),
            );
            cb(&ctx, &p_cx)
        });
    }

    if !spec.enable_latex {
        renderers = renderers
            .with_math(|_, _| None)
            .with_inline_math(|_, _| None);
    } else {
        if let Some(math_cb) = spec.components.math_renderer_ref().cloned() {
            let m_cx = cx.with_scope(cx.scope());
            let m_rk = root_key.clone();
            let m_seg = seg_tag_owned.clone();
            let m_infos = Rc::clone(&fence_infos);
            let m_full = spec.full_featured_code_block;
            let m_var = spec.code_variant;
            let m_max_w = spec.max_width;
            renderers = renderers.with_math(move |src, fctx| {
                let meta = m_infos.source_infos.get(fctx.index);
                let ctx = make_fence_ctx(
                    format!("{m_rk}/seg-{m_seg}/math-{}", fctx.index),
                    fctx.index,
                    fctx.language,
                    meta,
                    src,
                    fctx.open,
                    fctx.streaming,
                    m_full,
                    m_var,
                    fctx.available_width.or(m_max_w),
                );
                math_cb(&ctx, &m_cx)
            });
        }
        if let Some(im_cb) = spec.components.inline_math_renderer_ref().cloned() {
            renderers = renderers.with_inline_math(move |src, ictx| {
                let ctx = MarkdownInlineMathCtx {
                    source: src,
                    display_style: false,
                    font_size: ictx.font.size,
                    color: ictx.ink,
                };
                im_cb(&ctx)
            });
        }
    }
    md = md.renderers(renderers);

    // Code wrap override map from WidgetStore.
    {
        let wraps = ui_state.wrapped_codes.clone();
        let default_wrap = spec.wrap_code;
        let seg_for_wrap = seg_tag_owned.clone();
        let mut wh = DefaultHasher::new();
        let mut entries: Vec<_> = wraps.iter().collect();
        entries.sort_by_key(|(k, _)| k.as_str());
        (default_wrap, &seg_for_wrap, entries).hash(&mut wh);
        let wrap_sig = wh.finish();
        md = md.code_wrap_key(wrap_sig).code_wrap(move |idx, _src| {
            let bid = format!("code-{seg_for_wrap}-{idx}");
            wraps.get(&bid).copied().unwrap_or(default_wrap)
        });
    }

    // Code & diff chrome frames built on the universal `BlockChrome` base. Intentionally omit
    // `code_frame_key` so `BlockChrome` reacts directly to `WidgetStore` and caller closures while
    // `rune-kit-core` still caches the inner syntax-highlighted `code_card`!
    {
        let cf_cx = cx.with_scope(cx.scope());
        let cf_rk = root_key.clone();
        let cf_seg = seg_tag_owned.clone();
        let cf_infos = Rc::clone(&fence_infos);
        let cf_full = spec.full_featured_code_block;
        let cf_var = spec.code_variant;
        let cf_cb = spec.on_copy_code.clone();
        let cf_comps = spec.components.clone();
        let cf_parts = spec.parts.clone();
        md = md.code_frame(move |card, c| {
            let title = cf_infos
                .source_infos
                .get(c.index)
                .and_then(|m| m.title.as_deref());
            build_code_frame(
                &cf_cx,
                &cf_rk,
                &cf_seg,
                c.index,
                false,
                c.language,
                title,
                c.source,
                card,
                c.wrapped,
                c.open,
                cf_full,
                cf_var,
                cf_cb.clone(),
                &cf_comps,
                &cf_parts,
            )
        });
    }
    {
        let df_cx = cx.with_scope(cx.scope());
        let df_rk = root_key.clone();
        let df_seg = seg_tag_owned.clone();
        let df_infos = Rc::clone(&fence_infos);
        let df_full = spec.full_featured_code_block;
        let df_var = spec.code_variant;
        let df_cb = spec.on_copy_code.clone();
        let df_comps = spec.components.clone();
        let df_parts = spec.parts.clone();
        md = md.diff_frame(move |card, d| {
            let title = df_infos
                .diff_infos
                .get(d.index)
                .and_then(|m| m.title.as_deref());
            build_code_frame(
                &df_cx,
                &df_rk,
                &df_seg,
                d.index,
                true,
                Some("diff"),
                title,
                d.source,
                card,
                false,
                d.open,
                df_full,
                df_var,
                df_cb.clone(),
                &df_comps,
                &df_parts,
            )
        });
    }

    // Inline rounded pill badges for footnotes and citations.
    let pill_bg = ant.color_fill_secondary;
    let pill_fg = ant.color_text_secondary;
    let pill_border = ant.color_border_secondary;
    let mut pill_h = DefaultHasher::new();
    ant.dark.hash(&mut pill_h);
    md = md.link_pill_key(pill_h.finish()).link_pill(move |url| {
        if url.starts_with("#__md_fn_") || url.starts_with("#__md_cite_") {
            Some((
                rune::PillStyle::new()
                    .bg(pill_bg)
                    .fg(pill_fg)
                    .ring(pill_border, 1.0)
                    .radius(999.0)
                    .pad_x(5.0)
                    .margin_x(2.0),
                None,
            ))
        } else {
            None
        }
    });

    if let Some(link_wire) = &spec.on_link {
        md = link_wire(md, cx.store(), cx.scope(), &root_key);
    }
    if let Some(task_wire) = &spec.on_task {
        md = task_wire(md, cx.store(), cx.scope(), &root_key, &seg_tag_owned);
    }

    // Image resolution (caller resolver + data:image/* + local file paths) & lightbox trigger.
    let img_cx = cx.with_scope(cx.scope());
    let img_cache_key = format!("{root_key}/__media");
    let custom_res = spec.image_resolver.clone();
    let img_scale = spec.math_scale.max(1.0);
    md = md.images(move |src| {
        resolve_image_cached(&img_cx, &img_cache_key, src, custom_res.as_ref(), img_scale)
    });

    if spec.enable_image_preview {
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();
        let rk = root_key;
        let cb = spec.on_image_preview_change.clone();
        let loc_preview = cx
            .locale_ext::<crate::locale::DesktopLocale>()
            .markdown
            .preview_image
            .clone();
        md = md.image_frame(move |img_el, frame| {
            let src_owned = frame.src.to_owned();
            let alt_owned = frame.alt.to_owned();
            let trig_key = format!("{rk}/img-{:x}", hash_str(&src_owned));
            let st = store.clone();
            let sc = scope.clone();
            let k = rk.clone();
            let tk = trig_key.clone();
            let f_cb = cb.clone();
            let open_h = TxHandler::from_erased(move |sa, tx| {
                st.update(&sc, &k, MarkdownUiState::default, |s| {
                    s.lb_open = true;
                    s.lb_src = src_owned.clone();
                    s.lb_alt = alt_owned.clone();
                    s.lb_trigger_key = tk.clone();
                    s.lb_zoom = 1.0;
                    s.lb_pan = [0.0, 0.0];
                });
                if let Some(f) = &f_cb {
                    f(sa, true, tx);
                }
            });
            let nat_w = frame
                .image
                .intrinsic_size()
                .map(|[w, _]| w)
                .or_else(|| frame.image.size().map(|[w, _]| w as f32))
                .unwrap_or(512.0)
                .max(16.0);
            img_el
                .key(trig_key)
                .role("button")
                .label(if frame.alt.is_empty() {
                    loc_preview.clone()
                } else {
                    format!("{}: {}", loc_preview, frame.alt)
                })
                .max_w(nat_w)
                .cursor(Cursor::ZoomIn)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(open_h)
        });
    }

    md.render(md_style)
}

// Private recursive nested-markdown renderer threading document render context.
#[allow(clippy::too_many_arguments)]
fn render_nested_markdown(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    parent_tag: &str,
    raw_src: &str,
    ref_defs_block: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
    depth: usize,
) -> El {
    let ant = cx.theme();
    if depth >= MAX_TAG_DEPTH {
        return el().w_full().padding(8.0).child(
            text(raw_src.to_owned())
                .font(ant.font_sm())
                .color(ant.color_text_secondary)
                .selectable(true)
                .wrap(),
        );
    }
    let with_defs = with_ref_defs(raw_src, ref_defs_block);
    let custom_tags = spec.components.registered_tags();
    let nested = segment_document(
        &with_defs,
        SegmentConfig {
            cite_count: spec.citations.len(),
            enable_alerts: spec.enable_alerts,
            allow_custom_alerts: spec.components.has_custom_alert_renderer(),
            custom_tags: &custom_tags,
            enable_details: spec.enable_details,
            enable_footnotes: false,
        },
    );
    let count = nested.segments.len();
    if count == 1
        && let DocSegment::Markdown(only) = &nested.segments[0]
    {
        return build_sub_markdown(cx, spec, md_style, parent_tag, only, ui_state, is_last_seg);
    }
    let mut stack = col().w_full().min_w(0.0).gap(if matches!(spec.variant, MarkdownVariant::Chat) {
        8.0
    } else {
        12.0
    });
    for (i, seg) in nested.segments.iter().enumerate() {
        let seg_tag = format!("{parent_tag}-{i}");
        let el_seg = render_segment(
            cx,
            spec,
            md_style,
            &seg_tag,
            seg,
            &nested.ref_defs_block,
            ui_state,
            is_last_seg && i + 1 == count,
            depth + 1,
        );
        stack = stack.child(el_seg);
    }
    stack
}

// Private GFM alert segment builder threading render spec and nesting state.
#[allow(clippy::too_many_arguments)]
fn build_alert_segment(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    seg_tag: &str,
    kind_tag: &str,
    kind: Option<MarkdownAlertKind>,
    title: Option<&str>,
    body: &str,
    ref_defs_block: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
    depth: usize,
) -> El {
    let ant = cx.theme();
    let alert_key = format!("{}/alert-{seg_tag}", spec.key);

    if let Some(custom_cb) = spec.components.alert_renderer_ref() {
        let render_body_fn = |src: &str, inner_cx: &UiCtx| {
            render_nested_markdown(
                inner_cx,
                spec,
                md_style,
                &format!("{seg_tag}-ab"),
                src,
                ref_defs_block,
                ui_state,
                is_last_seg,
                depth + 1,
            )
        };
        let ctx = MarkdownAlertCtx {
            key: alert_key.clone(),
            kind_tag,
            kind,
            title,
            body,
            streaming: spec.animated && is_last_seg,
            render_body_fn: &render_body_fn,
        };
        if let Some(custom_el) = custom_cb(&ctx, cx) {
            return spec.parts.apply_part(MarkdownPart::Alert, custom_el, ant);
        }
    }

    let std_kind = kind.unwrap_or(MarkdownAlertKind::Note);
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let (accent, bg, glyph, default_title) = alert_palette(std_kind, ant, loc);
    let heading = title.unwrap_or(default_title.as_str()).to_owned();

    let mut card = col()
        .key(alert_key)
        .role("note")
        .label(heading.clone())
        .w_full()
        .px(14.0)
        .py(10.0)
        .gap(6.0)
        .radius(ant.border_radius)
        .clip_rounded(ant.border_radius)
        .fill(bg)
        .border_sides([1.0, 1.0, 1.0, 4.0], accent)
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(AntIcon::new(glyph).size(15.0).color(accent).build(cx))
                .child(text(heading).font(ant.font_strong()).color(accent)),
        );
    if !body.trim().is_empty() {
        let inner = render_nested_markdown(
            cx,
            spec,
            md_style,
            seg_tag,
            body,
            ref_defs_block,
            ui_state,
            is_last_seg,
            depth,
        );
        card = card.child(inner);
    }
    spec.parts.apply_part(MarkdownPart::Alert, card, ant)
}

// Private custom HTML/details tag segment builder threading render spec and nesting state.
#[allow(clippy::too_many_arguments)]
fn build_tag_segment(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    seg_tag: &str,
    tag: &str,
    attrs: &BTreeMap<String, String>,
    summary: Option<&str>,
    body: &str,
    unclosed: bool,
    ref_defs_block: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
    depth: usize,
) -> El {
    let ant = cx.theme();
    let tag_key = format!("{}/tag-{seg_tag}", spec.key);

    if let Some(tag_cb) = spec.components.tag_renderer_for(tag) {
        let render_inner_fn = |src: &str, inner_cx: &UiCtx| {
            render_nested_markdown(
                inner_cx,
                spec,
                md_style,
                &format!("{seg_tag}-t"),
                src,
                ref_defs_block,
                ui_state,
                is_last_seg,
                depth + 1,
            )
        };
        let ctx = MarkdownTagCtx {
            key: tag_key,
            tag,
            attrs,
            summary,
            inner: body,
            unclosed,
            streaming: spec.animated && is_last_seg,
            render_inner_fn: &render_inner_fn,
        };
        return tag_cb(&ctx, cx);
    }

    // Default built-in `<details>` disclosure renderer with rounded clipping.
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let default_open = attrs
        .get("open")
        .is_some_and(|v| !v.eq_ignore_ascii_case("false") && v != "0");
    let is_open = ui_state
        .details_open
        .get(seg_tag)
        .copied()
        .unwrap_or(default_open || unclosed);
    let label = summary.unwrap_or(loc.details_summary.as_str()).to_owned();

    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let rk = spec.key.clone();
    let seg_owned = seg_tag.to_owned();
    let toggle_h = TxHandler::from_erased(move |_, _| {
        store.update(&scope, &rk, MarkdownUiState::default, |s| {
            let cur = s
                .details_open
                .get(&seg_owned)
                .copied()
                .unwrap_or(default_open || unclosed);
            s.details_open.insert(seg_owned.clone(), !cur);
        });
    });

    let header = row()
        .key(format!("{}/details-{seg_tag}-summary", spec.key))
        .role("button")
        .label(label.clone())
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .fill(ant.color_fill_alter)
        .hover_fill(ant.color_fill_secondary)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .press_on_return()
        .on_press(toggle_h)
        .child(
            AntIcon::new(if is_open {
                &core_icons::DOWN
            } else {
                &core_icons::RIGHT
            })
            .size(12.0)
            .color(ant.color_text_secondary)
            .build(cx),
        )
        .child(
            text(label)
                .font(ant.font_strong())
                .color(ant.color_text)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        );

    let radius = ant.border_radius_lg;
    let mut card = col()
        .key(format!("{}/details-{seg_tag}", spec.key))
        .w_full()
        .radius(radius)
        .clip_rounded(radius)
        .fill(ant.color_bg_container)
        .border(1.0, ant.color_border_secondary)
        .child(header);
    if is_open && !body.trim().is_empty() {
        let inner = col()
            .w_full()
            .px(14.0)
            .py(10.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], ant.color_split)
            .child(render_nested_markdown(
                cx,
                spec,
                md_style,
                seg_tag,
                body,
                ref_defs_block,
                ui_state,
                is_last_seg,
                depth,
            ));
        card = card.child(inner);
    }
    spec.parts.apply_part(MarkdownPart::Details, card, ant)
}

// Private GFM table segment builder with copy-as-TSV action wiring.
#[allow(clippy::too_many_arguments)]
fn build_table_segment(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    seg_tag: &str,
    raw: &str,
    tsv: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
) -> El {
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let block_id = format!("table-{seg_tag}");
    let is_copied = ui_state.copied_table.as_deref() == Some(block_id.as_str());

    let host = cx.host().clone();
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let rk = spec.key.clone();
    let bid_for_copy = block_id.clone();
    let tsv_owned = tsv.to_owned();
    let on_copy_cb = spec.on_copy_code.clone();
    let copy_h = TxHandler::from_erased(move |sa, tx| {
        let _ = host.request_write_clipboard(&tsv_owned, tx);
        store.update(&scope, &rk, MarkdownUiState::default, |s| {
            s.copied_table = Some(bid_for_copy.clone());
        });
        if let Some(cb) = &on_copy_cb {
            cb(sa, "tsv", &tsv_owned, tx);
        }
    });

    let copy_btn = block_icon_button(
        cx,
        format!("{}/{block_id}/copy", spec.key),
        if is_copied {
            loc.copied.clone()
        } else {
            loc.copy_table.clone()
        },
        if is_copied {
            &core_icons::CHECK
        } else {
            &core_icons::COPY
        },
        is_copied.then_some(ant.success.base),
        copy_h,
    );

    let fade = if ant.motion {
        Anim::from(Curve::tween(0.18, Easing::EASE_IN_OUT))
    } else {
        Anim::INSTANT
    };
    let pill_bg = if ant.dark {
        Color::BLACK.alpha(0.45)
    } else {
        ant.color_bg_container.alpha(0.92)
    };
    let floating_copy = row()
        .key(format!("{}/{block_id}/actions", spec.key))
        .pin(None, Some(6.0), Some(6.0), None)
        .px(2.0)
        .py(2.0)
        .radius(ant.border_radius_sm)
        .fill(pill_bg)
        .border(1.0, ant.color_border_secondary.alpha(0.55))
        .group_opacity(if is_copied { 1.0 } else { 0.0 }, 1.0)
        .group_motion(fade, fade)
        .child(copy_btn);

    // `rune-kit-core` already scrolls wide tables horizontally when `scroll_wide(true)`; do not
    // add a redundant outer `.scroll_x()`.
    let table_el = build_sub_markdown(cx, spec, md_style, seg_tag, raw, ui_state, is_last_seg);
    let mut card = col()
        .key(format!("{}/{block_id}", spec.key))
        .w_full()
        .min_w(0.0)
        .hover_group_pointer()
        .child(table_el)
        .child(floating_copy);

    if is_copied {
        let st = cx.store().clone();
        let sc = cx.scope().to_owned();
        let rk = spec.key.clone();
        card = card.on_hover_change_any(move |entered, tx| {
            if !entered {
                st.update(&sc, &rk, MarkdownUiState::default, |s| {
                    s.copied_table = None;
                });
            } else {
                tx.live_only();
            }
        });
    }

    spec.parts.apply_part(MarkdownPart::Table, card, ant)
}

#[allow(clippy::too_many_arguments)]
fn render_segment(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    md_style: &rune_kit_core::MarkdownStyle,
    seg_tag: &str,
    seg: &DocSegment,
    ref_defs_block: &str,
    ui_state: &MarkdownUiState,
    is_last_seg: bool,
    depth: usize,
) -> El {
    match seg {
        DocSegment::Markdown(md_src) => {
            build_sub_markdown(cx, spec, md_style, seg_tag, md_src, ui_state, is_last_seg)
        }
        DocSegment::Alert {
            kind_tag,
            kind,
            title,
            body,
        } => build_alert_segment(
            cx,
            spec,
            md_style,
            seg_tag,
            kind_tag,
            *kind,
            title.as_deref(),
            body,
            ref_defs_block,
            ui_state,
            is_last_seg,
            depth,
        ),
        DocSegment::Tag {
            tag,
            attrs,
            summary,
            body,
            unclosed,
        } => build_tag_segment(
            cx,
            spec,
            md_style,
            seg_tag,
            tag,
            attrs,
            summary.as_deref(),
            body,
            *unclosed,
            ref_defs_block,
            ui_state,
            is_last_seg,
            depth,
        ),
        DocSegment::Table { raw, tsv } => {
            build_table_segment(cx, spec, md_style, seg_tag, raw, tsv, ui_state, is_last_seg)
        }
    }
}

fn build_citations_section(cx: &UiCtx, spec: &MarkdownRenderSpec) -> Option<El> {
    if spec.citations.is_empty() {
        return None;
    }
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let mut cards = row().w_full().flex_wrap().gap(8.0);
    for (idx, cite) in spec.citations.iter().enumerate() {
        let num = idx + 1;
        let host_label = cite
            .domain
            .clone()
            .or_else(|| {
                cite.url
                    .split("://")
                    .nth(1)
                    .and_then(|s| s.split('/').next())
                    .map(str::to_owned)
            })
            .unwrap_or_default();
        let cb = spec.on_citation_click.clone();
        let cite_owned = cite.clone();
        let host = cx.host().clone();
        let on_press = TxHandler::from_erased(move |sa, tx| {
            if let Some(f) = &cb {
                f(sa, &cite_owned, tx);
            } else {
                let _ = host.request_write_clipboard(&cite_owned.url, tx);
            }
        });
        let card = col()
            .key(format!("{}/cite-card-{num}", spec.key))
            .role("button")
            .label(format!("[{num}] {}", cite.title))
            .min_w(168.0)
            .max_w(260.0)
            .padding(10.0)
            .gap(4.0)
            .radius(ant.border_radius_lg)
            .fill(ant.color_bg_container)
            .border(1.0, ant.color_border_secondary)
            .hover_fill(ant.color_fill_alter)
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(on_press)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .gap(6.0)
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                AntIcon::new(&core_icons::GLOBAL)
                                    .size(12.0)
                                    .color(ant.color_text_tertiary)
                                    .build(cx),
                            )
                            .child(
                                text(host_label)
                                    .font(ant.font_sm())
                                    .color(ant.color_text_tertiary)
                                    .truncate(),
                            ),
                    )
                    .child(
                        el().px(5.0)
                            .py(1.0)
                            .radius(999.0)
                            .fill(ant.color_fill_secondary)
                            .child(
                                text(num.to_string())
                                    .font(ant.font_tabular(11.0))
                                    .color(ant.color_text_secondary),
                            ),
                    ),
            )
            .child(
                text(cite.title.clone())
                    .font(ant.font_sm())
                    .color(ant.color_text)
                    .truncate(),
            );
        let card = if let Some(alt) = &cite.snippet
            && !alt.is_empty()
        {
            card.child(
                text(alt.clone())
                    .font(ant.font_sm())
                    .color(ant.color_text_secondary)
                    .truncate(),
            )
        } else {
            card
        };
        cards = cards.child(card);
    }

    let section = col()
        .key(format!("{}/citations", spec.key))
        .w_full()
        .gap(8.0)
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], ant.color_split)
        .child(
            text(loc.footnotes_title.clone())
                .font(ant.font_sm())
                .color(ant.color_text_secondary),
        )
        .child(cards);
    Some(spec.parts.apply_part(MarkdownPart::Citations, section, ant))
}

fn build_footnotes_section(
    cx: &UiCtx,
    spec: &MarkdownRenderSpec,
    footnotes: &[FootnoteDef],
    show_title: bool,
) -> Option<El> {
    if footnotes.is_empty() {
        return None;
    }
    let ant = cx.theme();
    let loc = &cx.locale_ext::<crate::locale::DesktopLocale>().markdown;
    let mut items = col().w_full().gap(6.0);
    for def in footnotes {
        items = items.child(
            row()
                .key(format!("{}/fn-{}", spec.key, def.index))
                .w_full()
                .gap(8.0)
                .items_start()
                .child(
                    el().px(6.0)
                        .py(1.0)
                        .radius(999.0)
                        .fill(ant.color_fill_secondary)
                        .border(1.0, ant.color_border_secondary)
                        .child(
                            text(def.index.to_string())
                                .font(ant.font_tabular(11.0))
                                .color(ant.color_text_secondary),
                        ),
                )
                .child(
                    text(def.text.clone())
                        .font(ant.font_sm())
                        .color(ant.color_text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                ),
        );
    }
    let mut section = col()
        .key(format!("{}/footnotes", spec.key))
        .w_full()
        .gap(6.0)
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], ant.color_split);
    if show_title {
        section = section.child(
            text(loc.footnotes_title.clone())
                .font(ant.font_sm())
                .color(ant.color_text_secondary),
        );
    }
    let section = section.child(items);
    Some(spec.parts.apply_part(MarkdownPart::Footnotes, section, ant))
}

/// Top-level render entrypoint for [`super::Markdown`] and [`super::SyntaxMarkdown`].
pub(crate) fn render_markdown(cx: &UiCtx, spec: MarkdownRenderSpec) -> El {
    let ant = cx.theme();
    let store = cx.store();
    let scope = cx.scope().to_owned();

    if spec.enable_latex {
        let _ = ensure_math_client(store);
    }

    let ui_state = store
        .get::<MarkdownUiState>(&scope, &spec.key)
        .unwrap_or_default();
    let avail_w = spec.max_width.or(ui_state.measured_width);
    let md_style = build_markdown_style(
        ant,
        spec.variant,
        spec.typography,
        spec.code_variant,
        avail_w,
        spec.math_scale,
        spec.enable_link_icons,
    );

    let custom_tags = spec.components.registered_tags();
    let segmented = segment_document(
        &spec.source,
        SegmentConfig {
            cite_count: spec.citations.len(),
            enable_alerts: spec.enable_alerts,
            allow_custom_alerts: spec.components.has_custom_alert_renderer(),
            custom_tags: &custom_tags,
            enable_details: spec.enable_details,
            enable_footnotes: spec.enable_footnotes,
        },
    );

    let math_key = format!("{scope}::{}::math", spec.key);
    let _math_ver = if spec.enable_latex {
        rune_kit_core::math::version(&math_key)
    } else {
        0
    };

    let render_body = || {
        let seg_count = segmented.segments.len();
        let mut root_col = col()
            .w_full()
            .min_w(0.0)
            .gap(if matches!(spec.variant, MarkdownVariant::Chat) {
                8.0
            } else {
                12.0
            });
        for (idx, seg) in segmented.segments.iter().enumerate() {
            let is_last = idx + 1 == seg_count;
            let seg_tag = idx.to_string();
            let seg_el = render_segment(
                cx,
                &spec,
                &md_style,
                &seg_tag,
                seg,
                &segmented.ref_defs_block,
                &ui_state,
                is_last,
                0,
            );
            root_col = root_col.child(seg_el);
        }

        if let Some(cites) = build_citations_section(cx, &spec) {
            root_col = root_col.child(cites);
        }
        if let Some(fns) =
            build_footnotes_section(cx, &spec, &segmented.footnotes, spec.citations.is_empty())
        {
            root_col = root_col.child(fns);
        }
        root_col
    };

    let body = if spec.enable_latex {
        rune_kit_core::math::collect(&math_key, render_body)
    } else {
        render_body()
    };

    let body = if let Some(custom) = &spec.custom_render {
        custom(&spec.source, body, cx)
    } else {
        body
    };

    // Emit zoom/pan image preview modal when active.
    if spec.enable_image_preview
        && ui_state.lb_open
        && !ui_state.lb_src.is_empty()
        && let Some(img) = resolve_image_cached(
            cx,
            &format!("{}/__media", spec.key),
            &ui_state.lb_src,
            spec.image_resolver.as_ref(),
            spec.math_scale.max(1.0),
        )
    {
        let modal = build_image_lightbox_modal(
            cx,
            ImageLightboxArgs {
                root_key: &spec.key,
                image: &img,
                alt: &ui_state.lb_alt,
                trigger_key: &ui_state.lb_trigger_key,
                state: &ui_state,
                on_preview_change: spec.on_image_preview_change.clone(),
                parts: &spec.parts,
            },
        );
        cx.push_modal(modal);
    }

    let st_lay = store.clone();
    let sc_lay = scope;
    let k_lay = spec.key.clone();
    let anim = if ant.motion && spec.streaming_motion {
        Anim::from(Curve::tween(0.18, Easing::cubic(0.0, 0.0, 0.2, 1.0)))
    } else {
        Anim::INSTANT
    };
    let root = col()
        .key(spec.key)
        .w_full()
        .min_w(0.0)
        .transition(if ant.motion {
            Transition::opacity()
        } else {
            Transition::none()
        })
        .transition_motion(anim, anim)
        .on_layout_any(move |rect, tx| {
            let w = rect[2];
            if w > 120.0 {
                let prev = st_lay
                    .get::<MarkdownUiState>(&sc_lay, &k_lay)
                    .and_then(|s| s.measured_width);
                if prev.is_none_or(|p| (p - w).abs() > 2.0) {
                    st_lay.update(&sc_lay, &k_lay, MarkdownUiState::default, |s| {
                        s.measured_width = Some(w);
                    });
                    return;
                }
            }
            tx.live_only();
        })
        .child(body);

    spec.parts.apply_root(root, ant)
}
