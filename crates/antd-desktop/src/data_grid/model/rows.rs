//! Row backing store abstraction (`GridRows`).

use std::any::TypeId;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::data_grid::model::row_model::GridTreeParentFn;
use crate::data_grid::model::transaction::{GridMutableRows, GridViewportFeed};

type LazyRowGetFn<T> = Rc<dyn Fn(usize) -> T>;
type DynamicRowGetFn<T> = Rc<dyn Fn(usize) -> Option<T>>;
type LazyKeyWriterFn = Rc<dyn Fn(usize, &mut String)>;

pub enum GridRows<T: 'static> {
    Vec(Rc<Vec<T>>),
    Slice(Rc<[T]>),
    Mutable(GridMutableRows<T>),
    Viewport(GridViewportFeed<T>),
    Lazy { len: usize, get: LazyRowGetFn<T>, key_by_index: Option<LazyKeyWriterFn>, source_type_id: Option<TypeId> },
    Dynamic { len: usize, get: DynamicRowGetFn<T>, key_by_index: Option<LazyKeyWriterFn>, source_type_id: Option<TypeId> },
}

impl<T: 'static> Clone for GridRows<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Vec(v) => Self::Vec(Rc::clone(v)),
            Self::Slice(s) => Self::Slice(Rc::clone(s)),
            Self::Mutable(m) => Self::Mutable(m.clone()),
            Self::Viewport(vp) => Self::Viewport(vp.clone()),
            Self::Lazy { len, get, key_by_index, source_type_id } => Self::Lazy { len: *len, get: Rc::clone(get), key_by_index: key_by_index.clone(), source_type_id: *source_type_id },
            Self::Dynamic { len, get, key_by_index, source_type_id } => Self::Dynamic { len: *len, get: Rc::clone(get), key_by_index: key_by_index.clone(), source_type_id: *source_type_id },
        }
    }
}

impl<T: 'static> From<Rc<Vec<T>>> for GridRows<T> { fn from(v: Rc<Vec<T>>) -> Self { Self::Vec(v) } }
impl<T: 'static> From<Rc<[T]>> for GridRows<T> { fn from(s: Rc<[T]>) -> Self { Self::Slice(s) } }
impl<T: 'static> From<Vec<T>> for GridRows<T> { fn from(v: Vec<T>) -> Self { Self::Vec(Rc::new(v)) } }
impl<T: 'static> From<GridMutableRows<T>> for GridRows<T> { fn from(m: GridMutableRows<T>) -> Self { Self::Mutable(m) } }
impl<T: 'static> From<GridViewportFeed<T>> for GridRows<T> { fn from(vp: GridViewportFeed<T>) -> Self { Self::Viewport(vp) } }
impl<T: 'static> Default for GridRows<T> { fn default() -> Self { Self::Vec(Rc::new(Vec::new())) } }
impl<T: Clone + 'static> From<&[T]> for GridRows<T> { fn from(s: &[T]) -> Self { Self::Slice(Rc::from(s.to_vec())) } }

impl<T: 'static> GridRows<T> {
    pub fn lazy<F: Fn(usize) -> T + 'static>(len: usize, get: F) -> Self {
        Self::Lazy { len, get: Rc::new(get), key_by_index: None, source_type_id: (std::mem::size_of::<F>() == 0).then(TypeId::of::<F>) }
    }
    pub fn dynamic<F: Fn(usize) -> Option<T> + 'static>(len: usize, get: F) -> Self {
        Self::Dynamic { len, get: Rc::new(get), key_by_index: None, source_type_id: (std::mem::size_of::<F>() == 0).then(TypeId::of::<F>) }
    }
    pub fn with_key_fn(mut self, write_key: impl Fn(usize, &mut String) + 'static) -> Self {
        if let Self::Lazy { key_by_index, .. } | Self::Dynamic { key_by_index, .. } = &mut self {
            *key_by_index = Some(Rc::new(write_key));
        }
        self
    }
    pub fn len(&self) -> usize {
        match self { Self::Vec(v) => v.len(), Self::Slice(s) => s.len(), Self::Mutable(m) => m.len(), Self::Viewport(vp) => vp.len(), Self::Lazy { len, .. } | Self::Dynamic { len, .. } => *len }
    }
    pub fn is_empty(&self) -> bool { self.len() == 0 }

    /// Flattens nested recursive tree data into `(GridRows, parent_index_lookup)` in `O(N)`.
    pub fn from_nested_tree(roots: Vec<T>, children_of: impl Fn(&T) -> Vec<T>) -> (Self, GridTreeParentFn<T>) {
        let (flat, parents) = crate::data_grid::model::tree_model::flatten_nested_tree(roots, children_of);
        let mut has_children = vec![false; flat.len()];
        for &p in &parents {
            if let Some(pi) = p && pi < has_children.len() { has_children[pi] = true; }
        }
        let tree_fn: GridTreeParentFn<T> = Rc::new(move |_, orig_idx| {
            parents.get(orig_idx).copied().flatten().map(|p| (p, has_children.get(orig_idx).copied().unwrap_or(false)))
        });
        (Self::Vec(Rc::new(flat)), tree_fn)
    }

    pub fn with_row<R>(&self, index: usize, f: impl FnOnce(&T) -> R) -> Option<R> {
        match self {
            Self::Vec(v) => v.get(index).map(f),
            Self::Slice(s) => s.get(index).map(f),
            Self::Mutable(m) => m.with_row(index, f),
            Self::Viewport(vp) => vp.with_row(index, f),
            Self::Lazy { len, get, .. } => (index < *len).then(|| f(&get(index))),
            Self::Dynamic { len, get, .. } => (index < *len).then(|| get(index)).flatten().map(|item| f(&item)),
        }
    }
    pub fn mutable_handle(&self) -> Option<&GridMutableRows<T>> { match self { Self::Mutable(m) => Some(m), _ => None } }
    pub fn viewport_handle(&self) -> Option<&GridViewportFeed<T>> { match self { Self::Viewport(vp) => Some(vp), _ => None } }

    pub(crate) fn write_lazy_key(&self, index: usize, out: &mut String) -> bool {
        match self {
            Self::Lazy { len, key_by_index: Some(wk), .. } | Self::Dynamic { len, key_by_index: Some(wk), .. } if index < *len => { wk(index, out); true }
            _ => false,
        }
    }
    pub(crate) fn key_at(&self, index: usize, fallback: impl FnOnce(&T) -> String) -> Option<String> {
        match self {
            Self::Lazy { len, key_by_index: Some(key), .. } | Self::Dynamic { len, key_by_index: Some(key), .. } if index < *len => {
                let mut out = String::new(); key(index, &mut out); Some(out)
            }
            _ => self.with_row(index, fallback),
        }
    }
    pub(crate) fn identity_hash(&self, explicit_version: Option<u64>) -> u64 {
        let mut h = DefaultHasher::new();
        self.len().hash(&mut h);
        if let Some(v) = explicit_version { 1u8.hash(&mut h); v.hash(&mut h); } else {
            match self {
                Self::Vec(v) => { 0u8.hash(&mut h); (Rc::as_ptr(v) as usize).hash(&mut h); }
                Self::Slice(s) => { 0u8.hash(&mut h); (Rc::as_ptr(s) as *const () as usize).hash(&mut h); }
                Self::Mutable(m) => { 4u8.hash(&mut h); m.ptr_id().hash(&mut h); m.version().hash(&mut h); }
                Self::Viewport(vp) => { 5u8.hash(&mut h); vp.ptr_id().hash(&mut h); vp.version().hash(&mut h); }
                Self::Lazy { source_type_id: Some(t), .. } | Self::Dynamic { source_type_id: Some(t), .. } => { 2u8.hash(&mut h); t.hash(&mut h); }
                Self::Lazy { get, .. } => { 0u8.hash(&mut h); (Rc::as_ptr(get) as *const () as usize).hash(&mut h); }
                Self::Dynamic { get, .. } => { 3u8.hash(&mut h); (Rc::as_ptr(get) as *const () as usize).hash(&mut h); }
            }
        }
        h.finish()
    }
}
