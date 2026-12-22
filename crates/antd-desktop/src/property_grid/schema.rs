//! Declarative property item schema (`PropertyItem`, `PropertyKind`, `PropertyValue`,
//! `PropertyAlign`, `PropertyEnumOption`) for [`PropertyGrid`](super::PropertyGrid).

use std::fmt;
use std::path::PathBuf;

use rune::Color;

use antd_primitives::primitives::Slot;

/// Horizontal or vertical alignment value edited by [`PropertyKind::Align`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PropertyAlign {
    #[default]
    Start,
    Center,
    End,
    Stretch,
}

/// Option entry for [`PropertyKind::Enum`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyEnumOption {
    pub value: String,
    pub label: String,
}

impl PropertyEnumOption {
    /// Creates an enum option with stored `value` and display `label`.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// Editor schema kind for a [`PropertyItem`].
#[derive(Clone, Debug, PartialEq)]
pub enum PropertyKind {
    Bool,
    Number {
        min: Option<f64>,
        max: Option<f64>,
        step: f64,
        precision: Option<usize>,
        suffix: Option<String>,
    },
    Text {
        placeholder: Option<String>,
    },
    ReadOnly,
    Enum {
        options: Vec<PropertyEnumOption>,
    },
    Color {
        presets: Vec<Color>,
    },
    DateTime {
        format_hint: Option<String>,
    },
    Path {
        directory: bool,
        allowed_extensions: Vec<String>,
    },
    Align {
        vertical: bool,
    },
}

/// Typed property value carried by [`PropertyItem`] and [`PropertyGrid`](super::PropertyGrid) change callbacks.
#[derive(Clone, Debug, PartialEq)]
pub enum PropertyValue {
    Bool(bool),
    Number(f64),
    Text(String),
    Enum(String),
    Color(Color),
    DateTime(String),
    Path(PathBuf),
    Align(PropertyAlign),
}

impl PropertyValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(v) | Self::Enum(v) | Self::DateTime(v) => Some(v.as_str()),
            _ => None,
        }
    }

    pub fn as_color(&self) -> Option<Color> {
        match self {
            Self::Color(c) => Some(*c),
            _ => None,
        }
    }

    pub fn as_path(&self) -> Option<&PathBuf> {
        match self {
            Self::Path(p) => Some(p),
            _ => None,
        }
    }

    pub fn as_align(&self) -> Option<PropertyAlign> {
        match self {
            Self::Align(a) => Some(*a),
            _ => None,
        }
    }
}

pub(crate) fn values_match(a: &PropertyValue, b: &PropertyValue) -> bool {
    match (a, b) {
        (PropertyValue::Number(x), PropertyValue::Number(y)) => x.to_bits() == y.to_bits(),
        _ => a == b,
    }
}

/// Single property row definition for [`PropertyGrid`](super::PropertyGrid).
#[derive(Clone)]
pub struct PropertyItem {
    pub key: String,
    pub label: String,
    pub category: Option<String>,
    pub description: Option<String>,
    pub kind: PropertyKind,
    pub value: PropertyValue,
    pub read_only: bool,
    pub disabled: bool,
    pub custom_editor: Option<Slot>,
}

impl fmt::Debug for PropertyItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyItem")
            .field("key", &self.key)
            .field("label", &self.label)
            .field("category", &self.category)
            .field("kind", &self.kind)
            .field("value", &self.value)
            .field("read_only", &self.read_only)
            .field("disabled", &self.disabled)
            .field("has_custom_editor", &self.custom_editor.is_some())
            .finish()
    }
}

impl PropertyItem {
    fn base(
        key: impl Into<String>,
        label: impl Into<String>,
        kind: PropertyKind,
        value: PropertyValue,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            category: None,
            description: None,
            kind,
            value,
            read_only: false,
            disabled: false,
            custom_editor: None,
        }
    }

    pub fn bool(key: impl Into<String>, label: impl Into<String>, value: bool) -> Self {
        Self::base(key, label, PropertyKind::Bool, PropertyValue::Bool(value))
    }

    pub fn number(key: impl Into<String>, label: impl Into<String>, value: f64) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Number {
                min: None,
                max: None,
                step: 1.0,
                precision: None,
                suffix: None,
            },
            PropertyValue::Number(value),
        )
    }

    pub fn text(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Text { placeholder: None },
            PropertyValue::Text(value.into()),
        )
    }

    pub fn read_only_text(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        let mut item = Self::base(
            key,
            label,
            PropertyKind::ReadOnly,
            PropertyValue::Text(value.into()),
        );
        item.read_only = true;
        item
    }

    pub fn enum_select(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
        options: Vec<PropertyEnumOption>,
    ) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Enum { options },
            PropertyValue::Enum(value.into()),
        )
    }

    pub fn color(key: impl Into<String>, label: impl Into<String>, value: Color) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Color {
                presets: Vec::new(),
            },
            PropertyValue::Color(value),
        )
    }

    pub fn date_time(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::DateTime { format_hint: None },
            PropertyValue::DateTime(value.into()),
        )
    }

    pub fn path(
        key: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<PathBuf>,
    ) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Path {
                directory: false,
                allowed_extensions: Vec::new(),
            },
            PropertyValue::Path(value.into()),
        )
    }

    pub fn align(key: impl Into<String>, label: impl Into<String>, value: PropertyAlign) -> Self {
        Self::base(
            key,
            label,
            PropertyKind::Align { vertical: false },
            PropertyValue::Align(value),
        )
    }

    pub fn category(mut self, category: impl Into<String>) -> Self {
        self.category = Some(category.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn kind(mut self, kind: PropertyKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn custom_editor(mut self, editor: impl Into<Slot>) -> Self {
        self.custom_editor = Some(editor.into());
        self
    }

    pub fn number_range(mut self, min: f64, max: f64, step: f64) -> Self {
        if let PropertyKind::Number {
            min: m0,
            max: m1,
            step: st,
            ..
        } = &mut self.kind
        {
            *m0 = Some(min.min(max));
            *m1 = Some(min.max(max));
            *st = if step.is_finite() && step > 0.0 {
                step
            } else {
                1.0
            };
        }
        self
    }

    pub fn precision(mut self, precision: usize) -> Self {
        if let PropertyKind::Number { precision: p, .. } = &mut self.kind {
            *p = Some(precision);
        }
        self
    }

    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        if let PropertyKind::Number { suffix: s, .. } = &mut self.kind {
            *s = Some(suffix.into());
        }
        self
    }

    pub fn presets(mut self, presets: Vec<Color>) -> Self {
        if let PropertyKind::Color { presets: p } = &mut self.kind {
            *p = presets;
        }
        self
    }

    pub fn directory(mut self, directory: bool) -> Self {
        if let PropertyKind::Path { directory: d, .. } = &mut self.kind {
            *d = directory;
        }
        self
    }

    pub fn allowed_extensions(mut self, exts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        if let PropertyKind::Path {
            allowed_extensions, ..
        } = &mut self.kind
        {
            *allowed_extensions = exts.into_iter().map(Into::into).collect();
        }
        self
    }

    pub fn vertical(mut self, vertical: bool) -> Self {
        if let PropertyKind::Align { vertical: v } = &mut self.kind {
            *v = vertical;
        }
        self
    }
}
