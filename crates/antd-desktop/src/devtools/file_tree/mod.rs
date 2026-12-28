//! IDE explorer [`FileTree`] with crisp vector file icons (`file_icons`), vertical indent
//! guides, keyboard navigation (`Up`/`Down`/`Left`/`Right`/`Enter`/`F2`), recursive Git change
//! count badges, and inline `New File` / `New Folder` / `Rename (F2)` / `Delete` operations.

mod render;

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use antd_tokens::types::hex;
use rune::{Color, El, StateAccess, TextEdit, Tx};

/// Git workspace status indicator displayed on [`FileTreeNode`] rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GitFileStatus {
    Modified,
    Added,
    Untracked,
    Deleted,
}

impl GitFileStatus {
    pub const fn badge(self) -> &'static str {
        match self {
            Self::Modified => "M",
            Self::Added => "A",
            Self::Untracked => "U",
            Self::Deleted => "D",
        }
    }

    pub fn color(self, dark: bool) -> Color {
        match (self, dark) {
            (Self::Modified, true) => hex(0xE3B341),
            (Self::Modified, false) => hex(0x9A6700),
            (Self::Added, true) => hex(0x56D364),
            (Self::Added, false) => hex(0x1A7F37),
            (Self::Untracked, true) => hex(0x79C0FF),
            (Self::Untracked, false) => hex(0x0969DA),
            (Self::Deleted, true) => hex(0xFF7B72),
            (Self::Deleted, false) => hex(0xCF222E),
        }
    }
}

/// Tree node rendered by [`FileTree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTreeNode {
    pub id: String,
    pub name: String,
    pub is_dir: bool,
    pub git_status: Option<GitFileStatus>,
    pub children: Vec<FileTreeNode>,
}

impl FileTreeNode {
    pub fn file(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            is_dir: false,
            git_status: None,
            children: Vec::new(),
        }
    }

    pub fn dir(
        id: impl Into<String>,
        name: impl Into<String>,
        children: Vec<FileTreeNode>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            is_dir: true,
            git_status: None,
            children,
        }
    }

    pub fn git(mut self, status: GitFileStatus) -> Self {
        self.git_status = Some(status);
        self
    }

    /// Counts modified/added/untracked/deleted entries inside this node recursively.
    pub fn git_change_count(&self) -> usize {
        let self_hit = usize::from(self.git_status.is_some());
        self_hit
            + self
                .children
                .iter()
                .map(Self::git_change_count)
                .sum::<usize>()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TreeInlineMode {
    NewFile { parent_id: Option<String> },
    NewFolder { parent_id: Option<String> },
    Rename { target_id: String },
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FileTreeUiState {
    pub nodes: Option<Vec<FileTreeNode>>,
    pub expanded: HashSet<String>,
    pub selected: Option<String>,
    pub filter: TextEdit,
    pub inline_mode: Option<TreeInlineMode>,
    pub inline_draft: TextEdit,
}

/// Semantic sub-parts exposed by [`FileTree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileTreePart {
    Root,
    Toolbar,
    Viewport,
}

pub type FileSelectFn = Rc<dyn Fn(StateAccess<'_>, String, &mut Tx)>;
pub type FileNodesChangeFn = Rc<dyn Fn(StateAccess<'_>, Vec<FileTreeNode>, &mut Tx)>;

/// IDE explorer tree with vector file icons, indent guides, inline CRUD & strict `0-FPS` idle.
pub struct FileTree {
    pub(crate) key: String,
    pub(crate) title: Option<String>,
    pub(crate) nodes: Vec<FileTreeNode>,
    pub(crate) selected_id: Option<String>,
    pub(crate) default_expand_all: bool,
    pub(crate) default_expanded_ids: Option<Vec<String>>,
    pub(crate) allow_crud: bool,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) max_height: f32,
    pub(crate) on_select: Option<FileSelectFn>,
    pub(crate) on_nodes_change: Option<FileNodesChangeFn>,
    pub(crate) parts: PartModifiers<FileTreePart>,
}

impl FileTree {
    pub fn new(key: impl Into<String>, nodes: Vec<FileTreeNode>) -> Self {
        Self {
            key: key.into(),
            title: None,
            nodes,
            selected_id: None,
            default_expand_all: true,
            default_expanded_ids: None,
            allow_crud: true,
            borderless: false,
            flex_height: false,
            max_height: 360.0,
            on_select: None,
            on_nodes_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn selected_id(mut self, id: impl Into<String>) -> Self {
        self.selected_id = Some(id.into());
        self
    }

    pub fn selected(self, id: impl Into<String>) -> Self {
        self.selected_id(id)
    }

    pub fn default_expanded<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.default_expanded_ids = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    pub fn default_expand_all(mut self, expand: bool) -> Self {
        self.default_expand_all = expand;
        self
    }

    pub fn allow_crud(mut self, allow: bool) -> Self {
        self.allow_crud = allow;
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

    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height.max(120.0);
        self
    }

    pub fn on_select<S: 'static>(
        mut self,
        f: impl Fn(&mut S, String, &mut Tx) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(move |sa, id, tx| {
            f(sa.downcast::<S>(), id, tx);
        }));
        self
    }

    pub fn on_nodes_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Vec<FileTreeNode>, &mut Tx) + 'static,
    ) -> Self {
        self.on_nodes_change = Some(Rc::new(move |sa, next, tx| {
            f(sa.downcast::<S>(), next, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<FileTreePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_file_tree(self, cx)
    }
}

pub(crate) fn find_node<'a>(nodes: &'a [FileTreeNode], id: &str) -> Option<&'a FileTreeNode> {
    for n in nodes {
        if n.id == id {
            return Some(n);
        }
        if let Some(hit) = find_node(&n.children, id) {
            return Some(hit);
        }
    }
    None
}

pub(crate) fn parent_dir_id(nodes: &[FileTreeNode], target_id: &str) -> Option<String> {
    for n in nodes {
        if n.id == target_id {
            return n.is_dir.then(|| n.id.clone());
        }
        if n.is_dir && n.children.iter().any(|c| c.id == target_id) {
            return Some(n.id.clone());
        }
        if let Some(hit) = parent_dir_id(&n.children, target_id) {
            return Some(hit);
        }
    }
    None
}

pub(crate) fn insert_node(
    nodes: &mut Vec<FileTreeNode>,
    parent_id: Option<&str>,
    new_node: FileTreeNode,
) -> bool {
    match parent_id {
        None => {
            nodes.push(new_node);
            true
        }
        Some(pid) => {
            for n in nodes.iter_mut() {
                if n.id == pid && n.is_dir {
                    n.children.push(new_node);
                    return true;
                }
                if n.is_dir && insert_node(&mut n.children, Some(pid), new_node.clone()) {
                    return true;
                }
            }
            false
        }
    }
}

pub(crate) fn rename_node(nodes: &mut [FileTreeNode], target_id: &str, new_name: &str) -> bool {
    for n in nodes.iter_mut() {
        if n.id == target_id {
            n.name = new_name.to_owned();
            return true;
        }
        if n.is_dir && rename_node(&mut n.children, target_id, new_name) {
            return true;
        }
    }
    false
}

pub(crate) fn delete_node(nodes: &mut Vec<FileTreeNode>, target_id: &str) -> bool {
    let before = nodes.len();
    nodes.retain(|n| n.id != target_id);
    if nodes.len() != before {
        return true;
    }
    for n in nodes.iter_mut() {
        if n.is_dir && delete_node(&mut n.children, target_id) {
            return true;
        }
    }
    false
}

pub(crate) fn collect_all_dirs(nodes: &[FileTreeNode], out: &mut HashSet<String>) {
    for n in nodes {
        if n.is_dir {
            out.insert(n.id.clone());
            collect_all_dirs(&n.children, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_crud_and_git_counts_work() {
        let mut nodes = vec![FileTreeNode::dir(
            "src",
            "src",
            vec![FileTreeNode::file("src/lib.rs", "lib.rs").git(GitFileStatus::Modified)],
        )];
        assert_eq!(nodes[0].git_change_count(), 1);
        assert!(insert_node(
            &mut nodes,
            Some("src"),
            FileTreeNode::file("src/main.rs", "main.rs").git(GitFileStatus::Untracked),
        ));
        assert_eq!(nodes[0].git_change_count(), 2);
        assert!(rename_node(&mut nodes, "src/main.rs", "app.rs"));
        assert_eq!(find_node(&nodes, "src/main.rs").unwrap().name, "app.rs");
        assert!(delete_node(&mut nodes, "src/main.rs"));
        assert_eq!(nodes[0].git_change_count(), 1);
    }
}
