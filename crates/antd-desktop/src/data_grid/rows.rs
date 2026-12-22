//! Row backing store abstraction (`GridRows`) supporting eager `Vec`/`Slice`, lazy O(1)
//! generators, and dynamic row providers used by server-side / infinite models.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Zero-copy or lazy backing data source for [`VirtualDataGrid`](super::VirtualDataGrid).
pub enum GridRows<T: 'static> {
    Vec(Rc<Vec<T>>),
    Slice(Rc<[T]>),
    Lazy {
        len: usize,
        get: Rc<dyn Fn(usize) -> T>,
        key_by_index: Option<Rc<dyn Fn(usize, &mut String)>>,
        source_type_id: Option<std::any::TypeId>,
    },
    /// Dynamic provider returning `None` for unloaded/missing rows (infinite/server-side models).
    Dynamic {
        len: usize,
        get: Rc<dyn Fn(usize) -> Option<T>>,
        key_by_index: Option<Rc<dyn Fn(usize, &mut String)>>,
        source_type_id: Option<std::any::TypeId>,
    },
}

impl<T: 'static> Clone for GridRows<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Vec(v) => Self::Vec(Rc::clone(v)),
            Self::Slice(s) => Self::Slice(Rc::clone(s)),
            Self::Lazy { len, get, key_by_index, source_type_id } => Self::Lazy {
                len: *len, get: Rc::clone(get), key_by_index: key_by_index.clone(),
                source_type_id: *source_type_id,
            },
            Self::Dynamic { len, get, key_by_index, source_type_id } => Self::Dynamic {
                len: *len, get: Rc::clone(get), key_by_index: key_by_index.clone(),
                source_type_id: *source_type_id,
            },
        }
    }
}

impl<T: 'static> From<Rc<Vec<T>>> for GridRows<T> { fn from(v: Rc<Vec<T>>) -> Self { Self::Vec(v) } }
impl<T: 'static> From<Rc<[T]>> for GridRows<T> { fn from(s: Rc<[T]>) -> Self { Self::Slice(s) } }
impl<T: 'static> From<Vec<T>> for GridRows<T> { fn from(v: Vec<T>) -> Self { Self::Vec(Rc::new(v)) } }
impl<T: 'static> Default for GridRows<T> { fn default() -> Self { Self::Vec(Rc::new(Vec::new())) } }
impl<T: Clone + 'static> From<&[T]> for GridRows<T> { fn from(s: &[T]) -> Self { Self::Slice(Rc::from(s.to_vec())) } }

impl<T: 'static> GridRows<T> {
    /// Creates a lazily computed virtual row provider for very large datasets.
    pub fn lazy<F: Fn(usize) -> T + 'static>(len: usize, get: F) -> Self {
        let source_type_id = (std::mem::size_of::<F>() == 0).then(std::any::TypeId::of::<F>);
        Self::Lazy { len, get: Rc::new(get), key_by_index: None, source_type_id }
    }

    /// Creates a dynamic provider whose rows may be absent (`None` renders a blank placeholder).
    pub fn dynamic<F: Fn(usize) -> Option<T> + 'static>(len: usize, get: F) -> Self {
        let source_type_id = (std::mem::size_of::<F>() == 0).then(std::any::TypeId::of::<F>);
        Self::Dynamic { len, get: Rc::new(get), key_by_index: None, source_type_id }
    }

    /// Attaches an optional O(1) `orig_index -> row_id` formatter for lazy/dynamic datasets.
    pub fn with_key_fn(mut self, write_key: impl Fn(usize, &mut String) + 'static) -> Self {
        match &mut self {
            Self::Lazy { key_by_index, .. } | Self::Dynamic { key_by_index, .. } => {
                *key_by_index = Some(Rc::new(write_key));
            }
            _ => {}
        }
        self
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Vec(v) => v.len(),
            Self::Slice(s) => s.len(),
            Self::Lazy { len, .. } | Self::Dynamic { len, .. } => *len,
        }
    }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    pub fn with_row<R>(&self, index: usize, f: impl FnOnce(&T) -> R) -> Option<R> {
        match self {
            Self::Vec(v) => v.get(index).map(f),
            Self::Slice(s) => s.get(index).map(f),
            Self::Lazy { len, get, .. } => (index < *len).then(|| f(&get(index))),
            Self::Dynamic { len, get, .. } => {
                (index < *len).then(|| get(index)).flatten().map(|item| f(&item))
            }
        }
    }

    pub(crate) fn write_lazy_key(&self, index: usize, out: &mut String) -> bool {
        match self {
            Self::Lazy { len, key_by_index: Some(write_key), .. }
            | Self::Dynamic { len, key_by_index: Some(write_key), .. }
                if index < *len =>
            {
                write_key(index, out);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn key_at(&self, index: usize, fallback: impl FnOnce(&T) -> String) -> Option<String> {
        match self {
            Self::Lazy { len, key_by_index: Some(key), .. }
            | Self::Dynamic { len, key_by_index: Some(key), .. }
                if index < *len =>
            {
                let mut out = String::new();
                key(index, &mut out);
                Some(out)
            }
            _ => self.with_row(index, fallback),
        }
    }

    pub(crate) fn identity_hash(&self, explicit_version: Option<u64>) -> u64 {
        let mut h = DefaultHasher::new();
        self.len().hash(&mut h);
        if let Some(v) = explicit_version {
            1u8.hash(&mut h);
            v.hash(&mut h);
        } else {
            match self {
                Self::Vec(v) => {
                    0u8.hash(&mut h);
                    (Rc::as_ptr(v) as usize).hash(&mut h);
                }
                Self::Slice(s) => {
                    0u8.hash(&mut h);
                    (Rc::as_ptr(s) as *const () as usize).hash(&mut h);
                }
                Self::Lazy { source_type_id: Some(tid), .. }
                | Self::Dynamic { source_type_id: Some(tid), .. } => {
                    2u8.hash(&mut h);
                    tid.hash(&mut h);
                }
                Self::Lazy { get, .. } => {
                    0u8.hash(&mut h);
                    (Rc::as_ptr(get) as *const () as usize).hash(&mut h);
                }
                Self::Dynamic { get, .. } => {
                    3u8.hash(&mut h);
                    (Rc::as_ptr(get) as *const () as usize).hash(&mut h);
                }
            }
        }
        h.finish()
    }
}
