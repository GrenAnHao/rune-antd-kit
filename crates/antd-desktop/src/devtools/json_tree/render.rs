//! Rendering pipeline for [`JsonTree`] / [`ObjectInspector`].

use std::collections::HashSet;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use antd_tokens::types::{ValidateStatus, hex};
use rune::{
    Cursor, El, InputPressHandler, Key, KeyHandler, ScrollSpec, SpanBox, TextEdit,
    TextStyle, TxHandler, col, el, row, text,
};
use serde_json::Value;

use super::{
    JsonTree, JsonTreePart, JsonTreeUiState, JsonViewMode, format_primitive_draft,
    parse_primitive_edit, set_value_at_path,
};
use crate::devtools::syntax::highlight_code_line;
use crate::devtools::{dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{
    InlineChromeSpec, InlineSearchSpec, build_inline_chrome, build_inline_search_box,
    build_inline_text_input,
};
use crate::locale::DesktopLocale;

fn collect_paths(val: &Value, path: &str, depth: usize, max_depth: usize, out: &mut HashSet<String>) {
    let is_container = val.is_object() || val.is_array();
    if !is_container || depth >= max_depth {
        return;
    }
    out.insert(path.to_owned());
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                collect_paths(v, &format!("{path}.{k}"), depth + 1, max_depth, out);
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                collect_paths(v, &format!("{path}[{i}]"), depth + 1, max_depth, out);
            }
        }
        _ => {}
    }
}

fn collect_matches(val: &Value, path: &str, key_label: &str, q_low: &str, out: &mut Vec<String>) {
    if q_low.is_empty() {
        return;
    }
    let key_hit = key_label.to_ascii_lowercase().contains(q_low);
    let val_hit = match val {
        Value::String(s) => s.to_ascii_lowercase().contains(q_low),
        Value::Number(n) => n.to_string().to_ascii_lowercase().contains(q_low),
        Value::Bool(b) => b.to_string().contains(q_low),
        Value::Null => "null".contains(q_low),
        _ => false,
    };
    if key_hit || val_hit {
        out.push(path.to_owned());
    }
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                collect_matches(v, &format!("{path}.{k}"), k, q_low, out);
            }
        }
        Value::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                collect_matches(v, &format!("{path}[{i}]"), &format!("[{i}]"), q_low, out);
            }
        }
        _ => {}
    }
}

fn ancestor_paths(path: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(rest) = path.strip_prefix('$') else {
        return out;
    };
    out.push("$".to_owned());
    let mut cur = String::from("$");
    for (idx, ch) in rest.char_indices() {
        if (ch == '.' || ch == '[') && idx > 0 {
            out.push(cur.clone());
        }
        cur.push(ch);
    }
    out
}

fn subtree_matches(val: &Value, key_label: &str, q_low: &str) -> bool {
    if q_low.is_empty() {
        return true;
    }
    if key_label.to_ascii_lowercase().contains(q_low) {
        return true;
    }
    match val {
        Value::String(s) => s.to_ascii_lowercase().contains(q_low),
        Value::Number(n) => n.to_string().to_ascii_lowercase().contains(q_low),
        Value::Bool(b) => b.to_string().contains(q_low),
        Value::Null => "null".contains(q_low),
        Value::Array(arr) => arr
            .iter()
            .enumerate()
            .any(|(i, v)| subtree_matches(v, &format!("[{i}]"), q_low)),
        Value::Object(map) => map.iter().any(|(k, v)| subtree_matches(v, k, q_low)),
    }
}

fn highlight_ranges(src: &str, q_low: &str) -> Vec<std::ops::Range<usize>> {
    if q_low.is_empty() || src.is_empty() {
        return Vec::new();
    }
    let low = src.to_ascii_lowercase();
    if low.len() != src.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = low[from..].find(q_low) {
        let s = from + rel;
        let e = s + q_low.len();
        if s < e && src.is_char_boundary(s) && src.is_char_boundary(e) {
            out.push(s..e);
        }
        from = e.max(from + 1);
    }
    out
}

pub(crate) fn build_json_tree(spec: JsonTree, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();
    let host = cx.host().clone();

    let init_depth = spec.default_expand_depth;
    let root_default = spec.value.clone();
    let ui = store.get_or_insert_with(&scope, &spec.key, || {
        let mut expanded = HashSet::new();
        collect_paths(&root_default, "$", 0, init_depth, &mut expanded);
        JsonTreeUiState {
            expanded,
            ..JsonTreeUiState::default()
        }
    });

    let active_root = ui.edited_root.as_ref().unwrap_or(&spec.value).clone();
    let q_low = ui.query.text.trim().to_ascii_lowercase();
    let mut match_paths = Vec::new();
    collect_matches(&active_root, "$", "root", &q_low, &mut match_paths);
    let active_match_idx = if match_paths.is_empty() {
        0
    } else {
        ui.active_match_idx % match_paths.len()
    };
    let active_match_path = match_paths.get(active_match_idx).cloned();

    let bg = dev_surface(theme);
    let code_bg = dev_code_bg(theme);
    let rec = dev_recessed(theme);
    let hl_bg = hex(if theme.dark { 0x6B5400 } else { 0xFFE58F });
    let active_row_bg = alpha_over(theme.primary.base.alpha(if theme.dark { 0.16 } else { 0.10 }), code_bg);

    let make_btn = |key: String, label: String, active: bool, handler: TxHandler| {
        let fill = if active { theme.primary.bg } else { rec };
        let fg = if active {
            ensure_dev_aa(theme.primary.text, fill, theme.dark)
        } else {
            ensure_dev_aa(theme.color_text, fill, theme.dark)
        };
        el().key(key)
            .role("button")
            .label(label.clone())
            .checked(active)
            .px(7.0)
            .h(22.0)
            .radius(theme.border_radius_sm)
            .fill(fill)
            .border(
                1.0,
                if active {
                    theme.primary.border
                } else {
                    theme.color_border_secondary
                },
            )
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .center()
            .on_press(handler)
            .child(
                text(label)
                    .font(TextStyle::new(10.5, 500.0).lh(13.0))
                    .color(fg),
            )
    };

    let st_q = store.clone();
    let sc_q = scope.clone();
    let k_q = spec.key.clone();
    let root_for_q = active_root.clone();
    let st_qclr = store.clone();
    let sc_qclr = scope.clone();
    let k_qclr = spec.key.clone();
    let search_box = build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}/search-chrome", spec.key),
            input_key: format!("{}/search", spec.key),
            clear_key: format!("{}/search-clear", spec.key),
            draft: &ui.query,
            placeholder: loc.json_search_placeholder.clone(),
            clear_label: loc.log_clear_filter.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::from_erased(move |_, ev, tx| {
                let mut handled = false;
                st_q.update(&sc_q, &k_q, JsonTreeUiState::default, |u| {
                    if crate::devtools::text_edit_step(&mut u.query, ev) {
                        u.active_match_idx = 0;
                        let ql = u.query.text.trim().to_ascii_lowercase();
                        if !ql.is_empty() {
                            let mut hits = Vec::new();
                            collect_matches(&root_for_q, "$", "root", &ql, &mut hits);
                            if let Some(first) = hits.first() {
                                for anc in ancestor_paths(first) {
                                    u.expanded.insert(anc);
                                }
                            }
                        }
                        tx.instant();
                        handled = true;
                    }
                });
                handled
            }),
            on_clear: TxHandler::from_erased(move |_, _tx| {
                st_qclr.update(&sc_qclr, &k_qclr, JsonTreeUiState::default, |u| {
                    u.query.clear();
                    u.active_match_idx = 0;
                });
            }),
        },
    )
    .w(188.0);

    let mut depth_group = row().gap(3.0).center_y();
    for d in 1usize..=3 {
        let st_d = store.clone();
        let sc_d = scope.clone();
        let k_d = spec.key.clone();
        let v_d = active_root.clone();
        depth_group = depth_group.child(make_btn(
            format!("{}/depth-{d}", spec.key),
            format!("D{d}"),
            false,
            TxHandler::from_erased(move |_, _tx| {
                let mut exp = HashSet::new();
                collect_paths(&v_d, "$", 0, d, &mut exp);
                st_d.update(&sc_d, &k_d, JsonTreeUiState::default, |u| {
                    u.expanded = exp;
                });
            }),
        ));
    }

    let st_ea = store.clone();
    let sc_ea = scope.clone();
    let k_ea = spec.key.clone();
    let v_ea = active_root.clone();
    depth_group = depth_group.child(make_btn(
        format!("{}/expand-all", spec.key),
        loc.json_depth_all.clone(),
        false,
        TxHandler::from_erased(move |_, _tx| {
            let mut exp = HashSet::new();
            collect_paths(&v_ea, "$", 0, usize::MAX, &mut exp);
            st_ea.update(&sc_ea, &k_ea, JsonTreeUiState::default, |u| {
                u.expanded = exp;
            });
        }),
    ));

    let st_ca = store.clone();
    let sc_ca = scope.clone();
    let k_ca = spec.key.clone();
    depth_group = depth_group.child(make_btn(
        format!("{}/collapse-all", spec.key),
        loc.json_collapse_all.clone(),
        false,
        TxHandler::from_erased(move |_, _tx| {
            st_ca.update(&sc_ca, &k_ca, JsonTreeUiState::default, |u| {
                u.expanded.clear();
                u.expanded.insert("$".into());
            });
        }),
    ));

    let mut match_nav = row().gap(3.0).center_y();
    if !q_low.is_empty() {
        let total = match_paths.len();
        let counter = if total == 0 {
            "0 / 0".to_owned()
        } else {
            format!("{} / {total}", active_match_idx + 1)
        };
        let st_p = store.clone();
        let sc_p = scope.clone();
        let k_p = spec.key.clone();
        let hits_p = match_paths.clone();
        let st_n = store.clone();
        let sc_n = scope.clone();
        let k_n = spec.key.clone();
        let hits_n = match_paths.clone();
        match_nav = match_nav
            .child(
                text(counter)
                    .font(theme.font_tabular(10.5))
                    .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark)),
            )
            .child(make_btn(
                format!("{}/prev-match", spec.key),
                loc.json_prev_match.clone(),
                false,
                TxHandler::from_erased(move |_, _tx| {
                    if hits_p.is_empty() {
                        return;
                    }
                    st_p.update(&sc_p, &k_p, JsonTreeUiState::default, |u| {
                        let n = hits_p.len();
                        u.active_match_idx = (u.active_match_idx + n - 1) % n;
                        for anc in ancestor_paths(&hits_p[u.active_match_idx]) {
                            u.expanded.insert(anc);
                        }
                    });
                }),
            ))
            .child(make_btn(
                format!("{}/next-match", spec.key),
                loc.json_next_match.clone(),
                false,
                TxHandler::from_erased(move |_, _tx| {
                    if hits_n.is_empty() {
                        return;
                    }
                    st_n.update(&sc_n, &k_n, JsonTreeUiState::default, |u| {
                        let n = hits_n.len();
                        u.active_match_idx = (u.active_match_idx + 1) % n;
                        for anc in ancestor_paths(&hits_n[u.active_match_idx]) {
                            u.expanded.insert(anc);
                        }
                    });
                }),
            ));
    }

    let st_vt = store.clone();
    let sc_vt = scope.clone();
    let k_vt = spec.key.clone();
    let st_vr = store.clone();
    let sc_vr = scope.clone();
    let k_vr = spec.key.clone();
    let mode_toggle = row()
        .gap(3.0)
        .center_y()
        .child(make_btn(
            format!("{}/view-tree", spec.key),
            loc.json_view_tree.clone(),
            ui.view_mode == JsonViewMode::Tree,
            TxHandler::from_erased(move |_, _tx| {
                st_vt.update(&sc_vt, &k_vt, JsonTreeUiState::default, |u| {
                    u.view_mode = JsonViewMode::Tree;
                });
            }),
        ))
        .child(make_btn(
            format!("{}/view-raw", spec.key),
            loc.json_view_raw.clone(),
            ui.view_mode == JsonViewMode::Raw,
            TxHandler::from_erased(move |_, _tx| {
                st_vr.update(&sc_vr, &k_vr, JsonTreeUiState::default, |u| {
                    u.view_mode = JsonViewMode::Raw;
                    u.editing_path = None;
                });
            }),
        ));

    let mut toolbar_left = row().gap(8.0).flex_wrap().center_y().grow(1.0).min_w(0.0);
    if let Some(title) = spec.title.clone() {
        toolbar_left = toolbar_left.child(
            text(title)
                .font(TextStyle::new(12.5, 600.0).lh(18.0))
                .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
        );
    }
    toolbar_left = toolbar_left
        .child(search_box)
        .child(depth_group)
        .child(match_nav);

    let toolbar = spec.parts.apply_part(JsonTreePart::Toolbar, row()
            .w_full()
            .px(12.0)
            .py(7.0)
            .gap(8.0)
            .flex_wrap()
            .justify_between()
            .center_y()
            .fill(bg)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
            .child(toolbar_left)
            .child(mode_toggle), theme);

    let body = if ui.view_mode == JsonViewMode::Raw {
        let pretty = serde_json::to_string_pretty(&active_root).unwrap_or_default();
        let mut raw_col = col().w_full().min_w(0.0).py(6.0);
        for (i, line) in pretty.lines().enumerate() {
            let hl = highlight_code_line("json", line, code_bg, theme.dark);
            let ln_fg = ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark);
            let base_fg = ensure_dev_aa(theme.color_text, code_bg, theme.dark);
            raw_col = raw_col.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .px(10.0)
                    .gap(12.0)
                    .child(
                        text(format!("{:>3}", i + 1))
                            .font(theme.font_tabular(11.0).lh(18.0))
                            .w(26.0)
                            .color(ln_fg),
                    )
                    .child(
                        text(line.to_owned())
                            .font(TextStyle::new(11.5, 400.0).mono().lh(18.0))
                            .color(base_fg)
                            .spans(hl)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    ),
            );
        }
        raw_col
    } else {
        let mut tree_col = col().w_full().min_w(0.0).py(6.0);
        if !subtree_matches(&active_root, "root", &q_low) {
            tree_col = tree_col.child(
                el().px(14.0)
                    .py(18.0)
                    .child(
                        text(loc.json_empty.clone())
                            .font(theme.font_sm())
                            .color(ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark)),
                    ),
            );
        } else {
            let ctx = RenderNodeCtx {
                root_key: &spec.key,
                active_root: &active_root,
                expanded: &ui.expanded,
                q_low: &q_low,
                active_match_path: active_match_path.as_deref(),
                editing_path: ui.editing_path.as_deref(),
                edit_draft: &ui.edit_draft,
                edit_error: ui.edit_error,
                allow_edit: spec.allow_edit,
                store: &store,
                scope: &scope,
                host: &host,
                on_change: spec.on_change.as_ref(),
                code_bg,
                active_row_bg,
                hl_bg,
                copied_path: ui.copied_path.as_deref(),
            };
            render_node(&mut tree_col, "$", "root", &active_root, 0, &ctx, cx);
        }
        tree_col
    };

    let mut viewport_inner = col()
        .key(format!("{}/scroll", spec.key))
        .w_full()
        .fill(code_bg)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(body);
    viewport_inner = if spec.flex_height {
        viewport_inner.grow(1.0).min_h(0.0)
    } else {
        viewport_inner.max_h(spec.max_height)
    };
    let viewport = spec.parts.apply_part(JsonTreePart::Viewport, viewport_inner, theme);

    // Path breadcrumb & quick actions footer
    let cur_path = ui
        .copied_path
        .clone()
        .or(active_match_path)
        .unwrap_or_else(|| "$".into());
    let pretty_all = serde_json::to_string_pretty(&active_root).unwrap_or_default();
    let h_cp = host.clone();
    let st_cp = store.clone();
    let sc_cp = scope.clone();
    let k_cp = spec.key.clone();
    let cp_path = cur_path.clone();
    let h_cv = host.clone();
    let st_cv = store.clone();
    let sc_cv = scope.clone();
    let k_cv = spec.key.clone();

    let copy_path_lbl = if ui.copied_tag.as_deref() == Some("path") {
        loc.json_copied.clone()
    } else {
        loc.json_copy_path.clone()
    };
    let copy_val_lbl = if ui.copied_tag.as_deref() == Some("val") {
        loc.json_copied.clone()
    } else {
        loc.json_copy_value.clone()
    };

    let footer = row()
        .w_full()
        .px(12.0)
        .py(5.0)
        .gap(8.0)
        .flex_wrap()
        .justify_between()
        .center_y()
        .fill(bg)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_split)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .min_w(0.0)
                .child(
                    text(cur_path)
                        .font(TextStyle::new(10.5, 400.0).mono().lh(14.0))
                        .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark)),
                )
                .child(
                    text(loc.json_edit_hint.clone())
                        .font(TextStyle::new(10.5, 400.0).lh(14.0))
                        .color(ensure_dev_aa(theme.color_text_tertiary, bg, theme.dark)),
                ),
        )
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(make_btn(
                    format!("{}/copy-path", spec.key),
                    copy_path_lbl,
                    ui.copied_tag.as_deref() == Some("path"),
                    TxHandler::from_erased(move |_, tx| {
                        let _ = h_cp.request_write_clipboard(&cp_path, tx);
                        st_cp.update(&sc_cp, &k_cp, JsonTreeUiState::default, |u| {
                            u.copied_tag = Some("path".into());
                        });
                    }),
                ))
                .child(make_btn(
                    format!("{}/copy-value", spec.key),
                    copy_val_lbl,
                    ui.copied_tag.as_deref() == Some("val"),
                    TxHandler::from_erased(move |_, tx| {
                        let _ = h_cv.request_write_clipboard(&pretty_all, tx);
                        st_cv.update(&sc_cv, &k_cv, JsonTreeUiState::default, |u| {
                            u.copied_tag = Some("val".into());
                        });
                    }),
                )),
        );

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .fill(bg)
        .clip_rounded(theme.border_radius_lg)
        .child(toolbar)
        .child(viewport)
        .child(footer);
    if !spec.borderless {
        root = root
            .radius(theme.border_radius_lg)
            .border(1.0, theme.color_border_secondary);
    }
    if spec.flex_height {
        root = root.grow(1.0).h_full().min_h(0.0);
    }
    spec.parts.apply_root(root, theme)
}

struct RenderNodeCtx<'a> {
    root_key: &'a str,
    active_root: &'a Value,
    expanded: &'a HashSet<String>,
    q_low: &'a str,
    active_match_path: Option<&'a str>,
    editing_path: Option<&'a str>,
    edit_draft: &'a TextEdit,
    edit_error: bool,
    allow_edit: bool,
    store: &'a antd_primitives::store::WidgetStore,
    scope: &'a str,
    host: &'a std::rc::Rc<dyn antd_primitives::host::DesktopHost>,
    on_change: Option<&'a super::JsonChangeFn>,
    code_bg: rune::Color,
    active_row_bg: rune::Color,
    hl_bg: rune::Color,
    copied_path: Option<&'a str>,
}

fn render_node(
    out: &mut El,
    path: &str,
    label: &str,
    val: &Value,
    depth: usize,
    ctx: &RenderNodeCtx<'_>,
    cx: &UiCtx,
) {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let is_container = val.is_object() || val.is_array();
    let is_exp = is_container && ctx.expanded.contains(path);
    let is_active_match = ctx.active_match_path == Some(path);
    let row_bg = if is_active_match {
        ctx.active_row_bg
    } else {
        ctx.code_bg
    };

    // Vertical indent guide rails
    let mut guides = row().h(22.0).center_y();
    for _ in 0..depth {
        guides = guides.child(
            el().w(14.0)
                .h(22.0)
                .pl(5.0)
                .child(el().w(1.0).h(22.0).fill(theme.color_split)),
        );
    }

    let key_col = ensure_dev_aa(
        hex(if theme.dark { 0x79C0FF } else { 0x0550AE }),
        row_bg,
        theme.dark,
    );
    let key_ranges = highlight_ranges(label, ctx.q_low);

    let mut line = row()
        .key(format!("{}/row-{path}", ctx.root_key))
        .w_full()
        .min_w(0.0)
        .h(22.0)
        .px(10.0)
        .gap(5.0)
        .center_y()
        .fill(row_bg)
        .child(guides);

    if is_container {
        let st_t = ctx.store.clone();
        let sc_t = ctx.scope.to_owned();
        let k_t = ctx.root_key.to_owned();
        let p_t = path.to_owned();
        line = line.child(
            el().key(format!("{}/toggle-{path}", ctx.root_key))
                .role("button")
                .label(format!("Toggle {label}"))
                .w(14.0)
                .h(18.0)
                .center()
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |_, _tx| {
                    st_t.update(&sc_t, &k_t, JsonTreeUiState::default, |u| {
                        if !u.expanded.remove(&p_t) {
                            u.expanded.insert(p_t.clone());
                        }
                    });
                }))
                .child(
                    AntIcon::new(if is_exp {
                        &core_icons::CARET_DOWN
                    } else {
                        &core_icons::RIGHT
                    })
                    .size(9.5)
                    .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark))
                    .build(cx),
                ),
        );
    } else {
        line = line.child(el().w(14.0).h(1.0));
    }

    let st_sel = ctx.store.clone();
    let sc_sel = ctx.scope.to_owned();
    let k_sel = ctx.root_key.to_owned();
    let p_sel = path.to_owned();
    let h_sel = ctx.host.clone();
    line = line.child(
        el().key(format!("{}/node-{path}", ctx.root_key))
            .cursor(Cursor::Pointer)
            .on_press(TxHandler::from_erased(move |_, tx| {
                let _ = h_sel.request_write_clipboard(&p_sel, tx);
                st_sel.update(&sc_sel, &k_sel, JsonTreeUiState::default, |u| {
                    u.copied_path = Some(p_sel.clone());
                    u.copied_tag = Some("path".into());
                });
            }))
            .child(
                {
                    let mut kt = text(label.to_owned())
                        .font(TextStyle::new(11.5, 600.0).mono().lh(16.0))
                        .color(key_col);
                    for r in &key_ranges {
                        kt = kt.span_box(r.clone(), SpanBox::new().bg(ctx.hl_bg).corners([2.0; 4]));
                    }
                    kt
                },
            ),
    );
    line = line.child(
        text(":")
            .font(TextStyle::new(11.5, 400.0).mono().lh(16.0))
            .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark)),
    );

    if is_container {
        let summary = match val {
            Value::Object(m) => {
                if is_exp {
                    "{".into()
                } else {
                    format!("{{ {} keys }}", m.len())
                }
            }
            Value::Array(a) => {
                if is_exp {
                    "[".into()
                } else {
                    format!("[ {} items ]", a.len())
                }
            }
            _ => String::new(),
        };
        line = line.child(
            text(summary)
                .font(TextStyle::new(11.0, 400.0).mono().lh(16.0))
                .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark)),
        );
    } else if ctx.editing_path == Some(path) {
        let edit_key = format!("{}/edit-input", ctx.root_key);
        let edit_key_focus = edit_key.clone();
        let st_k = ctx.store.clone();
        let sc_k = ctx.scope.to_owned();
        let k_k = ctx.root_key.to_owned();
        let orig_val = val.clone();
        let root_clone = ctx.active_root.clone();
        let path_owned = path.to_owned();
        let on_ch = ctx.on_change.cloned();

        let field = build_inline_text_input(
            cx,
            edit_key.clone(),
            format!("Edit {label}"),
            ctx.edit_draft,
            TextStyle::new(11.5, 400.0).mono().lh(16.0),
            None,
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&edit_key_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            if ev.key == Key::Enter {
                let mut committed = None;
                st_k.update(&sc_k, &k_k, JsonTreeUiState::default, |u| {
                    match parse_primitive_edit(&orig_val, &u.edit_draft.text) {
                        Ok(parsed) => {
                            let mut next_root = root_clone.clone();
                            if set_value_at_path(&mut next_root, &path_owned, parsed) {
                                u.edited_root = Some(next_root.clone());
                                u.editing_path = None;
                                u.edit_error = false;
                                committed = Some(next_root);
                            }
                        }
                        Err(()) => {
                            u.edit_error = true;
                        }
                    }
                });
                if let (Some(next_root), Some(cb)) = (committed, &on_ch) {
                    cb(sa, next_root, tx);
                }
                return true;
            }
            if ev.key == Key::Escape {
                st_k.update(&sc_k, &k_k, JsonTreeUiState::default, |u| {
                    u.editing_path = None;
                    u.edit_error = false;
                });
                return true;
            }
            let mut handled = false;
            st_k.update(&sc_k, &k_k, JsonTreeUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.edit_draft, ev) {
                    u.edit_error = false;
                    tx.instant();
                    handled = true;
                }
            });
            handled
        }));

        line = line.child(
            build_inline_chrome(
                cx,
                InlineChromeSpec {
                    key: format!("{}/edit-chrome", ctx.root_key),
                    height: 20.0,
                    disabled: false,
                    read_only: false,
                    status: ctx.edit_error.then_some(ValidateStatus::Error),
                    focused: Some(true),
                },
                field,
            )
            .w(180.0),
        );
        if ctx.edit_error {
            line = line.child(
                text(loc.json_invalid_value.clone())
                    .font(TextStyle::new(10.0, 600.0).lh(13.0))
                    .color(ensure_dev_aa(theme.error.base, row_bg, theme.dark)),
            );
        }
    } else {
        let (val_text, raw_col) = match val {
            Value::String(s) => (
                format!("\"{s}\""),
                hex(if theme.dark { 0xA5D6FF } else { 0x0A6A34 }),
            ),
            Value::Number(n) => (
                n.to_string(),
                hex(if theme.dark { 0xF2CC60 } else { 0x953800 }),
            ),
            Value::Bool(b) => (
                b.to_string(),
                hex(if theme.dark { 0xFF7B72 } else { 0xCF222E }),
            ),
            Value::Null => (
                "null".into(),
                hex(if theme.dark { 0x8B949E } else { 0x57606A }),
            ),
            _ => (String::new(), theme.color_text),
        };
        let fg = ensure_dev_aa(raw_col, row_bg, theme.dark);
        let val_ranges = highlight_ranges(&val_text, ctx.q_low);
        let mut txt = text(val_text)
            .font(TextStyle::new(11.5, 400.0).mono().lh(16.0))
            .color(fg);
        for r in &val_ranges {
            txt = txt.span_box(r.clone(), SpanBox::new().bg(ctx.hl_bg).corners([2.0; 4]));
        }
        if ctx.allow_edit {
            let st_e = ctx.store.clone();
            let sc_e = ctx.scope.to_owned();
            let k_e = ctx.root_key.to_owned();
            let p_e = path.to_owned();
            let draft_s = format_primitive_draft(val);
            let edit_key = format!("{}/edit-input", ctx.root_key);
            line = line.child(
                el().key(format!("{}/val-{path}", ctx.root_key))
                    .role("button")
                    .label(format!("Edit {label}"))
                    .px(3.0)
                    .radius(theme.border_radius_xs)
                    .cursor(Cursor::Text)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |_, tx| {
                        st_e.update(&sc_e, &k_e, JsonTreeUiState::default, |u| {
                            u.editing_path = Some(p_e.clone());
                            u.edit_draft = TextEdit::new(draft_s.clone());
                            u.edit_error = false;
                            u.copied_path = Some(p_e.clone());
                        });
                        tx.focus(&edit_key, false);
                    }))
                    .child(txt),
            );
        } else {
            line = line.child(txt);
        }
    }

    if ctx.copied_path == Some(path) && ctx.editing_path != Some(path) {
        line = line.child(
            text(loc.json_copied.clone())
                .font(TextStyle::new(9.5, 600.0).lh(12.0))
                .color(ensure_dev_aa(theme.success.base, row_bg, theme.dark)),
        );
    }

    *out = std::mem::replace(out, el()).child(line);

    if is_exp {
        match val {
            Value::Object(map) => {
                for (k, v) in map {
                    if ctx.q_low.is_empty() || subtree_matches(v, k, ctx.q_low) {
                        render_node(out, &format!("{path}.{k}"), k, v, depth + 1, ctx, cx);
                    }
                }
            }
            Value::Array(arr) => {
                for (i, v) in arr.iter().enumerate() {
                    let lbl = format!("[{i}]");
                    if ctx.q_low.is_empty() || subtree_matches(v, &lbl, ctx.q_low) {
                        render_node(out, &format!("{path}[{i}]"), &lbl, v, depth + 1, ctx, cx);
                    }
                }
            }
            _ => {}
        }
    }
}
