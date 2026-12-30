//! Conversation message bubble ([`ChatBubble`], alias `ChatItem`) and auto-scrolling grouped
//! message stream ([`ChatList`]) with Markdown/Mermaid/CodeBlock embedding, streaming indicator
//! (`0-FPS` idle when finished), citations, attachments, action bar, and back-to-bottom button.

use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::core_icons;
use antd_primitives::icons::{AntIcon, BrandIconVariant};
use antd_primitives::primitives::{
    IconSource, OverlayScrollBarInsets, OverlayScrollBarStyle, PartModifiers, ScrollBarConfig,
    ScrollBarVisibility, Slot, build_overlay_scrollbar_track,
    get_or_init_overlay_scrollbar_handles,
};
use antd_primitives::AntThemeExt;
use antd_tokens::alpha_over;
use rune::{
    Anim, Color, Cursor, Curve, Easing, El, LoopSpec, ScrollGlide, ScrollPos, ScrollSpec,
    StateAccess, TextStyle, Tx, TxHandler, col, el, row, text,
};

use super::action_icon::{ActionIcon, ActionIconSize};
use super::hash_text;
use crate::brand_icons::{find_model_icon, stroke_extra};
use crate::locale::DesktopLocale;
use crate::markdown::{BlockVariant, Markdown, MarkdownCitation, MarkdownComponents, MarkdownVariant};

/// Participant role for a [`ChatBubble`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatRole {
    User,
    #[default]
    Assistant,
    System,
}

/// Visual layout mode for [`ChatBubble`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatLayout {
    /// Directional left/right bubbles (`User` right-aligned tinted bubble, `Assistant` left).
    #[default]
    Bubble,
    /// Full-width editorial layout suitable for coding/research conversations.
    Docs,
}

/// Visibility mode for the message action toolbar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatActionsVisibility {
    #[default]
    Always,
    HoverOnly,
}

/// Attachment tag displayed inside a [`ChatBubble`].
#[derive(Clone)]
pub struct ChatAttachment {
    pub id: String,
    pub label: String,
    pub meta: Option<String>,
    pub icon: Option<IconSource>,
}

impl ChatAttachment {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            meta: None,
            icon: None,
        }
    }

    pub fn meta(mut self, meta: impl Into<String>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<IconSource>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// Message body content source for [`ChatBubble`].
pub enum ChatContent {
    Plain(String),
    Markdown {
        source: String,
        code_variant: BlockVariant,
        full_featured_code: bool,
        components: Option<MarkdownComponents>,
    },
    Custom(El),
}

/// Semantic sub-parts exposed by [`ChatBubble`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatBubblePart {
    Root,
    Avatar,
    Header,
    Bubble,
    Body,
    Actions,
    Citations,
    Attachments,
}

/// Semantic action identifiers emitted by [`ChatBubble::on_action`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatMessageAction {
    Copy,
    Regenerate,
    Edit,
    Like,
    Dislike,
}

/// Feedback vote state for a [`ChatBubble`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatFeedback {
    #[default]
    None,
    Liked,
    Disliked,
}

#[derive(Clone, Copy, Debug, Default)]
struct ChatBubbleUiState {
    copied_hash: Option<u64>,
    feedback: ChatFeedback,
}

pub type ChatMessageActionFn = Rc<dyn Fn(StateAccess<'_>, ChatMessageAction, &mut Tx)>;
pub type ChatCitationClickFn = Rc<dyn Fn(StateAccess<'_>, &MarkdownCitation, &mut Tx)>;

/// Conversation message item supporting `User` / `Assistant` / `System` roles, plain text or
/// embedded `Markdown` (`Mermaid` + `CodeBlock`), streaming cursor/dots (`0-FPS` idle when done),
/// citations, attachments, and copy/regenerate/edit/like/dislike actions.
pub struct ChatBubble {
    key: String,
    role: ChatRole,
    layout: ChatLayout,
    avatar: Option<Slot>,
    model: Option<String>,
    author: Option<String>,
    timestamp: Option<String>,
    header_addon: Option<Slot>,
    above_body: Option<El>,
    content: ChatContent,
    streaming: bool,
    error: Option<String>,
    citations: Vec<MarkdownCitation>,
    attachments: Vec<ChatAttachment>,
    show_actions: bool,
    actions_visibility: ChatActionsVisibility,
    show_copy: bool,
    show_regenerate: Option<bool>,
    show_edit: Option<bool>,
    show_feedback: Option<bool>,
    feedback: Option<ChatFeedback>,
    extra_actions: Vec<El>,
    on_action: Option<ChatMessageActionFn>,
    on_citation_click: Option<ChatCitationClickFn>,
    parts: PartModifiers<ChatBubblePart>,
}

/// Canonical alias matching ChatAI naming conventions.
pub type ChatItem = ChatBubble;

impl ChatBubble {
    pub fn new(key: impl Into<String>, role: ChatRole) -> Self {
        Self {
            key: key.into(),
            role,
            layout: ChatLayout::Bubble,
            avatar: None,
            model: None,
            author: None,
            timestamp: None,
            header_addon: None,
            above_body: None,
            content: ChatContent::Plain(String::new()),
            streaming: false,
            error: None,
            citations: Vec::new(),
            attachments: Vec::new(),
            show_actions: true,
            actions_visibility: ChatActionsVisibility::Always,
            show_copy: true,
            show_regenerate: None,
            show_edit: None,
            show_feedback: None,
            feedback: None,
            extra_actions: Vec::new(),
            on_action: None,
            on_citation_click: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn layout(mut self, layout: ChatLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn avatar(mut self, avatar: impl Into<Slot>) -> Self {
        self.avatar = Some(avatar.into());
        self
    }

    /// Optional model id used to auto-resolve the assistant avatar icon from `brand_icons`.
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    pub fn timestamp(mut self, ts: impl Into<String>) -> Self {
        self.timestamp = Some(ts.into());
        self
    }

    pub fn header_addon(mut self, addon: impl Into<Slot>) -> Self {
        self.header_addon = Some(addon.into());
        self
    }

    /// Slot rendered directly above the message body (e.g., [`super::ThinkingPanel`]).
    pub fn above_body(mut self, el: El) -> Self {
        self.above_body = Some(el);
        self
    }

    pub fn content_text(mut self, text: impl Into<String>) -> Self {
        self.content = ChatContent::Plain(text.into());
        self
    }

    pub fn content_markdown(mut self, source: impl Into<String>) -> Self {
        self.content = ChatContent::Markdown {
            source: source.into(),
            code_variant: BlockVariant::Outlined,
            full_featured_code: true,
            components: None,
        };
        self
    }

    pub fn content_markdown_with(
        mut self,
        source: impl Into<String>,
        code_variant: BlockVariant,
        full_featured_code: bool,
        components: Option<MarkdownComponents>,
    ) -> Self {
        self.content = ChatContent::Markdown {
            source: source.into(),
            code_variant,
            full_featured_code,
            components,
        };
        self
    }

    pub fn content_el(mut self, el: El) -> Self {
        self.content = ChatContent::Custom(el);
        self
    }

    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    pub fn error(mut self, err: impl Into<String>) -> Self {
        self.error = Some(err.into());
        self
    }

    pub fn citations(mut self, citations: impl IntoIterator<Item = MarkdownCitation>) -> Self {
        self.citations = citations.into_iter().collect();
        self
    }

    pub fn attachments(mut self, attachments: impl IntoIterator<Item = ChatAttachment>) -> Self {
        self.attachments = attachments.into_iter().collect();
        self
    }

    pub fn show_actions(mut self, show: bool) -> Self {
        self.show_actions = show;
        self
    }

    pub fn actions_visibility(mut self, vis: ChatActionsVisibility) -> Self {
        self.actions_visibility = vis;
        self
    }

    pub fn show_copy(mut self, show: bool) -> Self {
        self.show_copy = show;
        self
    }

    pub fn show_regenerate(mut self, show: bool) -> Self {
        self.show_regenerate = Some(show);
        self
    }

    pub fn show_edit(mut self, show: bool) -> Self {
        self.show_edit = Some(show);
        self
    }

    pub fn show_feedback(mut self, show: bool) -> Self {
        self.show_feedback = Some(show);
        self
    }

    pub fn feedback(mut self, feedback: ChatFeedback) -> Self {
        self.feedback = Some(feedback);
        self
    }

    pub fn extra_action(mut self, action: El) -> Self {
        self.extra_actions.push(action);
        self
    }

    pub fn on_action<S: 'static>(
        mut self,
        f: impl Fn(&mut S, ChatMessageAction, &mut Tx) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(move |sa, act, tx| f(sa.downcast::<S>(), act, tx)));
        self
    }

    pub fn on_citation_click<S: 'static>(
        mut self,
        f: impl Fn(&mut S, &MarkdownCitation, &mut Tx) + 'static,
    ) -> Self {
        self.on_citation_click = Some(Rc::new(move |sa, c, tx| f(sa.downcast::<S>(), c, tx)));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ChatBubblePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };

        // System notice renders centered as a compact translucent pill.
        if self.role == ChatRole::System {
            let sys_txt = match self.content {
                ChatContent::Plain(t) | ChatContent::Markdown { source: t, .. } => t,
                ChatContent::Custom(c) => {
                    return self.parts.apply_root(
                        row()
                            .key(self.key)
                            .w_full()
                            .justify_center()
                            .py(4.0)
                            .child(c),
                        theme,
                    );
                }
            };
            let pill = row()
                .key(self.key)
                .w_full()
                .min_w(0.0)
                .justify_center()
                .py(4.0)
                .child(
                    row()
                        .max_w(640.0)
                        .min_w(0.0)
                        .px(12.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(14.0)
                        .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                        .border(1.0, theme.color_border_secondary.alpha(0.75))
                        .child(
                            AntIcon::new(&core_icons::INFO_CIRCLE)
                                .size(13.0)
                                .color(theme.color_text_tertiary)
                                .build(cx)
                                .shrink_by(0.0),
                        )
                        .child(
                            text(sys_txt)
                                .font(theme.font_sm())
                                .color(theme.color_text_secondary)
                                .wrap()
                                .shrink_by(1.0)
                                .min_w(0.0),
                        ),
                );
            return self.parts.apply_root(pill, theme);
        }

        let is_user = self.role == ChatRole::User;
        let is_docs = self.layout == ChatLayout::Docs;
        let copy_raw = match &self.content {
            ChatContent::Plain(s) => Some(s.clone()),
            ChatContent::Markdown { source, .. } => Some(source.clone()),
            ChatContent::Custom(_) => None,
        };
        let copy_hash = copy_raw.as_deref().map(hash_text);

        let mut ui = store
            .get::<ChatBubbleUiState>(&scope, &self.key)
            .unwrap_or_default();
        if ui
            .copied_hash
            .is_some_and(|h| Some(h) != copy_hash)
        {
            ui.copied_hash = None;
            store.update(&scope, &self.key, ChatBubbleUiState::default, |s| {
                s.copied_hash = None;
            });
        }
        let is_copied = copy_hash.is_some() && ui.copied_hash == copy_hash;
        let eff_feedback = self.feedback.unwrap_or(ui.feedback);
        let is_ctrl_fb = self.feedback.is_some();

        // Avatar
        let avatar_el = if let Some(av) = self.avatar {
            av.render_el(cx)
        } else if is_user {
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(alpha_over(theme.primary.bg, surf_base))
                .border(1.0, theme.primary.border)
                .center()
                .shrink_by(0.0)
                .child(
                    AntIcon::new(&core_icons::USER)
                        .size(16.0)
                        .color(theme.primary.text)
                        .build(cx),
                )
        } else if let Some(m_meta) = self.model.as_deref().and_then(find_model_icon) {
            let mut b = AntIcon::brand(m_meta, BrandIconVariant::Color).size(18.0);
            if !m_meta.has_color() {
                b = b.color(theme.color_text);
            }
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(surf_base)
                .border(1.0, theme.color_border_secondary)
                .center()
                .shrink_by(0.0)
                .child(b.build(cx))
        } else {
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                .border(1.0, theme.color_border_secondary)
                .center()
                .shrink_by(0.0)
                .child(
                    AntIcon::new(&stroke_extra::BOT_PROMPT)
                        .size(16.0)
                        .color(theme.primary.text)
                        .build(cx),
                )
        };
        let avatar_el = self
            .parts
            .apply_part(ChatBubblePart::Avatar, avatar_el, theme);

        // Header line (author + model addon + timestamp)
        let author_name = self.author.unwrap_or_else(|| {
            if is_user {
                loc.role_user.clone()
            } else {
                loc.role_assistant.clone()
            }
        });
        let mut hdr = row().gap(8.0).center_y().flex_wrap();
        if !is_docs && is_user {
            hdr = hdr.justify_end();
        }
        if let Some(ref ts) = self.timestamp
            && !is_docs
            && is_user
        {
            hdr = hdr.child(
                text(ts.clone())
                    .font(theme.font_tabular(11.5).lh(16.0))
                    .color(theme.color_text_tertiary),
            );
            if let Some(addon) = self.header_addon {
                hdr = hdr.child(addon.render_el(cx));
            }
            hdr = hdr.child(
                text(author_name)
                    .font(theme.font_strong())
                    .color(theme.color_text),
            );
        } else {
            hdr = hdr.child(
                text(author_name)
                    .font(theme.font_strong())
                    .color(theme.color_text),
            );
            if let Some(addon) = self.header_addon {
                hdr = hdr.child(addon.render_el(cx));
            }
            if let Some(ts) = self.timestamp {
                hdr = hdr.child(
                    text(ts)
                        .font(theme.font_tabular(11.5).lh(16.0))
                        .color(theme.color_text_tertiary),
                );
            }
        }
        let hdr = self.parts.apply_part(ChatBubblePart::Header, hdr, theme);

        // Message body
        let body_content = match self.content {
            ChatContent::Plain(txt) => {
                let mut col_b = col().w_full().min_w(0.0).gap(6.0);
                let sel_tint = theme.primary.base.alpha(0.24);
                col_b = col_b.child(
                    text(txt)
                        .font(theme.font_base())
                        .color(theme.color_text)
                        .selectable(true)
                        .selection_color(sel_tint)
                        .wrap(),
                );
                if self.streaming {
                    col_b = col_b.child(render_streaming_indicator(cx, &self.key));
                }
                col_b
            }
            ChatContent::Markdown {
                source,
                code_variant,
                full_featured_code,
                components,
            } => {
                let md_el = if components.is_none() {
                    let md_cx = cx.with_scope(&format!("chat-md/{}", self.key));
                    let md_rev = store.scope_revision(md_cx.scope());
                    let src_hash = hash_text(&source);
                    let src_len = source.len();
                    let deps = (
                        (
                            src_hash,
                            src_len,
                            code_variant,
                            full_featured_code,
                            self.streaming,
                            crate::mermaid::mermaid_web_ready_generation(&store),
                            rune_kit_core::syntax::web_ready_generation(),
                        ),
                        (
                            theme.dark,
                            theme.density,
                            theme.font_size.to_bits(),
                            theme.border_radius.to_bits(),
                            (
                                theme.primary.base.r.to_bits(),
                                theme.primary.base.g.to_bits(),
                                theme.primary.base.b.to_bits(),
                            ),
                            cx.locale().lang_tag(),
                            md_rev,
                        ),
                    );
                    let md_key = format!("{}/md-body", self.key);
                    let streaming = self.streaming;
                    let built = md_cx.memo("md", deps, |mcx| {
                        col().w_full().min_w(0.0).child(
                            Markdown::new(md_key, source)
                                .variant(MarkdownVariant::Chat)
                                .code_variant(code_variant)
                                .full_featured_code_block(full_featured_code)
                                .animated(streaming)
                                .build(mcx),
                        )
                    });
                    store.touch_scope(md_cx.scope());
                    built
                } else {
                    let mut md = Markdown::new(format!("{}/md", self.key), source)
                        .variant(MarkdownVariant::Chat)
                        .code_variant(code_variant)
                        .full_featured_code_block(full_featured_code)
                        .animated(self.streaming);
                    if let Some(c) = components {
                        md = md.components(c);
                    }
                    md.build(cx)
                };
                let mut col_b = col().w_full().min_w(0.0).gap(6.0).child(md_el);
                if self.streaming {
                    col_b = col_b.child(render_streaming_indicator(cx, &self.key));
                }
                col_b
            }
            ChatContent::Custom(c) => {
                let mut col_b = col().w_full().min_w(0.0).gap(6.0).child(c);
                if self.streaming {
                    col_b = col_b.child(render_streaming_indicator(cx, &self.key));
                }
                col_b
            }
        };
        let body_el = self
            .parts
            .apply_part(ChatBubblePart::Body, body_content, theme);

        let bubble_bg = if is_docs {
            Color::TRANSPARENT
        } else if is_user {
            alpha_over(theme.primary.bg, surf_base)
        } else {
            alpha_over(theme.color_fill_quaternary, surf_base)
        };
        let bubble_bdr = if is_docs {
            None
        } else if is_user {
            Some(theme.primary.border.alpha(0.7))
        } else {
            Some(theme.color_border_secondary)
        };

        let mut bubble = col()
            .key(format!("{}/bubble", self.key))
            .min_w(0.0)
            .gap(8.0);
        if is_docs {
            bubble = bubble.w_full();
        } else {
            bubble = bubble
                .max_w(720.0)
                .px(14.0)
                .py(10.0)
                .radius(12.0)
                .fill(bubble_bg);
            if let Some(bc) = bubble_bdr {
                bubble = bubble.border(1.0, bc).border_layout();
            }
        }
        if let Some(above) = self.above_body {
            bubble = bubble.child(above);
        }
        bubble = bubble.child(body_el);

        if let Some(err) = self.error {
            bubble = bubble.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .px(10.0)
                    .py(6.0)
                    .gap(6.0)
                    .center_y()
                    .radius(theme.border_radius_sm)
                    .fill(alpha_over(theme.error.bg, surf_base))
                    .border(1.0, theme.error.border)
                    .child(
                        AntIcon::new(&core_icons::CLOSE_CIRCLE)
                            .size(13.0)
                            .color(theme.error.text)
                            .build(cx)
                            .shrink_by(0.0),
                    )
                    .child(
                        text(err)
                            .font(theme.font_sm())
                            .color(theme.error.text)
                            .wrap(),
                    ),
            );
        }
        let bubble = self
            .parts
            .apply_part(ChatBubblePart::Bubble, bubble, theme);

        // Attachments tag strip
        let att_strip = (!self.attachments.is_empty()).then(|| {
            let mut r = row().w_full().min_w(0.0).flex_wrap().gap(6.0);
            if !is_docs && is_user {
                r = r.justify_end();
            }
            for att in self.attachments {
                let ic = att.icon.unwrap_or_else(|| (&core_icons::PAPER_CLIP).into());
                let mut chip = row()
                    .key(format!("{}/att-{}", self.key, att.id))
                    .h(24.0)
                    .px(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(theme.border_radius_sm)
                    .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                    .border(1.0, theme.color_border_secondary)
                    .child(
                        AntIcon::new(ic)
                            .size(12.0)
                            .color(theme.color_text_secondary)
                            .build(cx),
                    )
                    .child(
                        text(att.label)
                            .font(theme.font_sm())
                            .color(theme.color_text)
                            .truncate(),
                    );
                if let Some(m) = att.meta {
                    chip = chip.child(
                        text(m)
                            .font(theme.font_tabular(11.0).lh(14.0))
                            .color(theme.color_text_tertiary),
                    );
                }
                r = r.child(chip);
            }
            self.parts
                .apply_part(ChatBubblePart::Attachments, r, theme)
        });

        // Citations pill bar
        let cite_strip = (!self.citations.is_empty()).then(|| {
            let mut r = row().w_full().min_w(0.0).flex_wrap().gap(6.0).center_y();
            r = r.child(
                text(loc.citations_label.clone())
                    .font(TextStyle::new(11.5, 500.0).lh(16.0))
                    .color(theme.color_text_tertiary),
            );
            for (idx, cite) in self.citations.into_iter().enumerate() {
                let cite_cb = self.on_citation_click.clone();
                let cite_clone = cite.clone();
                let label = cite
                    .domain
                    .clone()
                    .unwrap_or_else(|| cite.title.clone());
                let pill = row()
                    .key(format!("{}/cite-{idx}", self.key))
                    .role("button")
                    .label(cite.title.clone())
                    .help(cite.url.clone())
                    .h(22.0)
                    .px(7.0)
                    .gap(5.0)
                    .center_y()
                    .radius(11.0)
                    .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                    .border(1.0, theme.color_border_secondary)
                    .hover_border(theme.primary.border_hover)
                    .hover_fill(alpha_over(theme.primary.bg, surf_base))
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .keyboard_focus_only()
                    .press_on_return()
                    .on_press(TxHandler::from_erased(move |sa, tx| {
                        if let Some(f) = &cite_cb {
                            f(sa, &cite_clone, tx);
                        } else {
                            tx.live_only();
                        }
                    }))
                    .child(
                        text(format!("{}", idx + 1))
                            .font(theme.font_tabular(10.5).lh(12.0))
                            .color(if theme.dark {
                                theme.primary.steps[7]
                            } else {
                                theme.primary.text
                            }),
                    )
                    .child(
                        text(label)
                            .font(TextStyle::new(11.5, 450.0).lh(14.0))
                            .color(theme.color_text_secondary)
                            .truncate(),
                    );
                r = r.child(pill);
            }
            self.parts.apply_part(ChatBubblePart::Citations, r, theme)
        });

        // Message action bar
        let show_regen = self.show_regenerate.unwrap_or(!is_user);
        let show_edit = self.show_edit.unwrap_or(is_user);
        let show_fb = self.show_feedback.unwrap_or(!is_user);
        let actions_bar = self.show_actions.then(|| {
            let mut bar = row()
                .key(format!("{}/actions", self.key))
                .gap(2.0)
                .center_y();
            if self.show_copy
                && let (Some(txt), Some(ch)) = (copy_raw, copy_hash)
            {
                let host = cx.host().clone();
                let st = store.clone();
                let sc = scope.clone();
                let k = self.key.clone();
                let cb = self.on_action.clone();
                let copy_btn = ActionIcon::new(
                    format!("{}/act-copy", self.key),
                    if is_copied {
                        &core_icons::CHECK
                    } else {
                        &core_icons::COPY
                    },
                )
                .size(ActionIconSize::Small)
                .color(if is_copied {
                    theme.success.text
                } else {
                    theme.color_text_tertiary
                })
                .tooltip(if is_copied {
                    loc.copied.clone()
                } else {
                    loc.copy.clone()
                })
                .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                    let _ = host.request_write_clipboard(&txt, tx);
                    st.update(&sc, &k, ChatBubbleUiState::default, |s| {
                        s.copied_hash = Some(ch);
                    });
                    if let Some(f) = &cb {
                        f(sa, ChatMessageAction::Copy, tx);
                    }
                }))
                .build(cx);
                bar = bar.child(copy_btn);
            }
            if show_regen {
                let cb = self.on_action.clone();
                bar = bar.child(
                    ActionIcon::new(format!("{}/act-regen", self.key), &core_icons::RELOAD)
                        .size(ActionIconSize::Small)
                        .color(theme.color_text_tertiary)
                        .tooltip(loc.regenerate.clone())
                        .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                            if let Some(f) = &cb {
                                f(sa, ChatMessageAction::Regenerate, tx);
                            } else {
                                tx.live_only();
                            }
                        }))
                        .build(cx),
                );
            }
            if show_edit {
                let cb = self.on_action.clone();
                bar = bar.child(
                    ActionIcon::new(format!("{}/act-edit", self.key), &core_icons::EDIT)
                        .size(ActionIconSize::Small)
                        .color(theme.color_text_tertiary)
                        .tooltip(loc.edit.clone())
                        .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                            if let Some(f) = &cb {
                                f(sa, ChatMessageAction::Edit, tx);
                            } else {
                                tx.live_only();
                            }
                        }))
                        .build(cx),
                );
            }
            if show_fb {
                let st_l = store.clone();
                let sc_l = scope.clone();
                let k_l = self.key.clone();
                let cb_l = self.on_action.clone();
                let liked = eff_feedback == ChatFeedback::Liked;
                bar = bar.child(
                    ActionIcon::new(format!("{}/act-like", self.key), &core_icons::LIKE)
                        .size(ActionIconSize::Small)
                        .active(liked)
                        .color(if liked {
                            theme.primary.text
                        } else {
                            theme.color_text_tertiary
                        })
                        .tooltip(loc.like.clone())
                        .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                            if !is_ctrl_fb {
                                st_l.update(&sc_l, &k_l, ChatBubbleUiState::default, |s| {
                                    s.feedback = if s.feedback == ChatFeedback::Liked {
                                        ChatFeedback::None
                                    } else {
                                        ChatFeedback::Liked
                                    };
                                });
                            }
                            if let Some(f) = &cb_l {
                                f(sa, ChatMessageAction::Like, tx);
                            }
                        }))
                        .build(cx),
                );

                let st_d = store.clone();
                let sc_d = scope.clone();
                let k_d = self.key.clone();
                let cb_d = self.on_action.clone();
                let disliked = eff_feedback == ChatFeedback::Disliked;
                bar = bar.child(
                    ActionIcon::new(format!("{}/act-dislike", self.key), &core_icons::DISLIKE)
                        .size(ActionIconSize::Small)
                        .active(disliked)
                        .danger(disliked)
                        .color(if disliked {
                            theme.error.text
                        } else {
                            theme.color_text_tertiary
                        })
                        .tooltip(loc.dislike.clone())
                        .on_press_handler(TxHandler::from_erased(move |sa, tx| {
                            if !is_ctrl_fb {
                                st_d.update(&sc_d, &k_d, ChatBubbleUiState::default, |s| {
                                    s.feedback = if s.feedback == ChatFeedback::Disliked {
                                        ChatFeedback::None
                                    } else {
                                        ChatFeedback::Disliked
                                    };
                                });
                            }
                            if let Some(f) = &cb_d {
                                f(sa, ChatMessageAction::Dislike, tx);
                            }
                        }))
                        .build(cx),
                );
            }
            for extra in self.extra_actions {
                bar = bar.child(extra);
            }

            if self.actions_visibility == ChatActionsVisibility::HoverOnly {
                let fade = if theme.motion {
                    Anim::from(Curve::tween(0.14, Easing::EASE_IN_OUT))
                } else {
                    Anim::INSTANT
                };
                bar = bar.group_opacity(0.0, 1.0).group_motion(fade, fade);
            }
            self.parts.apply_part(ChatBubblePart::Actions, bar, theme)
        });

        let mut content_col = col().min_w(0.0).gap(6.0);
        if is_docs {
            content_col = content_col.grow(1.0);
        } else if is_user {
            content_col = content_col.items_end().shrink_by(1.0);
        } else {
            content_col = content_col.grow(1.0);
        }
        content_col = content_col.child(hdr);
        if let Some(att) = att_strip {
            content_col = content_col.child(att);
        }
        content_col = content_col.child(bubble);
        if let Some(cite) = cite_strip {
            content_col = content_col.child(cite);
        }
        if let Some(act) = actions_bar {
            content_col = content_col.child(act);
        }

        let mut outer = row()
            .key(self.key.clone())
            .w_full()
            .min_w(0.0)
            .gap(10.0)
            .hover_group_pointer();

        if is_docs {
            outer = outer
                .px(16.0)
                .py(14.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.color_border_secondary.alpha(0.6))
                .child(avatar_el)
                .child(content_col);
        } else if is_user {
            outer = outer
                .justify_end()
                .child(content_col)
                .child(avatar_el);
        } else {
            outer = outer.child(avatar_el).child(content_col);
        }

        // Zero-timer copied checkmark reset on pointer leave (0-FPS idle).
        if is_copied {
            let st = store;
            let sc = scope;
            let k = self.key;
            outer = outer.on_hover_change_any(move |entered, tx| {
                if !entered {
                    st.update(&sc, &k, ChatBubbleUiState::default, |s| {
                        s.copied_hash = None;
                    });
                } else {
                    tx.live_only();
                }
            });
        }

        self.parts.apply_root(outer, theme)
    }
}

fn render_streaming_indicator(cx: &UiCtx, parent_key: &str) -> El {
    let theme = cx.theme();
    let loc = &cx.locale_ext::<DesktopLocale>().ai;
    let dot = |idx: usize, phase: f64| {
        el().key(format!("{parent_key}/stream-dot-{idx}"))
            .size(6.0, 6.0)
            .radius(3.0)
            .fill(theme.primary.base)
            .looping(LoopSpec::opacity(1.1, phase, 0.25, 1.0))
    };
    row()
        .key(format!("{parent_key}/streaming"))
        .label(loc.streaming_label.clone())
        .gap(4.0)
        .py(2.0)
        .center_y()
        .child(dot(0, 0.0))
        .child(dot(1, 0.22))
        .child(dot(2, 0.44))
}

/// Entry inside a [`ChatList`] message stream.
// Public API enum preserving direct ChatBubble variant without breaking downstream match arms.
#[allow(clippy::large_enum_variant)]
pub enum ChatListEntry {
    Message(ChatBubble),
    DateDivider(String),
    Custom { key: String, el: El },
}

#[derive(Clone, Copy, Debug, Default)]
struct ChatListUiState {
    far_from_bottom: bool,
    last_max_y: f32,
}

/// Semantic sub-parts exposed by [`ChatList`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatListPart {
    Root,
    Scroller,
    Empty,
    BackToBottom,
}

/// Grouped conversation stream with automatic stick-to-bottom scrolling, overlay scrollbar,
/// empty-state slot, and floating **Back to bottom** pill button.
pub struct ChatList {
    key: String,
    entries: Vec<ChatListEntry>,
    auto_scroll: bool,
    back_to_bottom_threshold: f32,
    gap: f32,
    padding_x: f32,
    padding_y: f32,
    empty_slot: Option<Slot>,
    parts: PartModifiers<ChatListPart>,
}

impl ChatList {
    pub fn new(key: impl Into<String>, entries: Vec<ChatListEntry>) -> Self {
        Self {
            key: key.into(),
            entries,
            auto_scroll: true,
            back_to_bottom_threshold: 120.0,
            gap: 16.0,
            padding_x: 18.0,
            padding_y: 16.0,
            empty_slot: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn messages(key: impl Into<String>, messages: Vec<ChatBubble>) -> Self {
        Self::new(
            key,
            messages.into_iter().map(ChatListEntry::Message).collect(),
        )
    }

    pub fn auto_scroll(mut self, stick_bottom: bool) -> Self {
        self.auto_scroll = stick_bottom;
        self
    }

    pub fn back_to_bottom_threshold(mut self, px: f32) -> Self {
        if px.is_finite() && px >= 0.0 {
            self.back_to_bottom_threshold = px;
        }
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() && gap >= 0.0 {
            self.gap = gap;
        }
        self
    }

    pub fn padding(mut self, px: f32, py: f32) -> Self {
        self.padding_x = px.max(0.0);
        self.padding_y = py.max(0.0);
        self
    }

    pub fn empty_slot(mut self, slot: impl Into<Slot>) -> Self {
        self.empty_slot = Some(slot.into());
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ChatListPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let loc = &cx.locale_ext::<DesktopLocale>().ai;
        let store = cx.store().clone();
        let scope = cx.scope().to_owned();

        let scroll_key = format!("{}/scroll", self.key);
        let ui = store
            .get::<ChatListUiState>(&scope, &self.key)
            .unwrap_or_default();

        if self.entries.is_empty() {
            let empty_el = col()
                .key(format!("{}/empty", self.key))
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .px(self.padding_x)
                .py(self.padding_y)
                .center()
                .scroll(ScrollSpec { stick_bottom: false })
                .child(
                    self.empty_slot
                        .map(|s| s.render_el(cx))
                        .unwrap_or_else(el),
                );
            return self.parts.apply_root(
                el().key(self.key)
                    .w_full()
                    .grow(1.0)
                    .min_w(0.0)
                    .min_h(0.0)
                    .child(self.parts.apply_part(ChatListPart::Empty, empty_el, theme)),
                theme,
            );
        }

        let mut content = col()
            .w_full()
            .min_w(0.0)
            .px(self.padding_x)
            .py(self.padding_y)
            .gap(self.gap);

        let surf_base = if theme.dark {
            theme.color_bg_elevated
        } else {
            theme.color_bg_container
        };

        for entry in self.entries {
            match entry {
                ChatListEntry::Message(bubble) => {
                    content = content.child(bubble.build(cx));
                }
                ChatListEntry::DateDivider(label) => {
                    let div = row()
                        .key(format!("{}/div-{}", self.key, hash_text(&label)))
                        .w_full()
                        .py(4.0)
                        .gap(10.0)
                        .center_y()
                        .child(el().grow(1.0).h(1.0).fill(theme.color_split))
                        .child(
                            el().px(10.0)
                                .h(22.0)
                                .radius(11.0)
                                .fill(alpha_over(theme.color_fill_tertiary, surf_base))
                                .center()
                                .child(
                                    text(label)
                                        .font(theme.font_tabular(11.5).lh(14.0))
                                        .color(theme.color_text_tertiary),
                                ),
                        )
                        .child(el().grow(1.0).h(1.0).fill(theme.color_split));
                    content = content.child(div);
                }
                ChatListEntry::Custom { key, el: custom } => {
                    content = content.child(el().key(key).w_full().min_w(0.0).child(custom));
                }
            }
        }

        let sb = get_or_init_overlay_scrollbar_handles(
            &store,
            &scope,
            &format!("{}/sb", self.key),
        );
        let sb_style = OverlayScrollBarStyle::listy(theme);
        let sb_vis = ScrollBarVisibility::Optional;
        sb.configure(ScrollBarConfig {
            visibility: sb_vis,
            allow_v: true,
            allow_h: false,
            split_axes: false,
            gutter_h: false,
            insets: OverlayScrollBarInsets::default(),
            style: sb_style,
        });
        let sb_sync = sb.clone();
        let sb_hover = sb.clone();

        let st_sc = store.clone();
        let sc_sc = scope.clone();
        let k_sc = self.key.clone();
        let thr = self.back_to_bottom_threshold;
        let scroller = col()
            .key(scroll_key.clone())
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .scroll(ScrollSpec {
                stick_bottom: self.auto_scroll,
            })
            .chain_scroll_offset(move |pos: ScrollPos| {
                sb_sync.sync(pos);
            })
            .on_scroll_offset_handler(move |_, pos: ScrollPos, tx| {
                let gap = (pos.max[1] - pos.offset[1]).max(0.0);
                let far = pos.max[1] > 8.0 && gap > thr;
                let prev = st_sc
                    .get::<ChatListUiState>(&sc_sc, &k_sc)
                    .unwrap_or_default();
                if prev.far_from_bottom == far {
                    // Record max_y silently without triggering a view rebuild or rev bump.
                    st_sc.update_in_place_silent(&sc_sc, &k_sc, ChatListUiState::default, |s| {
                        s.last_max_y = pos.max[1];
                    });
                    tx.live_only();
                } else {
                    st_sc.set(
                        &sc_sc,
                        &k_sc,
                        ChatListUiState {
                            far_from_bottom: far,
                            last_max_y: pos.max[1],
                        },
                    );
                }
            })
            .child(content);
        let scroller = self
            .parts
            .apply_part(ChatListPart::Scroller, scroller, theme);

        let mut root = el()
            .key(self.key.clone())
            .w_full()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .clip_x()
            .clip_y()
            .on_hover_change_any(move |hovered, tx| {
                tx.live_only();
                sb_hover.set_area_hovered(hovered);
            })
            .child(scroller)
            .child(build_overlay_scrollbar_track(
                sb,
                1,
                &scroll_key,
                scroll_key.clone(),
                sb_vis,
                sb_style,
            ));

        if ui.far_from_bottom {
            let st_b = store;
            let sc_b = scope;
            let k_b = self.key.clone();
            let mut pill = row()
                .key(format!("{}/back-bottom", self.key))
                .role("button")
                .label(loc.back_to_bottom.clone())
                .pin(None, None, Some(18.0), Some(14.0))
                .h(32.0)
                .px(12.0)
                .gap(6.0)
                .center_y()
                .radius(16.0)
                .fill(if theme.dark {
                    alpha_over(theme.color_bg_elevated, Color::BLACK)
                } else {
                    Color::WHITE
                })
                .border(1.0, theme.color_border_secondary)
                .border_layout()
                .hover_border(theme.primary.border_hover)
                .hover_fill(alpha_over(theme.primary.bg, surf_base))
                .cursor(Cursor::Pointer)
                .focusable(true)
                .keyboard_focus_only()
                .press_on_return()
                .on_press(TxHandler::from_erased(move |_, tx| {
                    let target_y = st_b
                        .get::<ChatListUiState>(&sc_b, &k_b)
                        .map(|s| s.last_max_y)
                        .unwrap_or(10_000.0);
                    st_b.update(&sc_b, &k_b, ChatListUiState::default, |s| {
                        s.far_from_bottom = false;
                    });
                    tx.scroll_to_glide(
                        scroll_key.clone(),
                        0.0,
                        target_y,
                        ScrollGlide::new().pre_jump(false),
                    );
                }))
                .child(
                    AntIcon::new(&core_icons::ARROW_DOWN)
                        .size(13.0)
                        .color(theme.primary.text)
                        .build(cx),
                )
                .child(
                    text(loc.back_to_bottom.clone())
                        .font(theme.font_sm())
                        .color(theme.color_text),
                );
            pill = theme.apply_shadow(pill, &theme.box_shadow_secondary);
            root = root.child(
                self.parts
                    .apply_part(ChatListPart::BackToBottom, pill, theme),
            );
        }

        self.parts.apply_root(root, theme)
    }
}
