//! Workspace [`DiagnosticsPanel`] (`ProblemsList`) grouping compiler/linter diagnostics by
//! file with severity filter pills (`Error` / `Warning` / `Info`), search box, collapsible file
//! groups with crisp vector icons, rule codes, and click-to-jump callbacks.

use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::AntIcon;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::alpha_over;
use antd_tokens::types::hex;
use rune::{Cursor, El, KeyHandler, ScrollSpec, StateAccess, TextEdit, TextStyle, Tx, TxHandler, col, el, row, text};

use super::file_icons::file_type_icon;
use super::{dev_code_bg, dev_recessed, dev_surface, ensure_dev_aa};
use crate::inline_controls::{InlineSearchSpec, build_inline_search_box};
use crate::locale::DesktopLocale;

/// Severity level for a [`DiagnosticItem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
}

impl DiagnosticSeverity {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }

    pub fn color(self, dark: bool) -> rune::Color {
        match (self, dark) {
            (Self::Error, true) => hex(0xFF7B72),
            (Self::Error, false) => hex(0xCF222E),
            (Self::Warning, true) => hex(0xE3B341),
            (Self::Warning, false) => hex(0x9A6700),
            (Self::Info, true) => hex(0x79C0FF),
            (Self::Info, false) => hex(0x0969DA),
        }
    }

    pub fn icon(self) -> &'static rune::Icon {
        match self {
            Self::Error => &core_icons::CLOSE_CIRCLE,
            Self::Warning => &core_icons::WARNING,
            Self::Info => &core_icons::INFO_CIRCLE,
        }
    }
}

/// One diagnostic entry displayed inside [`DiagnosticsPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticItem {
    pub id: String,
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
}

impl DiagnosticItem {
    pub fn new(
        id: impl Into<String>,
        file: impl Into<String>,
        line: usize,
        col: usize,
        severity: DiagnosticSeverity,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            file: file.into(),
            line,
            col,
            severity,
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DiagnosticsUiState {
    pub severity_filter: Option<DiagnosticSeverity>,
    pub query: TextEdit,
    pub collapsed_files: HashSet<String>,
}

/// Semantic sub-parts exposed by [`DiagnosticsPanel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagnosticsPart {
    Root,
    Toolbar,
    Viewport,
}

pub type DiagnosticSelectFn = Rc<dyn Fn(StateAccess<'_>, DiagnosticItem, &mut Tx)>;

/// Collapsible file-grouped problems/diagnostics list with strict `0-FPS` idle.
pub struct DiagnosticsPanel {
    key: String,
    title: Option<String>,
    items: Vec<DiagnosticItem>,
    max_height: f32,
    borderless: bool,
    flex_height: bool,
    on_select: Option<DiagnosticSelectFn>,
    parts: PartModifiers<DiagnosticsPart>,
}

impl DiagnosticsPanel {
    pub fn new(key: impl Into<String>, items: Vec<DiagnosticItem>) -> Self {
        Self {
            key: key.into(),
            title: None,
            items,
            max_height: 300.0,
            borderless: false,
            flex_height: false,
            on_select: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height.max(120.0);
        self
    }

    pub fn borderless(mut self, borderless: bool) -> Self {
        self.borderless = borderless;
        self
    }

    pub fn flex_height(mut self, flex: bool) -> Self {
        self.flex_height = flex;
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, DiagnosticItem, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, item, tx| {
            f(sa.downcast::<S>(), item, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DiagnosticsPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().devtools;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let ui = store.get_or_insert_with(&scope, &self.key, DiagnosticsUiState::default);
        let q_low = ui.query.text.trim().to_ascii_lowercase();

        let mut err_cnt = 0usize;
        let mut warn_cnt = 0usize;
        let mut info_cnt = 0usize;
        for it in &self.items {
            match it.severity {
                DiagnosticSeverity::Error => err_cnt += 1,
                DiagnosticSeverity::Warning => warn_cnt += 1,
                DiagnosticSeverity::Info => info_cnt += 1,
            }
        }

        let mut grouped: BTreeMap<String, Vec<DiagnosticItem>> = BTreeMap::new();
        for it in &self.items {
            if let Some(sev) = ui.severity_filter
                && it.severity != sev
            {
                continue;
            }
            if !q_low.is_empty()
                && !it.file.to_ascii_lowercase().contains(&q_low)
                && !it.code.to_ascii_lowercase().contains(&q_low)
                && !it.message.to_ascii_lowercase().contains(&q_low)
            {
                continue;
            }
            grouped.entry(it.file.clone()).or_default().push(it.clone());
        }

        let bg = dev_surface(theme);
        let code_bg = dev_code_bg(theme);
        let rec = dev_recessed(theme);

        let make_pill = |slug: &str,
                         label: String,
                         count: usize,
                         active: bool,
                         tint: rune::Color,
                         target: Option<DiagnosticSeverity>| {
            let fill = if active {
                alpha_over(tint.alpha(if theme.dark { 0.22 } else { 0.14 }), bg)
            } else {
                rec
            };
            let fg = if active {
                ensure_dev_aa(tint, fill, theme.dark)
            } else {
                ensure_dev_aa(theme.color_text_secondary, fill, theme.dark)
            };
            let st_p = store.clone();
            let sc_p = scope.clone();
            let k_p = self.key.clone();
            row()
                .key(format!("{}/sev-{slug}", self.key))
                .role("button")
                .label(format!("{label} ({count})"))
                .checked(active)
                .px(7.0)
                .h(22.0)
                .gap(4.0)
                .radius(theme.border_radius_sm)
                .fill(fill)
                .border(
                    1.0,
                    if active {
                        tint.alpha(0.55)
                    } else {
                        theme.color_border_secondary
                    },
                )
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .center_y()
                .on_press(TxHandler::from_erased(move |_, _tx| {
                    st_p.update(&sc_p, &k_p, DiagnosticsUiState::default, |u| {
                        u.severity_filter = target;
                    });
                }))
                .child(text(label).font(TextStyle::new(10.5, 600.0).lh(13.0)).color(fg))
                .child(
                    text(count.to_string())
                        .font(TextStyle { weight: 700.0, ..theme.font_tabular(10.0) }.lh(12.0))
                        .color(fg),
                )
        };

        let pills = row()
            .gap(4.0)
            .flex_wrap()
            .center_y()
            .child(make_pill(
                "all",
                loc.diag_all.clone(),
                self.items.len(),
                ui.severity_filter.is_none(),
                theme.primary.base,
                None,
            ))
            .child(make_pill(
                "error",
                loc.diag_errors.clone(),
                err_cnt,
                ui.severity_filter == Some(DiagnosticSeverity::Error),
                DiagnosticSeverity::Error.color(theme.dark),
                Some(DiagnosticSeverity::Error),
            ))
            .child(make_pill(
                "warning",
                loc.diag_warnings.clone(),
                warn_cnt,
                ui.severity_filter == Some(DiagnosticSeverity::Warning),
                DiagnosticSeverity::Warning.color(theme.dark),
                Some(DiagnosticSeverity::Warning),
            ))
            .child(make_pill(
                "info",
                loc.diag_info.clone(),
                info_cnt,
                ui.severity_filter == Some(DiagnosticSeverity::Info),
                DiagnosticSeverity::Info.color(theme.dark),
                Some(DiagnosticSeverity::Info),
            ));

        let st_q = store.clone();
        let sc_q = scope.clone();
        let k_q = self.key.clone();
        let st_qc = store.clone();
        let sc_qc = scope.clone();
        let k_qc = self.key.clone();
        let search_box = build_inline_search_box(
            cx,
            InlineSearchSpec {
                chrome_key: format!("{}/search-chrome", self.key),
                input_key: format!("{}/search", self.key),
                clear_key: format!("{}/search-clear", self.key),
                draft: &ui.query,
                placeholder: loc.diag_search_placeholder.clone(),
                clear_label: loc.log_clear_filter.clone(),
                height: 24.0,
                show_icon: true,
                on_key: KeyHandler::from_erased(move |_, ev, tx| {
                    let mut handled = false;
                    st_q.update(&sc_q, &k_q, DiagnosticsUiState::default, |u| {
                        if crate::devtools::text_edit_step(&mut u.query, ev) {
                            tx.instant();
                            handled = true;
                        }
                    });
                    handled
                }),
                on_clear: TxHandler::from_erased(move |_, _tx| {
                    st_qc.update(&sc_qc, &k_qc, DiagnosticsUiState::default, |u| {
                        u.query.clear();
                    });
                }),
            },
        )
        .w(200.0);

        let mut tb_left = row().gap(8.0).flex_wrap().center_y();
        if let Some(title) = self.title {
            tb_left = tb_left.child(
                text(title)
                    .font(TextStyle::new(11.5, 600.0).lh(15.0))
                    .color(ensure_dev_aa(theme.color_text, bg, theme.dark)),
            );
        }
        tb_left = tb_left.child(pills);

        let toolbar = self.parts.apply_part(DiagnosticsPart::Toolbar, row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .flex_wrap()
                .justify_between()
                .center_y()
                .fill(bg)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                .child(tb_left)
                .child(search_box), theme);

        let mut list = col().w_full().min_w(0.0).py(4.0);
        if grouped.is_empty() {
            list = list.child(
                el().px(14.0).py(20.0).child(
                    text(loc.diag_empty.clone())
                        .font(theme.font_sm())
                        .color(ensure_dev_aa(theme.color_text_tertiary, code_bg, theme.dark)),
                ),
            );
        } else {
            for (file, file_items) in grouped {
                let collapsed = ui.collapsed_files.contains(&file);
                let (vicon, vtint) = file_type_icon(&file, theme.dark);
                let st_g = store.clone();
                let sc_g = scope.clone();
                let k_g = self.key.clone();
                let file_g = file.clone();

                let group_hdr = row()
                    .key(format!("{}/group-{file}", self.key))
                    .role("button")
                    .label(file.clone())
                    .w_full()
                    .min_w(0.0)
                    .h(26.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .fill(rec)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |_, _tx| {
                        st_g.update(&sc_g, &k_g, DiagnosticsUiState::default, |u| {
                            if !u.collapsed_files.remove(&file_g) {
                                u.collapsed_files.insert(file_g.clone());
                            }
                        });
                    }))
                    .child(
                        AntIcon::new(if collapsed {
                            &core_icons::RIGHT
                        } else {
                            &core_icons::CARET_DOWN
                        })
                        .size(9.5)
                        .color(ensure_dev_aa(theme.color_text_tertiary, rec, theme.dark))
                        .build(cx),
                    )
                    .child(AntIcon::new(vicon).size(13.5).color(vtint).build(cx))
                    .child(
                        text(file.clone())
                            .font(TextStyle::new(11.5, 600.0).mono().lh(15.0))
                            .color(ensure_dev_aa(theme.color_text, rec, theme.dark))
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        el().px(6.0)
                            .h(17.0)
                            .radius(8.5)
                            .fill(bg)
                            .center()
                            .child(
                                text(file_items.len().to_string())
                                    .font(TextStyle { weight: 700.0, ..theme.font_tabular(9.5) }.lh(12.0))
                                    .color(ensure_dev_aa(theme.color_text_secondary, bg, theme.dark)),
                            ),
                    );
                list = list.child(group_hdr);

                if !collapsed {
                    for it in file_items {
                        let scol = ensure_dev_aa(it.severity.color(theme.dark), code_bg, theme.dark);
                        let code_bg_pill = rec;
                        let on_sel = self.on_select.clone();
                        let it_clone = it.clone();
                        list = list.child(
                            row()
                                .key(format!("{}/item-{}", self.key, it.id))
                                .role("button")
                                .label(format!("{}:{} {}", it.file, it.line, it.message))
                                .w_full()
                                .min_w(0.0)
                                .px(26.0)
                                .py(4.0)
                                .gap(8.0)
                                .center_y()
                                .fill(code_bg)
                                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_split)
                                .cursor(Cursor::Pointer)
                                .focusable(true)
                                .keyboard_focus_only()
                                .press_on_return()
                                .on_press(TxHandler::from_erased(move |sa, tx| {
                                    if let Some(cb) = &on_sel {
                                        cb(sa, it_clone.clone(), tx);
                                    }
                                }))
                                .child(AntIcon::new(it.severity.icon()).size(12.5).color(scol).build(cx))
                                .child(
                                    text(it.message)
                                        .font(TextStyle::new(11.5, 400.0).lh(16.0))
                                        .color(ensure_dev_aa(theme.color_text, code_bg, theme.dark))
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .wrap(),
                                )
                                .child(
                                    el().px(5.0)
                                        .h(17.0)
                                        .radius(theme.border_radius_xs)
                                        .fill(code_bg_pill)
                                        .center()
                                        .child(
                                            text(it.code)
                                                .font(TextStyle::new(9.5, 600.0).mono().lh(12.0))
                                                .color(ensure_dev_aa(
                                                    theme.color_text_secondary,
                                                    code_bg_pill,
                                                    theme.dark,
                                                )),
                                        ),
                                )
                                .child(
                                    text(format!("Ln {}, Col {}", it.line, it.col))
                                        .font(theme.font_tabular(10.5).lh(14.0))
                                        .color(ensure_dev_aa(
                                            theme.color_text_tertiary,
                                            code_bg,
                                            theme.dark,
                                        )),
                                ),
                        );
                    }
                }
            }
        }

        let mut viewport_el = col()
            .key(format!("{}/scroll", self.key))
            .w_full()
            .min_w(0.0)
            .fill(code_bg)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(list);
        viewport_el = if self.flex_height {
            viewport_el.grow(1.0).min_h(0.0)
        } else {
            viewport_el.max_h(self.max_height)
        };
        let viewport = self.parts.apply_part(DiagnosticsPart::Viewport, viewport_el, theme);

        let mut root = col()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .fill(bg)
            .clip_rounded(theme.border_radius_lg)
            .child(toolbar)
            .child(viewport);
        if !self.borderless {
            root = root
                .radius(theme.border_radius_lg)
                .border(1.0, theme.color_border_secondary);
        }
        if self.flex_height {
            root = root.grow(1.0).h_full().min_h(0.0);
        }
        self.parts.apply_root(root, theme)
    }
}

/// Canonical alias matching developer-tools naming conventions.
pub type ProblemsList = DiagnosticsPanel;
