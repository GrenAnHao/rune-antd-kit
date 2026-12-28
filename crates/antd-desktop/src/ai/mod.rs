//! Production-grade **ChatAI & AI Workbench Component Suite** (`antd_desktop::ai`).
//!
//! Includes 11 native GPU-rendered primitives built strictly on `antd-tokens`, `antd-primitives`,
//! [`Markdown`](crate::markdown::Markdown), [`BlockChrome`](crate::markdown::BlockChrome),
//! [`Mermaid`](crate::mermaid::Mermaid), [`brand_icons`](crate::brand_icons), and
//! [`DesktopLocale`](crate::locale::DesktopLocale):
//!
//! 1. [`ChatBubble`] / [`ChatItem`] & [`ChatList`]
//! 2. [`ChatComposer`] / [`ChatInput`]
//! 3. [`ThoughtChain`] & [`ThinkingPanel`]
//! 4. [`WelcomeBanner`] & [`PromptSuggestions`]
//! 5. [`ActionIcon`]
//! 6. [`CodeBlock`] & [`Snippet`]
//! 7. [`EditableText`]
//! 8. [`SearchBar`]
//! 9. [`DraggablePanel`]
//! 10. [`SideNav`]
//! 11. [`ModelBadge`] & [`TokenTag`]

pub mod action_icon;
pub mod chat_composer;
pub mod chat_message;
pub mod code_snippet;
pub mod draggable_panel;
pub mod editable_text;
pub mod model_badge;
pub mod search_bar;
pub mod side_nav;
pub mod thought_chain;
pub mod welcome_prompts;

#[cfg(test)]
mod tests;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

pub use action_icon::{
    ActionIcon, ActionIconPart, ActionIconPressFn, ActionIconSize, ActionIconVariant,
};
pub use chat_composer::{
    ChatAttachmentChip, ChatComposer, ChatComposerPart, ChatInput, ChatRemoveAttachmentFn,
    ChatSendFn, ChatStopFn, estimate_tokens,
};
pub use chat_message::{
    ChatActionsVisibility, ChatAttachment, ChatBubble, ChatBubblePart, ChatCitationClickFn,
    ChatContent, ChatFeedback, ChatItem, ChatLayout, ChatList, ChatListEntry, ChatListPart,
    ChatMessageAction, ChatMessageActionFn, ChatRole,
};
pub use code_snippet::{CodeBlock, Snippet, SnippetPart};
pub use draggable_panel::{
    DraggablePanel, DraggablePanelPart, DraggablePanelPlacement, PanelExpandChangeFn,
    PanelSizeChangeFn,
};
pub use editable_text::{
    EditableText, EditableTextCommitFn, EditableTextEditingChangeFn, EditableTextPart,
    EditableTextTrigger,
};
pub use model_badge::{
    ModelBadge, ModelBadgePart, TokenStatus, TokenTag, TokenTagMode, TokenTagPart, TokenTagStyle,
    format_compact_tokens,
};
pub use search_bar::{SearchBar, SearchBarChangeFn, SearchBarPart};
pub use side_nav::{SideNav, SideNavItem, SideNavPart, SideNavSelectFn};
pub use thought_chain::{
    ThinkingExpandFn, ThinkingPanel, ThinkingPanelPart, ThoughtChain, ThoughtChainPart,
    ThoughtStep, ThoughtStepStatus, format_duration_ms,
};
pub use welcome_prompts::{
    PromptCard, PromptChip, PromptSelectFn, PromptSuggestions, PromptSuggestionsPart,
    WelcomeActionFn, WelcomeBanner, WelcomeBannerPart, WelcomeQuickAction,
};

pub(crate) fn hash_text(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Ensures foreground color `fg` achieves WCAG AA contrast (`>= 4.5:1`) against opaque `bg`.
/// Returns `fg` unchanged whenever it already satisfies AA (all dark-mode tokens pass natively).
pub fn ensure_aa_contrast(fg: rune::Color, bg: rune::Color, dark: bool) -> rune::Color {
    if antd_tokens::types::contrast_ratio(fg, bg) >= 4.5 {
        return fg;
    }
    let target = if dark { rune::Color::WHITE } else { rune::Color::BLACK };
    for step in 1..=12 {
        let candidate = antd_tokens::types::mix(fg, target, step as f32 * 0.06);
        if antd_tokens::types::contrast_ratio(candidate, bg) >= 4.6 {
            return candidate;
        }
    }
    target
}
