//! Scoped and clipped [`ConfettiCannonContainer`] component mirroring HandyControls
//! `ConfettiCannonContainer : AdornerDecorator`.

use rune::{El, el};

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::theme::AntTheme;

use super::{
    ConfettiCanvasSize, clear_token, mount_cannon_canvas, set_motion_suppressed, size_store_key,
};

/// Semantic sub-part identifiers for [`ConfettiCannonContainer`] customization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConfettiCannonPart {
    Root,
    Content,
    Canvas,
}

/// Clipped container scoping [`super::ConfettiCannon`] bursts with matching `token` strictly
/// within its own bounds (1:1 port of HandyControls `ConfettiCannonContainer : AdornerDecorator`).
pub struct ConfettiCannonContainer {
    key: String,
    token: String,
    child: El,
    respect_reduced_motion: bool,
    parts: PartModifiers<ConfettiCannonPart>,
}

impl ConfettiCannonContainer {
    /// Creates a scoped container matching bursts fired with `ConfettiOptions::token(token)`.
    pub fn new(token: impl Into<String>, child: El) -> Self {
        let tok: String = token.into();
        Self {
            key: format!("confetti-container-{tok}"),
            token: tok,
            child,
            respect_reduced_motion: true,
            parts: PartModifiers::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    pub fn respect_reduced_motion(mut self, respect: bool) -> Self {
        self.respect_reduced_motion = respect;
        self
    }

    pub fn map_root(mut self, f: impl Fn(El, &AntTheme) -> El + 'static) -> Self {
        self.parts.push_root(f);
        self
    }

    pub fn map_part(
        mut self,
        part: ConfettiCannonPart,
        f: impl Fn(El, &AntTheme) -> El + 'static,
    ) -> Self {
        self.parts.push_part(part, f);
        self
    }

    pub fn parts(mut self, parts: PartModifiers<ConfettiCannonPart>) -> Self {
        self.parts.extend_from(parts);
        self
    }

    /// Builds the clipped container and mounts the scoped particle canvas overlay when active.
    pub fn build(self, cx: &UiCtx) -> El {
        let theme = cx.theme();
        let store = cx.store();
        let skey = size_store_key(Some(&self.token));
        let _ = store.get::<ConfettiCanvasSize>("", &skey);

        let content = self
            .parts
            .apply_part(ConfettiCannonPart::Content, self.child, theme);
        let mut root = el()
            .key(self.key.clone())
            .clip_soft(0.0)
            .child(content);

        let st_lay = store.clone();
        let sk_lay = skey;
        root = root.on_layout_any(move |rect, tx| {
            if rect[2] > 0.0 && rect[3] > 0.0 {
                st_lay.set("", &sk_lay, ConfettiCanvasSize([rect[2], rect[3]]));
            }
            tx.live_only();
        });

        let motion_ok = theme.motion || !self.respect_reduced_motion;
        set_motion_suppressed(store, Some(&self.token), !motion_ok);
        if !motion_ok {
            clear_token(store, Some(&self.token));
        } else if let Some(canvas_el) =
            mount_cannon_canvas(cx, Some(&self.token), &self.key, true)
        {
            let canvas_el = self
                .parts
                .apply_part(ConfettiCannonPart::Canvas, canvas_el, theme);
            root = root.child(canvas_el);
        }

        let root = self.parts.apply_part(ConfettiCannonPart::Root, root, theme);
        self.parts.apply_root(root, theme)
    }
}
