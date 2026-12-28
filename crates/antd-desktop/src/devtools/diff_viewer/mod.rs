//! Split / Unified code [`DiffViewer`] with syntax highlighting, hatched filler spacer rows,
//! token-level inline highlights, `+N -M` diffstat, interactive `Stage Hunk` /
//! `Revert Hunk`, `Word Wrap`, and `Ignore Whitespace` toggles.

pub mod engine;
mod render;

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{El, StateAccess, Tx};

pub use engine::{
    DiffHunk, DiffLine, DiffLineKind, compute_diff_hunks, compute_diff_hunks_with_options,
    compute_inline_diff_multi_spans, compute_inline_diff_spans,
};

/// Display layout for [`DiffViewer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DiffViewMode {
    #[default]
    Split,
    Unified,
}

/// Interactive hunk-level staging or reversion action emitted by [`DiffViewer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffHunkAction {
    Stage,
    Unstage,
    Revert,
    Restore,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DiffViewerUiState {
    pub mode_override: Option<DiffViewMode>,
    pub expanded_blocks: HashSet<usize>,
    pub active_hunk: usize,
    pub word_wrap: Option<bool>,
    pub ignore_whitespace: Option<bool>,
    pub staged_hunks: HashSet<usize>,
    pub reverted_hunks: HashSet<usize>,
}

/// Semantic sub-parts exposed by [`DiffViewer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffViewerPart {
    Root,
    Header,
    Viewport,
}

pub type DiffModeChangeFn = Rc<dyn Fn(StateAccess<'_>, DiffViewMode, &mut Tx)>;
pub type DiffHunkActionFn = Rc<dyn Fn(StateAccess<'_>, usize, DiffHunkAction, &mut Tx)>;

/// Interactive Split / Unified code diff viewer with strict `0-FPS` idle.
pub struct DiffViewer {
    pub(crate) key: String,
    pub(crate) title: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) old_text: String,
    pub(crate) new_text: String,
    pub(crate) old_label: Option<String>,
    pub(crate) new_label: Option<String>,
    pub(crate) mode: Option<DiffViewMode>,
    pub(crate) default_mode: DiffViewMode,
    pub(crate) context_lines: usize,
    pub(crate) max_height: f32,
    pub(crate) word_wrap_default: bool,
    pub(crate) ignore_ws_default: bool,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) on_mode_change: Option<DiffModeChangeFn>,
    pub(crate) on_hunk_action: Option<DiffHunkActionFn>,
    pub(crate) parts: PartModifiers<DiffViewerPart>,
}

impl DiffViewer {
    pub fn new(
        key: impl Into<String>,
        old_text: impl Into<String>,
        new_text: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            title: None,
            language: None,
            old_text: old_text.into(),
            new_text: new_text.into(),
            old_label: None,
            new_label: None,
            mode: None,
            default_mode: DiffViewMode::Split,
            context_lines: 2,
            max_height: 380.0,
            word_wrap_default: true,
            ignore_ws_default: false,
            borderless: false,
            flex_height: false,
            on_mode_change: None,
            on_hunk_action: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = Some(lang.into());
        self
    }

    pub fn labels(mut self, old_label: impl Into<String>, new_label: impl Into<String>) -> Self {
        self.old_label = Some(old_label.into());
        self.new_label = Some(new_label.into());
        self
    }

    pub fn mode(mut self, mode: DiffViewMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: DiffViewMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn context_lines(mut self, lines: usize) -> Self {
        self.context_lines = lines;
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height.max(120.0);
        self
    }

    pub fn word_wrap(mut self, wrap: bool) -> Self {
        self.word_wrap_default = wrap;
        self
    }

    pub fn ignore_whitespace(mut self, ignore: bool) -> Self {
        self.ignore_ws_default = ignore;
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

    pub fn on_mode_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, DiffViewMode, &mut Tx) + 'static,
    ) -> Self {
        self.on_mode_change = Some(Rc::new(move |sa, m, tx| {
            f(sa.downcast::<S>(), m, tx);
        }));
        self
    }

    pub fn on_hunk_action<S: 'static>(
        mut self,
        f: impl Fn(&mut S, usize, DiffHunkAction, &mut Tx) + 'static,
    ) -> Self {
        self.on_hunk_action = Some(Rc::new(move |sa, id, act, tx| {
            f(sa.downcast::<S>(), id, act, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<DiffViewerPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_diff_viewer(self, cx)
    }
}
