//! Lightweight `Ctrl+F` in-canvas node search overlay (`1.0x`) with fuzzy matching and jump-to-center.

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::{MenuRow, MenuRowPalette};
use antd_primitives::store::WidgetStore;
use antd_primitives::theme_ext::AntThemeExt;
use rune::{
    Color, El, Key, KeyHandler, TextEdit, TextStyle, TxHandler, col, el, row, text,
};

use super::canvas::NodeGraphUiState;
use super::chrome::ensure_aa;
use super::custom::flow_nopan;
use super::model::{GraphDocument, GraphNode, GraphSelection, GraphViewport};
use crate::command_palette::fuzzy_match_score;
use crate::inline_controls::{InlineChromeSpec, build_inline_chrome, build_inline_text_input};
use crate::locale::NodeGraphLocale;

/// Returns up to 8 visible nodes matching `query` via fuzzy score across title, id, subtitle,
/// and category.
pub(crate) fn match_search_nodes<'a>(doc: &'a GraphDocument, query: &str) -> Vec<&'a GraphNode> {
    let q = query.trim();
    let visible: Vec<&GraphNode> = doc
        .nodes
        .iter()
        .filter(|n| !doc.is_node_effectively_hidden(&n.id))
        .collect();
    if q.is_empty() {
        return visible.into_iter().take(8).collect();
    }
    let mut scored: Vec<(i32, &GraphNode)> = visible
        .into_iter()
        .filter_map(|n| {
            let s1 = fuzzy_match_score(q, &n.title).map(|m| m.score + 20);
            let s2 = fuzzy_match_score(q, &n.id).map(|m| m.score + 15);
            let s3 = fuzzy_match_score(q, &n.subtitle).map(|m| m.score);
            let s4 = fuzzy_match_score(q, &n.category).map(|m| m.score);
            let best = [s1, s2, s3, s4].into_iter().flatten().max()?;
            Some((best, n))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    scored.into_iter().take(8).map(|(_, n)| n).collect()
}

/// Centers the viewport on `node` (zooming in softly to at least `0.85x`) and selects it.
pub(crate) fn jump_to_node(u: &mut NodeGraphUiState, node: &GraphNode) {
    let cw = u.canvas_size.0.max(200.0);
    let ch = u.canvas_size.1.max(200.0);
    let [nx, ny, nw, nh] = node.rect_world();
    let cx_w = nx + nw * 0.5;
    let cy_w = ny + nh * 0.5;
    let next_z = GraphViewport::clamped_zoom(u.viewport.zoom.max(0.85));
    u.viewport = GraphViewport {
        pan_x: cw * 0.5 - cx_w * next_z,
        pan_y: ch * 0.5 - cy_w * next_z,
        zoom: next_z,
        ..u.viewport
    };
    u.selection = GraphSelection::Node(node.id.clone());
    u.search_open = false;
    u.search_draft = TextEdit::new("");
    u.search_active_idx = 0;
}

/// Builds the floating `1.0x` `Ctrl+F` node search overlay anchored at the top-center of canvas.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_search_overlay(
    graph_key: &str,
    cx: &UiCtx,
    loc: &NodeGraphLocale,
    panel_bg: Color,
    cw: f32,
    doc: &GraphDocument,
    draft: &TextEdit,
    active_idx: usize,
    store: &WidgetStore,
    scope: &str,
) -> El {
    let theme = cx.theme();
    let dark = theme.dark;
    const OVL_W: f32 = 280.0;
    let left = ((cw - OVL_W) * 0.5).max(12.0);
    let matches = match_search_nodes(doc, &draft.text);
    let clamped_idx = if matches.is_empty() {
        0
    } else {
        active_idx.min(matches.len() - 1)
    };
    let input_key = format!("{graph_key}/search-input");

    let (st_k, sc_k, k_k) = (store.clone(), scope.to_owned(), graph_key.to_owned());
    let draft_seed = draft.clone();
    let match_ids: Vec<GraphNode> = matches.iter().map(|n| (*n).clone()).collect();
    let on_key = KeyHandler::from_erased(move |_, ev, tx| match ev.key {
        Key::Escape => {
            st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                u.search_open = false;
            });
            tx.blur();
            true
        }
        Key::Down => {
            if !match_ids.is_empty() {
                st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                    u.search_active_idx = (u.search_active_idx + 1).min(match_ids.len() - 1);
                });
            }
            true
        }
        Key::Up => {
            st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                u.search_active_idx = u.search_active_idx.saturating_sub(1);
            });
            true
        }
        Key::Enter => {
            if let Some(target) = match_ids.get(clamped_idx) {
                let target = target.clone();
                st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                    jump_to_node(u, &target);
                });
                tx.blur();
                tx.instant();
            }
            true
        }
        _ => {
            let mut next = st_k
                .get::<NodeGraphUiState>(&sc_k, &k_k)
                .map(|u| u.search_draft)
                .unwrap_or_else(|| draft_seed.clone());
            next.set_return_inserts_newline(false);
            let prev = next.text.clone();
            let (pa, pf) = (next.anchor, next.focus);
            let _ = next.key(ev, None);
            if next.text != prev || next.anchor != pa || next.focus != pf {
                st_k.update(&sc_k, &k_k, NodeGraphUiState::default, |u| {
                    u.search_draft = next;
                    u.search_active_idx = 0;
                });
                true
            } else {
                false
            }
        }
    });

    let input_el = build_inline_text_input(
        cx,
        input_key,
        loc.search_placeholder.clone(),
        draft,
        theme.font_sm(),
        Some(loc.search_placeholder.as_str()),
        false,
        false,
    )
    .on_input_key_handler(on_key);

    let input_box = build_inline_chrome(
        cx,
        InlineChromeSpec {
            key: format!("{graph_key}/search-chrome"),
            height: 28.0,
            disabled: false,
            read_only: false,
            status: None,
            focused: Some(true),
        },
        input_el,
    );

    let mut card = col()
        .key(format!("{graph_key}/search-overlay"))
        .role("dialog")
        .label(loc.search_placeholder.clone())
        .pin(Some(left), Some(12.0), None, None)
        .w(OVL_W)
        .padding(8.0)
        .gap(4.0)
        .radius(theme.border_radius)
        .fill(panel_bg)
        .border(1.0, theme.color_border)
        .child(input_box);

    if matches.is_empty() {
        card = card.child(
            el().w_full().py(8.0).center().child(
                text(loc.search_empty.clone())
                    .font(theme.font_sm())
                    .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark)),
            ),
        );
    } else {
        for (idx, n) in matches.into_iter().enumerate() {
            let is_active = idx == clamped_idx;
            let pal = MenuRowPalette {
                active_bg: theme.color_bg_text_hover,
                ..MenuRowPalette::option(theme, is_active, false)
            };
            let (st_r, sc_r, k_r) = (store.clone(), scope.to_owned(), graph_key.to_owned());
            let target = n.clone();
            let row_el = MenuRow::new(format!("{graph_key}/search-result-{}", n.id), pal)
                .role("option")
                .label(n.title.clone())
                .height(28.0)
                .px(8.0)
                .gap(6.0)
                .radius(theme.border_radius_xs)
                .focusable(false)
                .child(
                    el().size(7.0, 7.0)
                        .radius(3.5)
                        .fill(n.accent)
                        .shrink_by(0.0),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_between()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(n.title.clone())
                                .font(TextStyle::new(11.5, 600.0).lh(14.0))
                                .color(ensure_aa(theme.color_text, panel_bg, dark))
                                .truncate(),
                        )
                        .child(
                            text(n.id.clone())
                                .font(TextStyle::new(9.5, 400.0).mono().lh(12.0))
                                .color(ensure_aa(theme.color_text_tertiary, panel_bg, dark))
                                .shrink_by(0.0),
                        ),
                )
                .build(theme)
                .on_press(TxHandler::from_erased(move |_, tx| {
                    st_r.update(&sc_r, &k_r, NodeGraphUiState::default, |u| {
                        jump_to_node(u, &target);
                    });
                    tx.blur();
                    tx.instant();
                }));
            card = card.child(row_el);
        }
    }

    flow_nopan(theme.apply_shadow(card, &theme.box_shadow_secondary))
}
