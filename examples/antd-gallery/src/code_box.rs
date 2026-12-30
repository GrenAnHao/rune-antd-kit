//! Official Ant Design v6 `CodeBox` demo card, API & Design Token tables, and right-rail `Anchor`.

use std::cell::RefCell;

use antd_rune::icons;
use antd_rune::prelude::*;
use rune::{Color, Cursor, El, TextStyle, col, el, row, text};

use crate::catalog::ComponentMeta;
use crate::state::{GalleryShellLocale, GalleryState};

enum DemoCaptureMode {
    All(Vec<(String, String, String)>),
    Probe { target_id: String, found: bool },
}

thread_local! {
    static DEMO_LIST_CAPTURE: RefCell<Option<DemoCaptureMode>> = const { RefCell::new(None) };
}

/// Starts capturing `(slug, id, title)` from `render_doc_page` calls for `--list-demos`.
pub fn begin_demo_capture() {
    DEMO_LIST_CAPTURE.with(|cell| {
        *cell.borrow_mut() = Some(DemoCaptureMode::All(Vec::new()));
    });
}

/// Returns `true` while `--list-demos` is actively capturing every demo on every page.
pub fn is_capturing_demos() -> bool {
    DEMO_LIST_CAPTURE.with(|cell| matches!(*cell.borrow(), Some(DemoCaptureMode::All(_))))
}

/// Finishes demo capture and returns the collected `(slug, id, title)` entries.
pub fn take_demo_capture() -> Vec<(String, String, String)> {
    DEMO_LIST_CAPTURE.with(|cell| match cell.borrow_mut().take() {
        Some(DemoCaptureMode::All(buf)) => buf,
        _ => Vec::new(),
    })
}

/// Starts a single-page probe checking whether `target_id` exists in the next rendered doc page.
pub fn begin_demo_probe(target_id: &str) {
    DEMO_LIST_CAPTURE.with(|cell| {
        *cell.borrow_mut() = Some(DemoCaptureMode::Probe {
            target_id: target_id.to_owned(),
            found: false,
        });
    });
}

/// Finishes a demo probe and returns whether the target demo ID was found.
pub fn take_demo_probe_found() -> bool {
    DEMO_LIST_CAPTURE.with(|cell| match cell.borrow_mut().take() {
        Some(DemoCaptureMode::Probe { found, .. }) => found,
        _ => false,
    })
}

/// Specification for one interactive `CodeBox` demonstration card on a component doc page.
pub struct CodeBoxSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub ribbon: Option<&'static str>,
    pub full_width: bool,
    pub compact: bool,
    pub grey_stage: bool,
    pub iframe_height: Option<f32>,
    pub code: &'static str,
    pub demo: El,
}

impl CodeBoxSpec {
    pub fn new(
        id: &'static str,
        title: &'static str,
        description: &'static str,
        code: &'static str,
        demo: El,
    ) -> Self {
        Self {
            id,
            title,
            description,
            ribbon: None,
            full_width: false,
            compact: false,
            grey_stage: false,
            iframe_height: None,
            code,
            demo,
        }
    }

    pub fn ribbon(mut self, version: &'static str) -> Self {
        self.ribbon = Some(version);
        self
    }

    pub fn full_width(mut self, full: bool) -> Self {
        self.full_width = full;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn grey_stage(mut self, grey: bool) -> Self {
        self.grey_stage = grey;
        self
    }

    pub fn iframe(mut self, height: f32) -> Self {
        self.iframe_height = Some(height);
        self
    }
}

/// Renders one official Ant Design `CodeBox` (live demo + split title/desc + copy/`<>` toolbar + expandable Rust snippet).
#[inline(never)]
pub fn render_code_box(spec: CodeBoxSpec, s: &GalleryState, cx: &UiCtx) -> El {
    render_code_box_bound(spec, s, cx, None)
}

#[inline(never)]
fn render_code_box_bound(
    spec: CodeBoxSpec,
    s: &GalleryState,
    cx: &UiCtx,
    anchor_id: Option<&str>,
) -> El {
    let theme = cx.theme();
    let expanded = s.expanded_code.iter().any(|x| x == spec.id);
    let id_for_code = spec.id;
    let code_for_copy = spec.code;
    let sel_tint = theme.primary.base.alpha(0.22);
    let narrow = theme.screens().is_mobile();
    let pad_x = if narrow { 14.0 } else { 24.0 };

    // 1. Live Interactive Component Demo Stage (matching Ant Design `.code-box-demo` responsive padding)
    let is_compact = spec.compact || spec.iframe_height.is_some();
    let demo_el = if let Some(h) = spec.iframe_height {
        ScrollArea::new(format!("cb-iframe-{}", spec.id))
            .w_full()
            .h(h)
            .child(spec.demo)
            .build(cx)
    } else {
        spec.demo
    };
    let mut stage = col().w_full().min_w(0.0).gap(12.0).child(demo_el);
    if is_compact {
        if spec.grey_stage {
            stage = stage.fill(theme.color_bg_layout);
        }
    } else {
        stage = stage
            .px(pad_x)
            .pt(if narrow { 20.0 } else { 42.0 })
            .pb(if narrow { 24.0 } else { 50.0 });
    }

    // 2. Horizontal Split Line + Bold Title + Chinese Paradigm Description (selectable)
    let meta_block = col()
        .w_full()
        .min_w(0.0)
        .selection_group(true)
        .px(pad_x)
        .pt(16.0)
        .pb(14.0)
        .gap(8.0)
        .border_sides([1.0, 0.0, 1.0, 0.0], theme.color_border_secondary)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .items_start()
                .child(
                    text(spec.title)
                        .shrink()
                        .min_w(0.0)
                        .font(theme.font_strong())
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .wrap(),
                )
                .child(
                    AntIcon::new(&icons::EDIT)
                        .size(12.0)
                        .color(theme.color_text_tertiary)
                        .build(cx)
                        .shrink_by(0.0)
                        .mt(4.0),
                ),
        )
        .child(
            text(spec.description)
                .font(theme.font_base())
                .color(theme.color_text_secondary)
                .selectable(true)
                .selection_color(sel_tint)
                .wrap_anywhere(),
        );

    // 3. Bottom Action Toolbar (Copy snippet to OS clipboard + `<>` Toggle Rust source)
    let copy_btn = el()
        .key(format!("cb-copy-{}", spec.id))
        .role("button")
        .label(format!("复制 {} 代码", spec.title))
        .help("复制代码")
        .w(26.0)
        .h(26.0)
        .radius(4.0)
        .center()
        .hover_fill(theme.color_fill_tertiary)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .on_press(move |st: &mut GalleryState, tx: &mut rune::Tx| {
            tx.copy(code_for_copy.to_owned());
            st.copied_count += 1;
            st.feedback.message.success("代码已复制到剪贴板");
        })
        .child(AntIcon::new(&icons::COPY).size(14.0).color(theme.color_text_tertiary).build(cx));

    let code_fg = if expanded {
        theme.primary.text
    } else {
        theme.color_text_tertiary
    };
    let toggle_btn = el()
        .key(format!("cb-code-{}", spec.id))
        .role("button")
        .label(format!("展开或收起 {} 代码", spec.title))
        .help(if expanded { "收起代码" } else { "显示代码" })
        .w(26.0)
        .h(26.0)
        .radius(4.0)
        .center()
        .fill(if expanded { theme.primary.bg } else { rune::Color::TRANSPARENT })
        .hover_fill(theme.color_fill_tertiary)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .on_press(move |st: &mut GalleryState| st.toggle_code(id_for_code))
        .child(AntIcon::new(&icons::CODE).size(14.0).color(code_fg).build(cx));

    let toolbar = row()
        .w_full()
        .h(40.0)
        .center()
        .gap(16.0)
        .child(copy_btn)
        .child(toggle_btn);

    let mut card = col()
        .key(format!("cb-{}", spec.id))
        .w_full()
        .min_w(0.0)
        .radius(theme.border_radius_lg)
        .fill(theme.color_bg_container)
        .border(1.0, theme.color_border_secondary)
        .child(stage)
        .child(meta_block)
        .child(toolbar);
    if spec.grey_stage || spec.iframe_height.is_some() {
        card = card.clip_rounded(theme.border_radius_lg);
    }

    if expanded {
        let mono_font = TextStyle::new(12.5, 400.0).lh(20.0).mono();
        card = card.child(
            col()
                .key(format!("cb-src-{}", spec.id))
                .w_full()
                .selection_group(true)
                .trailing_space_on_double_click(false)
                .px(24.0)
                .py(16.0)
                .gap(8.0)
                .fill(theme.color_fill_quaternary)
                .border_sides([1.0, 0.0, 0.0, 0.0], theme.color_border_secondary)
                .corners([0.0, 0.0, theme.border_radius_lg, theme.border_radius_lg])
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(text("Rust (antd-rune)").font(theme.font_sm()).color(theme.color_text_tertiary))
                        .child(Tag::new("SAFE RUST").preset(PresetColor::Blue).bordered(false).build(cx)),
                )
                .child(
                    text(spec.code)
                        .font(mono_font)
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .wrap(),
                ),
        );
    }

    if let Some(aid) = anchor_id {
        card = Anchor::bind_target_live(cx, aid, format!("cb-{}", spec.id), card);
    }

    if let Some(ver) = spec.ribbon {
        BadgeRibbon::new(ver, card).build(cx).key(format!("cb-rib-{}", spec.id))
    } else {
        card
    }
}

/// One row in a component's `"API"` reference `Table`.
#[derive(Clone)]
pub struct ApiRow {
    pub prop: &'static str,
    pub desc: &'static str,
    pub ty: &'static str,
    pub default: &'static str,
}

impl ApiRow {
    pub const fn new(prop: &'static str, desc: &'static str, ty: &'static str, default: &'static str) -> Self {
        Self { prop, desc, ty, default }
    }
}

/// One row in a component's `"主题变量 (Design Token)"` `Table`.
#[derive(Clone)]
pub struct TokenRow {
    pub name: &'static str,
    pub desc: &'static str,
    pub ty: &'static str,
    pub default: &'static str,
}

impl TokenRow {
    pub const fn new(name: &'static str, desc: &'static str, ty: &'static str, default: &'static str) -> Self {
        Self { name, desc, ty, default }
    }
}

/// Renders the complete official Ant Design v6 per-component documentation page with right-side `Anchor`.
pub fn render_doc_page(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
    two_col: bool,
    demos: Vec<CodeBoxSpec>,
    api_rows: Vec<ApiRow>,
    token_rows: Vec<TokenRow>,
) -> El {
    render_doc_page_with_toc(meta, s, cx, two_col, demos, api_rows, token_rows, true)
}

/// Variant of [`render_doc_page`] allowing full-width flagship showcase pages to opt out of the
/// right-side `Anchor` rail so multi-pane workspaces retain full horizontal room at 1280px.
#[allow(clippy::too_many_arguments)]
pub fn render_doc_page_with_toc(
    meta: &ComponentMeta,
    s: &GalleryState,
    cx: &UiCtx,
    two_col: bool,
    demos: Vec<CodeBoxSpec>,
    api_rows: Vec<ApiRow>,
    token_rows: Vec<TokenRow>,
    allow_toc: bool,
) -> El {
    let theme = cx.theme();
    let shell_loc = cx.locale_ext::<GalleryShellLocale>();
    let captured = DEMO_LIST_CAPTURE.with(|cell| {
        match cell.borrow_mut().as_mut() {
            Some(DemoCaptureMode::All(buf)) => {
                for d in &demos {
                    buf.push((meta.slug.to_owned(), d.id.to_owned(), d.title.to_owned()));
                }
                true
            }
            Some(DemoCaptureMode::Probe { target_id, found }) => {
                if demos.iter().any(|d| d.id == target_id.as_str()) {
                    *found = true;
                }
                true
            }
            None => false,
        }
    });
    if captured {
        return el();
    }

    if let Some(iso_id) = &s.isolate_demo {
        let matched = demos.into_iter().find(|d| d.id == iso_id.as_str());
        let inner = match matched {
            Some(spec) => {
                if let Some(h) = spec.iframe_height {
                    ScrollArea::new(format!("cb-iframe-{}", spec.id))
                        .w_full()
                        .h(h)
                        .child(spec.demo)
                        .build(cx)
                        .clip_rounded(6.0)
                } else {
                    spec.demo
                }
            }
            None => text(format!("Demo `{}` / `{}` not found", meta.slug, iso_id))
                .font(theme.font_base())
                .color(theme.error.base),
        };
        return col()
            .key("parity-root")
            .w_full()
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .px(24.0)
            .py(24.0)
            .fill(theme.color_bg_container)
            .scroll(rune::ScrollSpec { stick_bottom: false })
            .child(inner);
    }

    let demo_links: Vec<AnchorLink> = demos
        .iter()
        .map(|d| AnchorLink::new(format!("anc-{}", d.id), clean_toc_label(d.title), format!("cb-{}", d.id)))
        .collect();
    let demo_ids: Vec<&'static str> = demos.iter().map(|d| d.id).collect();
    let all_expanded = !demo_ids.is_empty()
        && demo_ids
            .iter()
            .all(|id| s.expanded_code.iter().any(|x| x == id));

    let anchor_id = format!("doc-anchor-{}", meta.slug);
    let tokens_toc_label = if antd_rune::locale::is_zh_cn_tag(cx.locale().lang_tag()) {
        "主题变量"
    } else {
        "Design Token"
    };
    let toc_links = vec![
        AnchorLink::new("when-to-use", shell_loc.when_to_use, "sec-when-to-use"),
        AnchorLink::new("demos", shell_loc.code_demos, "sec-demos").children(demo_links),
        AnchorLink::new("api", "API", "sec-api"),
        AnchorLink::new("tokens", tokens_toc_label, "sec-tokens"),
    ];
    let sel_tint = theme.primary.base.alpha(0.22);
    let scr = theme.screens();
    let show_toc = allow_toc && scr.xl;
    let use_two_col = two_col && demos.len() > 1 && scr.width >= 1120.0;
    let compact_tbl = scr.width < 900.0;

    let doc_memo_key = (
        meta.slug,
        theme.dark,
        theme.density,
        theme.primary.base.r.to_bits(),
        theme.primary.base.g.to_bits(),
        theme.primary.base.b.to_bits(),
        cx.locale().lang_tag().to_owned(),
        scr.is_mobile(),
    );
    let header_sec = cx.memo(format!("hdr-{}", meta.slug), doc_memo_key.clone(), |mcx| {
        let th = mcx.theme();
        let tint = th.primary.base.alpha(0.22);
        let mob = th.screens().is_mobile();
        let mut title_row = row()
            .key("gal-doc-top")
            .w_full()
            .flex_wrap()
            .gap(12.0)
            .center_y()
            .child(
                text(format!("{} {}", meta.en, meta.zh))
                    .shrink()
                    .min_w(0.0)
                    .font(TextStyle::new(if mob { 24.0 } else { 30.0 }, 600.0).lh(if mob { 32.0 } else { 38.0 }))
                    .color(th.color_text)
                    .selectable(true)
                    .selection_color(tint)
                    .wrap(),
            );
        if let Some(ver) = meta.version_tag {
            let ver_lbl = if ver.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
                format!("v{ver}")
            } else {
                ver.to_owned()
            };
            title_row = title_row.child(Tag::new(ver_lbl).color(TagColor::Success).build(mcx));
        }
        col()
            .w_full()
            .gap(14.0)
            .child(title_row)
            .child(
                text(meta.summary)
                    .font(th.font_base())
                    .color(th.color_text)
                    .selectable(true)
                    .selection_color(tint)
                    .wrap(),
            )
    });

    // "何时使用" Section
    let when_body = cx.memo(format!("when-{}", meta.slug), doc_memo_key, |mcx| {
        let th = mcx.theme();
        let loc = mcx.locale_ext::<GalleryShellLocale>();
        let tint = th.primary.base.alpha(0.22);
        let bullets = col().w_full().gap(10.0).children(meta.when_to_use.iter().map(|line| {
            row()
                .w_full()
                .gap(10.0)
                .items_start()
                .child(
                    el().pt(8.0).child(
                        el().w(5.0)
                            .h(5.0)
                            .radius(2.5)
                            .border(1.0, th.color_text_tertiary),
                    ),
                )
                .child(
                    text(*line)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(th.font_base())
                        .color(th.color_text)
                        .selectable(true)
                        .selection_color(tint)
                        .wrap(),
                )
        }));
        col()
            .w_full()
            .pt(8.0)
            .gap(14.0)
            .child(
                text(loc.when_to_use)
                    .font(TextStyle::new(24.0, 500.0).lh(32.0))
                    .color(th.color_text)
                    .selectable(true)
                    .selection_color(tint),
            )
            .child(bullets)
    });
    let when_sec = Anchor::bind_target_live(
        cx,
        &anchor_id,
        "sec-when-to-use",
        when_body.key("sec-when-to-use"),
    );

    // "代码演示" Header + Expand-All Button + 2-Col / 1-Col CodeBox Grid
    let expand_all_btn = el()
        .key(format!("doc-expand-all-{}", meta.slug))
        .role("button")
        .label("展开或收起全部代码")
        .w(28.0)
        .h(28.0)
        .radius(4.0)
        .center()
        .fill(if all_expanded { theme.primary.bg } else { rune::Color::TRANSPARENT })
        .hover_fill(theme.color_fill_tertiary)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .keyboard_focus_only()
        .on_press(move |st: &mut GalleryState| {
            let currently_all = demo_ids.iter().all(|id| st.expanded_code.iter().any(|x| x == id));
            if currently_all {
                st.expanded_code.retain(|x| !demo_ids.contains(&x.as_str()));
            } else {
                for id in &demo_ids {
                    if !st.expanded_code.iter().any(|x| x == id) {
                        st.expanded_code.push((*id).to_owned());
                    }
                }
            }
        })
        .child(
            AntIcon::new(&icons::CODE)
                .size(15.0)
                .color(if all_expanded { theme.primary.text } else { theme.color_text_secondary })
                .build(cx),
        );

    let build_two_col_row = |items: Vec<CodeBoxSpec>| {
        let mut left_col = col().key(format!("demos-left-{}", meta.slug)).w_full().min_w(0.0).gap(16.0);
        let mut right_col = col().key(format!("demos-right-{}", meta.slug)).w_full().min_w(0.0).gap(16.0);
        for (idx, spec) in items.into_iter().enumerate() {
            let box_el = render_code_box_bound(spec, s, cx, Some(&anchor_id));
            if idx % 2 == 0 {
                left_col = left_col.child(box_el);
            } else {
                right_col = right_col.child(box_el);
            }
        }
        Row::new()
            .key(format!("demos-grid-2c-{}", meta.slug))
            .gutter(12.0, 16.0)
            .col(Col::new(12, left_col))
            .col(Col::new(12, right_col))
            .build(cx)
    };
    let demos_grid = if use_two_col {
        if !demos.iter().any(|d| d.full_width) {
            build_two_col_row(demos)
        } else {
            let (full_demos, two_col_demos): (Vec<_>, Vec<_>) =
                demos.into_iter().partition(|d| d.full_width);
            let mut mix = col().key(format!("demos-grid-mix-{}", meta.slug)).w_full().min_w(0.0).gap(16.0);
            if !two_col_demos.is_empty() {
                mix = mix.child(build_two_col_row(two_col_demos));
            }
            for spec in full_demos {
                mix = mix.child(render_code_box_bound(spec, s, cx, Some(&anchor_id)));
            }
            mix
        }
    } else {
        col()
            .key(format!("demos-grid-1c-{}", meta.slug))
            .w_full()
            .gap(16.0)
            .children(demos.into_iter().map(|spec| render_code_box_bound(spec, s, cx, Some(&anchor_id))))
    };

    let demos_sec = Anchor::bind_target_live(
        cx,
        &anchor_id,
        "sec-demos",
        col()
            .key("sec-demos")
            .w_full()
            .pt(8.0)
            .gap(16.0)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        text(shell_loc.code_demos)
                            .font(TextStyle::new(24.0, 500.0).lh(32.0))
                            .color(theme.color_text)
                            .selectable(true)
                            .selection_color(sel_tint),
                    )
                    .child(expand_all_btn),
            )
            .child(demos_grid),
    );

    let render_code_badge = move |val: &str, weight: f32, fg: Color, th: &AntTheme| -> El {
        if compact_tbl || val == "-" || val == "—" {
            text(val)
                .w_full()
                .min_w(0.0)
                .shrink_by(1.0)
                .font(TextStyle::new(12.0, weight).mono())
                .color(fg)
                .selectable(true)
                .selection_color(sel_tint)
                .trailing_space_on_double_click(false)
                .wrap_anywhere()
        } else {
            row()
                .w_fit()
                .max_w_full()
                .min_w(0.0)
                .shrink_by(1.0)
                .px(6.0)
                .py(1.0)
                .radius(4.0)
                .fill(th.color_fill_tertiary)
                .border(1.0, th.color_border_secondary)
                .child(
                    text(val)
                        .min_w(0.0)
                        .shrink_by(1.0)
                        .font(TextStyle::new(12.0, weight).mono().lh(18.0))
                        .color(fg)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .trailing_space_on_double_click(false)
                        .wrap_anywhere(),
                )
        }
    };

    // "API" Table (fully selectable & copyable across cells/rows per `.component-api-table`)
    let table_memo_base = (
        s.dark,
        s.compact,
        s.density,
        s.preset,
        s.border_radius.to_bits(),
        s.size,
        cx.locale().lang_tag().to_owned(),
        compact_tbl,
    );
    let type_fg = if theme.dark { hex(0xF759AB) } else { hex(0xC41D7F) };
    let api_table = cx.memo(
        format!("doc-api-{}", meta.slug),
        (table_memo_base.clone(), api_rows.len()),
        |mcx| {
            let (api_w_prop, api_w_desc, api_w_ty, api_w_def) = if compact_tbl {
                (ColumnWidth::Flex(1.2), ColumnWidth::Flex(2.0), ColumnWidth::Flex(1.3), ColumnWidth::Flex(0.95))
            } else {
                (ColumnWidth::Flex(1.35), ColumnWidth::Flex(2.15), ColumnWidth::Flex(1.55), ColumnWidth::Auto)
            };
            let tbl = Table::new(
                format!("api-tbl-{}", meta.slug),
                vec![
                    TableColumn::custom("prop", "属性", api_w_prop, move |r: &ApiRow, _, cell_cx| {
                        text(r.prop)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(TextStyle::new(13.0, 600.0).mono())
                            .color(cell_cx.theme().color_text)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .trailing_space_on_double_click(false)
                            .wrap_anywhere()
                    }),
                    TableColumn::custom("desc", "说明", api_w_desc, move |r: &ApiRow, _, cell_cx| {
                        let th = cell_cx.theme();
                        text(r.desc)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(th.font_base())
                            .color(th.color_text)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .wrap_anywhere()
                    }),
                    TableColumn::custom("ty", "类型", api_w_ty, move |r: &ApiRow, _, _| {
                        text(r.ty)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(TextStyle::new(12.5, 500.0).mono())
                            .color(type_fg)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .trailing_space_on_double_click(false)
                            .wrap_anywhere()
                    }),
                    TableColumn::custom("def", "默认值", api_w_def, move |r: &ApiRow, _, cell_cx| {
                        let th = cell_cx.theme();
                        let fg = if compact_tbl { th.color_text_secondary } else { th.color_text };
                        render_code_badge(r.default, 400.0, fg, th)
                    }),
                ],
                &api_rows,
                |r| r.prop.into(),
            )
            .size(if compact_tbl { ComponentSize::Small } else { ComponentSize::Middle })
            .build(mcx);
            col().w_full().min_w(0.0).child(tbl)
        },
    );

    let api_sec = Anchor::bind_target_live(
        cx,
        &anchor_id,
        "sec-api",
        col()
            .key("sec-api")
            .w_full()
            .pt(16.0)
            .gap(12.0)
            .child(
                text("API")
                    .font(TextStyle::new(24.0, 500.0).lh(32.0))
                    .color(theme.color_text)
                    .selectable(true)
                    .selection_color(sel_tint),
            )
            .child(
                text("通用构建器属性参考 Ant Design v6 规范，通过链式方法配置并调用 .build(&cx) 生成 GPU 节点（支持鼠标拖选与 Ctrl+C 复制）。")
                    .font(theme.font_base())
                    .color(theme.color_text_secondary)
                    .selectable(true)
                    .selection_color(sel_tint)
                    .wrap(),
            )
            .child(api_table),
    );

    // "主题变量 (Design Token)" Table (fully selectable & copyable)
    let token_table = cx.memo(
        format!("doc-tok-{}", meta.slug),
        (table_memo_base, token_rows.len()),
        |mcx| {
            let (tok_w_name, tok_w_desc, tok_w_ty, tok_w_def) = if compact_tbl {
                (ColumnWidth::Flex(1.3), ColumnWidth::Flex(1.8), ColumnWidth::Flex(0.95), ColumnWidth::Flex(1.05))
            } else {
                (ColumnWidth::Flex(1.45), ColumnWidth::Flex(1.95), ColumnWidth::Flex(1.1), ColumnWidth::Auto)
            };
            let tbl = Table::new(
                format!("tok-tbl-{}", meta.slug),
                vec![
                    TableColumn::custom("name", "Token 名称", tok_w_name, move |r: &TokenRow, _, cell_cx| {
                        let th = cell_cx.theme();
                        render_code_badge(r.name, 500.0, th.color_text, th)
                    }),
                    TableColumn::custom("desc", "描述", tok_w_desc, move |r: &TokenRow, _, cell_cx| {
                        let th = cell_cx.theme();
                        text(r.desc)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(th.font_base())
                            .color(th.color_text)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .wrap_anywhere()
                    }),
                    TableColumn::custom("ty", "类型", tok_w_ty, move |r: &TokenRow, _, _| {
                        text(r.ty)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(TextStyle::new(12.5, 500.0).mono())
                            .color(type_fg)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .trailing_space_on_double_click(false)
                            .wrap_anywhere()
                    }),
                    TableColumn::custom("def", "默认值", tok_w_def, move |r: &TokenRow, _, cell_cx| {
                        let th = cell_cx.theme();
                        text(r.default)
                            .w_full()
                            .min_w(0.0)
                            .shrink_by(1.0)
                            .font(TextStyle::new(12.5, 400.0).mono())
                            .color(th.color_text_secondary)
                            .selectable(true)
                            .selection_color(sel_tint)
                            .trailing_space_on_double_click(false)
                            .wrap_anywhere()
                    }),
                ],
                &token_rows,
                |r| r.name.into(),
            )
            .size(if compact_tbl { ComponentSize::Small } else { ComponentSize::Middle })
            .build(mcx);
            col().w_full().min_w(0.0).child(tbl)
        },
    );

    let token_sec = Anchor::bind_target_live(
        cx,
        &anchor_id,
        "sec-tokens",
        col()
            .key("sec-tokens")
            .w_full()
            .pt(16.0)
            .pb(36.0)
            .gap(12.0)
            .child(
                text(shell_loc.theme_tokens)
                    .font(TextStyle::new(24.0, 500.0).lh(32.0))
                    .color(theme.color_text)
                    .selectable(true)
                    .selection_color(sel_tint),
            )
            .child(token_table),
    );

    let main_col = col()
        .grow(1.0)
        .min_w(0.0)
        .selection_group(true)
        .gap(24.0)
        .child(header_sec)
        .child(when_sec)
        .child(demos_sec)
        .child(api_sec)
        .child(token_sec);

    if show_toc {
        // Right-side Sticky Vertical Anchor TOC matching `.dumi/theme/slots/Content/DocAnchor.tsx` (`>= 1200px`),
        // height-bounded above the floating BackTop button so bottom links never collide with it.
        let toc_max_h = (theme.viewport_height - crate::GAL_TITLEBAR_H - 20.0 - 80.0).max(160.0);
        let toc = col()
            .key(format!("doc-toc-{}", meta.slug))
            .w(196.0)
            .shrink_by(0.0)
            .max_h(toc_max_h)
            .pl(4.0)
            .pr(8.0)
            .pt(4.0)
            .pb(12.0)
            .scroll(rune::ScrollSpec { stick_bottom: false })
            .sticky_top(20.0)
            .child(
                Anchor::new(anchor_id, s.active_anchor.clone(), toc_links)
                    .affix(false)
                    .show_ink_in_fixed(true)
                    .live_scroll_spy(true)
                    .target_offset(16.0)
                    .on_click(|st: &mut GalleryState, k, _| st.active_anchor = k.to_owned())
                    .build(cx),
            );
        row()
            .key(format!("doc-page-{}", meta.slug))
            .w_full()
            .min_w(0.0)
            .items_start()
            .gap(24.0)
            .child(main_col)
            .child(toc)
    } else {
        Anchor::sync_links(cx, anchor_id, &s.active_anchor, &toc_links, 16.0, 5.0);
        main_col.key(format!("doc-page-{}", meta.slug)).w_full()
    }
}

/// Strips redundant trailing parenthesized ASCII/English hints from Chinese demo titles so the
/// right-rail `Anchor` stays crisp without cutting titles down to an arbitrary character count.
fn clean_toc_label(title: &str) -> String {
    let trimmed = title.trim();
    if let Some(without_close) = trimmed
        .strip_suffix(')')
        .or_else(|| trimmed.strip_suffix('）'))
        && let Some(idx) = without_close.rfind(['(', '（'])
    {
        let prefix = without_close[..idx].trim();
        let inside = without_close[idx + without_close[idx..].chars().next().map_or(1, char::len_utf8)..].trim();
        if !prefix.is_empty()
            && !prefix.is_ascii()
            && inside.is_ascii()
        {
            return prefix.to_owned();
        }
    }
    trimmed.to_owned()
}
