//! Multi-column [`KanbanBoard`] with true pointer cross-column drag-and-drop (glowing drop
//! placeholder + Escape rollback + left/right fallback buttons), inline card detail/edit drawer,
//! top search/priority/assignee filter bar, column collapse, and `+ Add Column`.

mod drawer;
mod render;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;
use rune::{Color, El, StateAccess, TextEdit, Tx};

/// Priority badge level for a [`KanbanCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KanbanPriority {
    Low,
    #[default]
    Medium,
    High,
    Urgent,
}

impl KanbanPriority {
    pub const ALL: [Self; 4] = [Self::Urgent, Self::High, Self::Medium, Self::Low];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Urgent => "urgent",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Low, true) => hex(0x8B949E),
            (Self::Low, false) => hex(0x57606A),
            (Self::Medium, true) => hex(0x79C0FF),
            (Self::Medium, false) => hex(0x0969DA),
            (Self::High, true) => hex(0xE3B341),
            (Self::High, false) => hex(0x9A6700),
            (Self::Urgent, true) => hex(0xFF7B72),
            (Self::Urgent, false) => hex(0xCF222E),
        }
    }
}

/// One task card inside a [`KanbanColumn`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanCard {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub priority: KanbanPriority,
    pub assignee: Option<String>,
    pub tag: Option<String>,
}

impl KanbanCard {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            priority: KanbanPriority::Medium,
            assignee: None,
            tag: None,
        }
    }

    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn priority(mut self, priority: KanbanPriority) -> Self {
        self.priority = priority;
        self
    }

    pub fn assignee(mut self, assignee: impl Into<String>) -> Self {
        self.assignee = Some(assignee.into());
        self
    }

    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }
}

/// One vertical lane in [`KanbanBoard`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanColumn {
    pub id: String,
    pub title: String,
    pub wip_limit: Option<usize>,
    pub collapsed: bool,
    pub cards: Vec<KanbanCard>,
}

impl KanbanColumn {
    pub fn new(id: impl Into<String>, title: impl Into<String>, cards: Vec<KanbanCard>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            wip_limit: None,
            collapsed: false,
            cards,
        }
    }

    pub fn wip_limit(mut self, limit: usize) -> Self {
        self.wip_limit = Some(limit);
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

pub(crate) type RectMap = HashMap<String, (f32, f32, f32, f32)>;

#[derive(Clone, Debug, Default)]
pub(crate) struct KanbanRectCache {
    pub cols: Rc<RefCell<RectMap>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct KanbanUiState {
    pub columns: Option<Vec<KanbanColumn>>,
    pub adding_in: Option<String>,
    pub add_draft: TextEdit,
    pub adding_col: bool,
    pub add_col_draft: TextEdit,
    pub next_seq: usize,
    pub filter_query: TextEdit,
    pub filter_priority: Option<KanbanPriority>,
    pub filter_assignee: Option<String>,
    pub selected_card_id: Option<String>,
    pub drawer_title: TextEdit,
    pub drawer_desc: TextEdit,
    pub drawer_prio: KanbanPriority,
    pub drawer_tag: TextEdit,
    pub drawer_assignee: TextEdit,
    pub drag_card_id: Option<String>,
    pub drag_origin_col: Option<String>,
    pub drag_target_col: Option<String>,
    pub drag_dx: f32,
    pub drag_dy: f32,
}

/// Semantic sub-parts exposed by [`KanbanBoard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KanbanBoardPart {
    Root,
    Toolbar,
    Column,
    Card,
    Drawer,
}

pub type KanbanChangeFn = Rc<dyn Fn(StateAccess<'_>, Vec<KanbanColumn>, &mut Tx)>;

/// Interactive multi-column task board with pointer DnD, drawer editor & strict `0-FPS` idle.
pub struct KanbanBoard {
    pub(crate) key: String,
    pub(crate) columns: Vec<KanbanColumn>,
    pub(crate) default_selected_card: Option<String>,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) on_change: Option<KanbanChangeFn>,
    pub(crate) parts: PartModifiers<KanbanBoardPart>,
}

impl KanbanBoard {
    pub fn new(key: impl Into<String>, columns: Vec<KanbanColumn>) -> Self {
        Self {
            key: key.into(),
            columns,
            default_selected_card: None,
            borderless: false,
            flex_height: false,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn default_selected_card(mut self, card_id: impl Into<String>) -> Self {
        self.default_selected_card = Some(card_id.into());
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

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Vec<KanbanColumn>, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, cols, tx| {
            f(sa.downcast::<S>(), cols, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<KanbanBoardPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_kanban_board(self, cx)
    }
}

pub(crate) fn move_card_to_column(
    cols: &mut [KanbanColumn],
    card_id: &str,
    target_col_id: &str,
) -> bool {
    let mut found = None;
    let mut origin_idx = None;
    for (ci, col) in cols.iter_mut().enumerate() {
        if let Some(pos) = col.cards.iter().position(|c| c.id == card_id) {
            origin_idx = Some(ci);
            found = Some((pos, col.cards.remove(pos)));
            break;
        }
    }
    let Some((orig_pos, card)) = found else {
        return false;
    };
    if let Some(target_idx) = cols.iter().position(|c| c.id == target_col_id) {
        if origin_idx == Some(target_idx) {
            let at = orig_pos.min(cols[target_idx].cards.len());
            cols[target_idx].cards.insert(at, card);
            return false;
        }
        cols[target_idx].collapsed = false;
        cols[target_idx].cards.push(card);
        true
    } else {
        if let Some(oi) = origin_idx {
            let at = orig_pos.min(cols[oi].cards.len());
            cols[oi].cards.insert(at, card);
        }
        false
    }
}

pub(crate) fn shift_card_column(cols: &mut [KanbanColumn], card_id: &str, delta: isize) -> bool {
    let Some(ci) = cols.iter().position(|c| c.cards.iter().any(|x| x.id == card_id)) else {
        return false;
    };
    let next = (ci as isize + delta).clamp(0, (cols.len().saturating_sub(1)) as isize) as usize;
    if next == ci {
        return false;
    }
    let target_id = cols[next].id.clone();
    move_card_to_column(cols, card_id, &target_id)
}
