//! Rendering pipeline for [`FileTree`]: crisp vector icons, vertical indent guides,
//! keyboard navigation (`Up`/`Down`/`Left`/`Right`/`Enter`/`F2`), inline CRUD & Git badges.

use std::collections::HashSet;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_tokens::alpha_over;
use rune::{
    Cursor, El, InputPressHandler, Key, KeyHandler, ScrollSpec, TextEdit, TextStyle, TxHandler,
    col, el, row, text,
};

use super::{
    FileTree, FileTreeNode, FileTreePart, FileTreeUiState, GitFileStatus, TreeInlineMode,
    collect_all_dirs, delete_node, find_node, insert_node, parent_dir_id, rename_node,
};
use crate::devtools::file_icons::{file_type_icon, folder_icon};
use crate::devtools::{dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{
    InlineChromeSpec, InlineSearchSpec, build_inline_chrome, build_inline_search_box,
    build_inline_text_input,
};
use crate::locale::DesktopLocale;

fn node_matches(node: &FileTreeNode, q_low: &str) -> bool {
    if q_low.is_empty() {
        return true;
    }
    if node.name.to_ascii_lowercase().contains(q_low) {
        return true;
    }
    node.children.iter().any(|c| node_matches(c, q_low))
}

fn flatten_visible(
    nodes: &[FileTreeNode],
    expanded: &HashSet<String>,
    q_low: &str,
    depth: usize,
    out: &mut Vec<(FileTreeNode, usize)>,
) {
    for n in nodes {
        if !node_matches(n, q_low) {
            continue;
        }
        out.push((n.clone(), depth));
        if n.is_dir && (!q_low.is_empty() || expanded.contains(&n.id)) {
            flatten_visible(&n.children, expanded, q_low, depth + 1, out);
        }
    }
}

pub(crate) fn build_file_tree(spec: FileTree, cx: &UiCtx) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().devtools;
    let store = cx.store().clone();
    let scope = cx.scope().to_owned();

    let init_nodes = spec.nodes.clone();
    let init_exp_all = spec.default_expand_all;
    let init_exp_ids = spec.default_expanded_ids.clone();
    let ui = store.get_or_insert_with(&scope, &spec.key, || {
        let mut expanded = HashSet::new();
        if let Some(ids) = init_exp_ids {
            expanded.extend(ids);
        } else if init_exp_all {
            collect_all_dirs(&init_nodes, &mut expanded);
        }
        FileTreeUiState {
            expanded,
            ..FileTreeUiState::default()
        }
    });

    let active_nodes = ui.nodes.clone().unwrap_or_else(|| spec.nodes.clone());
    let selected = spec.selected_id.clone().or_else(|| ui.selected.clone());
    let q_low = ui.filter.text.trim().to_ascii_lowercase();
    let total_changes: usize = active_nodes.iter().map(FileTreeNode::git_change_count).sum();

    let bg = dev_surface(theme);
    let rec = dev_recessed(theme);

    let mut visible = Vec::new();
    flatten_visible(&active_nodes, &ui.expanded, &q_low, 0, &mut visible);
    let visible_ids: Vec<String> = visible.iter().map(|(n, _)| n.id.clone()).collect();

    let make_icon_btn = |key: String, label: String, icon: &'static rune::Icon, on_press: TxHandler| {
        el().key(key)
            .role("button")
            .label(label.clone())
            .help(label)
            .w(20.0)
            .h(20.0)
            .shrink_by(0.0)
            .radius(theme.border_radius_xs)
            .fill(rec)
            .border(1.0, theme.color_border_secondary)
            .center()
            .cursor(Cursor::Pointer)
            .focusable(true)
            .keyboard_focus_only()
            .press_on_return()
            .on_press(on_press)
            .child(
                AntIcon::new(icon)
                    .size(11.5)
                    .color(ensure_dev_aa(theme.color_text_secondary, rec, theme.dark))
                    .build(cx),
            )
    };

    // Header bar with title, total Git change badge, and CRUD icon buttons
    let mut header_right = row().gap(3.0).shrink_by(0.0).center_y();
    if total_changes > 0 {
        let ch_bg = alpha_over(
            GitFileStatus::Modified
                .color(theme.dark)
                .alpha(if theme.dark { 0.2 } else { 0.14 }),
            bg,
        );
        header_right = header_right.child(
            el().px(5.0)
                .h(18.0)
                .shrink_by(0.0)
                .radius(9.0)
                .fill(ch_bg)
                .center()
                .child(
                    text(loc.format_changes(total_changes))
                        .font(TextStyle { weight: 600.0, ..theme.font_tabular(9.5) }.lh(12.0))
                        .color(ensure_dev_aa(
                            GitFileStatus::Modified.color(theme.dark),
                            ch_bg,
                            theme.dark,
                        )),
                ),
        );
    }

    if spec.allow_crud {
        let inline_key = format!("{}/inline-input", spec.key);

        let st_nf = store.clone();
        let sc_nf = scope.clone();
        let k_nf = spec.key.clone();
        let nodes_nf = active_nodes.clone();
        let sel_nf = selected.clone();
        let fk_nf = inline_key.clone();
        header_right = header_right.child(make_icon_btn(
            format!("{}/new-file", spec.key),
            loc.tree_new_file.clone(),
            &core_icons::FILE_ADD,
            TxHandler::from_erased(move |_, tx| {
                let parent = sel_nf.as_deref().and_then(|id| parent_dir_id(&nodes_nf, id));
                st_nf.update(&sc_nf, &k_nf, FileTreeUiState::default, |u| {
                    if let Some(p) = &parent {
                        u.expanded.insert(p.clone());
                    }
                    u.inline_mode = Some(TreeInlineMode::NewFile { parent_id: parent });
                    u.inline_draft = TextEdit::default();
                });
                tx.focus(&fk_nf, false);
            }),
        ));

        let st_nd = store.clone();
        let sc_nd = scope.clone();
        let k_nd = spec.key.clone();
        let nodes_nd = active_nodes.clone();
        let sel_nd = selected.clone();
        let fk_nd = inline_key.clone();
        header_right = header_right.child(make_icon_btn(
            format!("{}/new-folder", spec.key),
            loc.tree_new_folder.clone(),
            &core_icons::FOLDER_ADD,
            TxHandler::from_erased(move |_, tx| {
                let parent = sel_nd.as_deref().and_then(|id| parent_dir_id(&nodes_nd, id));
                st_nd.update(&sc_nd, &k_nd, FileTreeUiState::default, |u| {
                    if let Some(p) = &parent {
                        u.expanded.insert(p.clone());
                    }
                    u.inline_mode = Some(TreeInlineMode::NewFolder { parent_id: parent });
                    u.inline_draft = TextEdit::default();
                });
                tx.focus(&fk_nd, false);
            }),
        ));

        let st_rn = store.clone();
        let sc_rn = scope.clone();
        let k_rn = spec.key.clone();
        let nodes_rn = active_nodes.clone();
        let sel_rn = selected.clone();
        let fk_rn = inline_key;
        header_right = header_right.child(make_icon_btn(
            format!("{}/rename-btn", spec.key),
            loc.tree_rename.clone(),
            &core_icons::EDIT,
            TxHandler::from_erased(move |_, tx| {
                let Some(tid) = sel_rn.clone() else {
                    return;
                };
                let cur_name = find_node(&nodes_rn, &tid)
                    .map(|n| n.name.clone())
                    .unwrap_or_default();
                st_rn.update(&sc_rn, &k_rn, FileTreeUiState::default, |u| {
                    u.inline_mode = Some(TreeInlineMode::Rename { target_id: tid });
                    u.inline_draft = TextEdit::new(cur_name);
                });
                tx.focus(&fk_rn, false);
            }),
        ));

        let st_dl = store.clone();
        let sc_dl = scope.clone();
        let k_dl = spec.key.clone();
        let nodes_dl = active_nodes.clone();
        let sel_dl = selected.clone();
        let on_nc_dl = spec.on_nodes_change.clone();
        header_right = header_right.child(make_icon_btn(
            format!("{}/delete-btn", spec.key),
            loc.tree_delete.clone(),
            &core_icons::DELETE,
            TxHandler::from_erased(move |sa, tx| {
                let Some(tid) = sel_dl.clone() else {
                    return;
                };
                let mut emitted = None;
                st_dl.update(&sc_dl, &k_dl, FileTreeUiState::default, |u| {
                    let mut cur = u.nodes.clone().unwrap_or_else(|| nodes_dl.clone());
                    if delete_node(&mut cur, &tid) {
                        u.selected = None;
                        emitted = Some(cur.clone());
                        u.nodes = Some(cur);
                    }
                });
                if let (Some(next), Some(cb)) = (emitted, &on_nc_dl) {
                    cb(sa, next, tx);
                }
            }),
        ));
    }

    let st_f = store.clone();
    let sc_f = scope.clone();
    let k_f = spec.key.clone();
    let st_fclr = store.clone();
    let sc_fclr = scope.clone();
    let k_fclr = spec.key.clone();
    let filter_box = build_inline_search_box(
        cx,
        InlineSearchSpec {
            chrome_key: format!("{}/filter-chrome", spec.key),
            input_key: format!("{}/filter", spec.key),
            clear_key: format!("{}/filter-clear", spec.key),
            draft: &ui.filter,
            placeholder: loc.tree_filter_placeholder.clone(),
            clear_label: loc.log_clear_filter.clone(),
            height: 24.0,
            show_icon: true,
            on_key: KeyHandler::from_erased(move |_, ev, tx| {
                let mut handled = false;
                st_f.update(&sc_f, &k_f, FileTreeUiState::default, |u| {
                    if crate::devtools::text_edit_step(&mut u.filter, ev) {
                        tx.instant();
                        handled = true;
                    }
                });
                handled
            }),
            on_clear: TxHandler::from_erased(move |_, _tx| {
                st_fclr.update(&sc_fclr, &k_fclr, FileTreeUiState::default, |u| {
                    u.filter.clear();
                });
            }),
        },
    );

    let mut toolbar_col = col()
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(6.0)
        .fill(bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split);
    if let Some(title) = spec.title.clone() {
        toolbar_col = toolbar_col.child(
            row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .center_y()
                .gap(4.0)
                .child(
                    text(title)
                        .min_w(0.0)
                        .truncate()
                        .font(TextStyle::new(11.5, 600.0).lh(15.0))
                        .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
                )
                .child(header_right),
        );
    } else {
        toolbar_col = toolbar_col.child(row().w_full().justify_end().center_y().child(header_right));
    }
    toolbar_col = toolbar_col.child(filter_box);
    let toolbar = spec.parts.apply_part(FileTreePart::Toolbar, toolbar_col, theme);

    // Optional inline CRUD input row (New File / New Folder / Rename)
    let inline_row = ui.inline_mode.clone().map(|mode| {
        let ph = match &mode {
            TreeInlineMode::NewFile { .. } => loc.tree_new_file_placeholder.clone(),
            TreeInlineMode::NewFolder { .. } => loc.tree_new_folder_placeholder.clone(),
            TreeInlineMode::Rename { .. } => loc.tree_rename.clone(),
        };
        let in_key = format!("{}/inline-input", spec.key);
        let in_focus = in_key.clone();
        let st_i = store.clone();
        let sc_i = scope.clone();
        let k_i = spec.key.clone();
        let nodes_i = active_nodes.clone();
        let on_nc_i = spec.on_nodes_change.clone();
        let mode_k = mode.clone();
        let field = build_inline_text_input(
            cx,
            in_key,
            ph.clone(),
            &ui.inline_draft,
            theme.font_sm(),
            Some(ph.as_str()),
            false,
            false,
        )
        .on_input_press_handler(InputPressHandler::any(move |_, tx| {
            tx.focus(&in_focus, false);
            true
        }))
        .on_input_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
            if ev.key == Key::Enter {
                let mut emitted = None;
                st_i.update(&sc_i, &k_i, FileTreeUiState::default, |u| {
                    let name = u.inline_draft.text.trim().to_owned();
                    if !name.is_empty() {
                        let mut cur = u.nodes.clone().unwrap_or_else(|| nodes_i.clone());
                        match &mode_k {
                            TreeInlineMode::NewFile { parent_id } => {
                                let id = match parent_id {
                                    Some(p) => format!("{p}/{name}"),
                                    None => name.clone(),
                                };
                                let node = FileTreeNode::file(id.clone(), name)
                                    .git(GitFileStatus::Untracked);
                                insert_node(&mut cur, parent_id.as_deref(), node);
                                u.selected = Some(id);
                            }
                            TreeInlineMode::NewFolder { parent_id } => {
                                let id = match parent_id {
                                    Some(p) => format!("{p}/{name}"),
                                    None => name.clone(),
                                };
                                let node = FileTreeNode::dir(id.clone(), name, Vec::new());
                                insert_node(&mut cur, parent_id.as_deref(), node);
                                u.expanded.insert(id.clone());
                                u.selected = Some(id);
                            }
                            TreeInlineMode::Rename { target_id } => {
                                rename_node(&mut cur, target_id, &name);
                            }
                        }
                        emitted = Some(cur.clone());
                        u.nodes = Some(cur);
                    }
                    u.inline_mode = None;
                    u.inline_draft.clear();
                });
                if let (Some(next), Some(cb)) = (emitted, &on_nc_i) {
                    cb(sa, next, tx);
                }
                return true;
            }
            if ev.key == Key::Escape {
                st_i.update(&sc_i, &k_i, FileTreeUiState::default, |u| {
                    u.inline_mode = None;
                    u.inline_draft.clear();
                });
                return true;
            }
            let mut handled = false;
            st_i.update(&sc_i, &k_i, FileTreeUiState::default, |u| {
                if crate::devtools::text_edit_step(&mut u.inline_draft, ev) {
                    tx.instant();
                    handled = true;
                }
            });
            handled
        }));
        el().w_full()
            .px(10.0)
            .py(5.0)
            .fill(rec)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
            .child(build_inline_chrome(
                cx,
                InlineChromeSpec {
                    key: format!("{}/inline-chrome", spec.key),
                    height: 24.0,
                    disabled: false,
                    read_only: false,
                    status: None,
                    focused: Some(true),
                },
                field,
            ))
    });

    // Tree rows with vector icons + indent guides + keyboard nav
    let mut rows_col = col().w_full().min_w(0.0).py(4.0);
    if visible.is_empty() {
        rows_col = rows_col.child(
            el().px(12.0).py(16.0).child(
                text(loc.tree_empty.clone())
                    .font(theme.font_sm())
                    .color(ensure_dev_aa(theme.color_text_tertiary, bg, theme.dark)),
            ),
        );
    } else {
        for (node, depth) in &visible {
            let is_sel = selected.as_deref() == Some(node.id.as_str());
            let is_exp = node.is_dir && (!q_low.is_empty() || ui.expanded.contains(&node.id));
            let row_bg = if is_sel {
                alpha_over(
                    theme
                        .primary
                        .base
                        .alpha(if theme.dark { 0.20 } else { 0.12 }),
                    bg,
                )
            } else {
                bg
            };

            let mut guides = row().h(24.0).center_y();
            for _ in 0..*depth {
                guides = guides.child(
                    el().w(14.0)
                        .h(24.0)
                        .pl(6.0)
                        .child(el().w(1.0).h(24.0).fill(theme.color_split)),
                );
            }

            let chevron = if node.is_dir {
                AntIcon::new(if is_exp {
                    &core_icons::CARET_DOWN
                } else {
                    &core_icons::RIGHT
                })
                .size(9.5)
                .color(ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark))
                .build(cx)
            } else {
                el().w(9.5).h(9.5)
            };

            let (vicon, vtint) = if node.is_dir {
                folder_icon(is_exp, theme.dark)
            } else {
                file_type_icon(&node.name, theme.dark)
            };
            let icon_el = AntIcon::new(vicon).size(14.0).color(vtint).build(cx);

            let fg = if node.git_status == Some(GitFileStatus::Deleted) {
                ensure_dev_aa(theme.color_text_tertiary, row_bg, theme.dark)
            } else {
                ensure_dev_aa(theme.color_text, row_bg, theme.dark)
            };

            let mut row_el = row()
                .key(format!("{}/item-{}", spec.key, node.id))
                .role("treeitem")
                .label(node.name.clone())
                .w_full()
                .min_w(0.0)
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .fill(row_bg)
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .child(guides)
                .child(chevron)
                .child(icon_el)
                .child(
                    text(node.name.clone())
                        .font(TextStyle::new(12.0, if is_sel { 600.0 } else { 400.0 }).lh(16.0))
                        .color(fg)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                );

            if let Some(gs) = node.git_status {
                row_el = row_el.child(
                    text(gs.badge())
                        .font(TextStyle::new(10.0, 700.0).mono().lh(12.0))
                        .color(ensure_dev_aa(gs.color(theme.dark), row_bg, theme.dark)),
                );
            } else if node.is_dir {
                let cnt = node.git_change_count();
                if cnt > 0 {
                    let b_col = ensure_dev_aa(
                        GitFileStatus::Modified.color(theme.dark),
                        row_bg,
                        theme.dark,
                    );
                    row_el = row_el.child(
                        text(cnt.to_string())
                            .font(TextStyle { weight: 700.0, ..theme.font_tabular(9.5) }.lh(12.0))
                            .color(b_col),
                    );
                }
            }

            let st_p = store.clone();
            let sc_p = scope.clone();
            let k_p = spec.key.clone();
            let nid_p = node.id.clone();
            let is_dir = node.is_dir;
            let on_sel_p = spec.on_select.clone();

            let st_k = store.clone();
            let sc_k = scope.clone();
            let k_k = spec.key.clone();
            let nid_k = node.id.clone();
            let nname_k = node.name.clone();
            let vis_k = visible_ids.clone();
            let on_sel_k = spec.on_select.clone();
            let allow_crud = spec.allow_crud;
            let root_k_str = spec.key.clone();

            let row_key_focus = format!("{}/item-{}", spec.key, node.id);
            row_el = row_el
                .on_press(TxHandler::from_erased(move |sa, tx| {
                    st_p.update(&sc_p, &k_p, FileTreeUiState::default, |u| {
                        u.selected = Some(nid_p.clone());
                        if is_dir && !u.expanded.remove(&nid_p) {
                            u.expanded.insert(nid_p.clone());
                        }
                    });
                    tx.focus(&row_key_focus, false);
                    if !is_dir && let Some(cb) = &on_sel_p {
                        cb(sa, nid_p.clone(), tx);
                    }
                }))
                .on_key_handler(KeyHandler::from_erased(move |sa, ev, tx| {
                    let pos = vis_k.iter().position(|x| x == &nid_k);
                    match ev.key {
                        Key::Down => {
                            if let Some(i) = pos
                                && i + 1 < vis_k.len()
                            {
                                let next_id = vis_k[i + 1].clone();
                                st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                    u.selected = Some(next_id.clone());
                                });
                                tx.focus(format!("{root_k_str}/item-{next_id}"), true);
                                return true;
                            }
                            false
                        }
                        Key::Up => {
                            if let Some(i) = pos
                                && i > 0
                            {
                                let prev_id = vis_k[i - 1].clone();
                                st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                    u.selected = Some(prev_id.clone());
                                });
                                tx.focus(format!("{root_k_str}/item-{prev_id}"), true);
                                return true;
                            }
                            false
                        }
                        Key::Right if is_dir => {
                            st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                u.expanded.insert(nid_k.clone());
                            });
                            true
                        }
                        Key::Left if is_dir => {
                            st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                u.expanded.remove(&nid_k);
                            });
                            true
                        }
                        Key::Enter => {
                            if is_dir {
                                st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                    if !u.expanded.remove(&nid_k) {
                                        u.expanded.insert(nid_k.clone());
                                    }
                                });
                            } else if let Some(cb) = &on_sel_k {
                                cb(sa, nid_k.clone(), tx);
                            }
                            true
                        }
                        Key::Function(2) if allow_crud => {
                            let fk = format!("{root_k_str}/inline-input");
                            st_k.update(&sc_k, &k_k, FileTreeUiState::default, |u| {
                                u.inline_mode = Some(TreeInlineMode::Rename {
                                    target_id: nid_k.clone(),
                                });
                                u.inline_draft = TextEdit::new(nname_k.clone());
                            });
                            tx.focus(&fk, false);
                            true
                        }
                        _ => false,
                    }
                }));

            rows_col = rows_col.child(row_el);
        }
    }

    let mut viewport_el = col()
        .key(format!("{}/scroll", spec.key))
        .w_full()
        .min_w(0.0)
        .role("tree")
        .scroll(ScrollSpec { stick_bottom: false })
        .child(rows_col);
    viewport_el = if spec.flex_height {
        viewport_el.grow(1.0).min_h(0.0)
    } else {
        viewport_el.max_h(spec.max_height)
    };
    let viewport = spec.parts.apply_part(FileTreePart::Viewport, viewport_el, theme);

    let mut root = col()
        .key(spec.key.clone())
        .w_full()
        .min_w(0.0)
        .fill(bg)
        .clip_rounded(theme.border_radius_lg)
        .child(toolbar);
    if let Some(ir) = inline_row {
        root = root.child(ir);
    }
    root = root.child(viewport);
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
