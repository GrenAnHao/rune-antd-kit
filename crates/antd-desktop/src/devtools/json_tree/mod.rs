//! Collapsible typed [`JsonTree`] / [`ObjectInspector`] with vertical indent guides, inline
//! primitive editing (`Enter` commit / `Escape` rollback), depth quick-select (`D1`/`D2`/`D3`/`All`),
//! search highlight + `Prev`/`Next` jump, and `Tree` ↔ `Raw JSON` toggle.

mod render;

use std::collections::HashSet;
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{El, StateAccess, TextEdit, Tx};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum JsonViewMode {
    #[default]
    Tree,
    Raw,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct JsonTreeUiState {
    pub expanded: HashSet<String>,
    pub query: TextEdit,
    pub active_match_idx: usize,
    pub view_mode: JsonViewMode,
    pub edited_root: Option<Value>,
    pub editing_path: Option<String>,
    pub edit_draft: TextEdit,
    pub edit_error: bool,
    pub copied_path: Option<String>,
    pub copied_tag: Option<String>,
}

/// Semantic sub-parts exposed by [`JsonTree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JsonTreePart {
    Root,
    Toolbar,
    Viewport,
}

pub type JsonChangeFn = Rc<dyn Fn(StateAccess<'_>, Value, &mut Tx)>;

/// Collapsible typed JSON / Object Inspector with inline editing and strict `0-FPS` idle.
pub struct JsonTree {
    pub(crate) key: String,
    pub(crate) title: Option<String>,
    pub(crate) value: Value,
    pub(crate) default_expand_depth: usize,
    pub(crate) max_height: f32,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) allow_edit: bool,
    pub(crate) on_change: Option<JsonChangeFn>,
    pub(crate) parts: PartModifiers<JsonTreePart>,
}

impl JsonTree {
    pub fn new(key: impl Into<String>, value: Value) -> Self {
        Self {
            key: key.into(),
            title: None,
            value,
            default_expand_depth: 2,
            max_height: 360.0,
            borderless: false,
            flex_height: false,
            allow_edit: true,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn from_json_str(key: impl Into<String>, json: &str) -> Result<Self, serde_json::Error> {
        let value: Value = serde_json::from_str(json)?;
        Ok(Self::new(key, value))
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn default_expand_depth(mut self, depth: usize) -> Self {
        self.default_expand_depth = depth;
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

    pub fn allow_edit(mut self, allow: bool) -> Self {
        self.allow_edit = allow;
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Value, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, v, tx| {
            f(sa.downcast::<S>(), v, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<JsonTreePart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_json_tree(self, cx)
    }
}

/// Canonical alias matching developer-tools naming conventions.
pub type ObjectInspector = JsonTree;

/// Parses a user-edited string back into the JSON primitive matching `orig`'s variant.
/// Strings accept either bare text (`hello`) or quoted JSON strings (`"hello"`).
pub(crate) fn parse_primitive_edit(orig: &Value, raw: &str) -> Result<Value, ()> {
    let trimmed = raw.trim();
    match orig {
        Value::String(_) => {
            if trimmed.starts_with('"')
                && trimmed.ends_with('"')
                && let Ok(Value::String(s)) = serde_json::from_str::<Value>(trimmed)
            {
                return Ok(Value::String(s));
            }
            Ok(Value::String(raw.to_owned()))
        }
        Value::Number(_) => {
            let parsed: Value = serde_json::from_str(trimmed).map_err(|_| ())?;
            if parsed.is_number() {
                Ok(parsed)
            } else {
                Err(())
            }
        }
        Value::Bool(_) => match trimmed.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(Value::Bool(true)),
            "false" | "0" => Ok(Value::Bool(false)),
            _ => Err(()),
        },
        Value::Null => {
            if trimmed.eq_ignore_ascii_case("null") || trimmed.is_empty() {
                Ok(Value::Null)
            } else {
                serde_json::from_str::<Value>(trimmed).map_err(|_| ())
            }
        }
        _ => Err(()),
    }
}

/// Formats a JSON primitive for pre-filling the inline editor input.
pub(crate) fn format_primitive_draft(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        _ => v.to_string(),
    }
}

/// Mutates a nested JSON node identified by a `$`-rooted JSONPath (e.g. `$.gpu.idle_fps` or
/// `$.nodes[0].load`). Returns `true` when updated.
pub(crate) fn set_value_at_path(root: &mut Value, path: &str, new_val: Value) -> bool {
    if path == "$" {
        *root = new_val;
        return true;
    }
    let Some(mut rest) = path.strip_prefix('$') else {
        return false;
    };
    let mut cur = root;
    while !rest.is_empty() {
        if let Some(after_dot) = rest.strip_prefix('.') {
            let end = after_dot
                .find(['.', '['])
                .unwrap_or(after_dot.len());
            let key = &after_dot[..end];
            rest = &after_dot[end..];
            match cur.as_object_mut() {
                Some(map) => {
                    let Some(next) = map.get_mut(key) else {
                        return false;
                    };
                    cur = next;
                }
                None => return false,
            }
        } else if let Some(after_br) = rest.strip_prefix('[') {
            let Some(close) = after_br.find(']') else {
                return false;
            };
            let idx_str = &after_br[..close];
            let Ok(idx) = idx_str.parse::<usize>() else {
                return false;
            };
            rest = &after_br[(close + 1)..];
            match cur.as_array_mut() {
                Some(arr) => {
                    let Some(next) = arr.get_mut(idx) else {
                        return false;
                    };
                    cur = next;
                }
                None => return false,
            }
        } else {
            return false;
        }
    }
    *cur = new_val;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn primitive_parse_and_path_mutation() {
        let mut root = json!({
            "service": "gateway",
            "gpu": { "idle_fps": 0, "ok": true },
            "nodes": [{ "load": 0.5 }]
        });
        assert_eq!(parse_primitive_edit(&json!(0), "60"), Ok(json!(60)));
        assert_eq!(parse_primitive_edit(&json!(0), "nope"), Err(()));
        assert_eq!(parse_primitive_edit(&json!(true), "false"), Ok(json!(false)));
        assert_eq!(parse_primitive_edit(&json!("a"), "hello"), Ok(json!("hello")));
        assert!(set_value_at_path(&mut root, "$.gpu.idle_fps", json!(60)));
        assert!(set_value_at_path(&mut root, "$.nodes[0].load", json!(0.85)));
        assert_eq!(root["gpu"]["idle_fps"], json!(60));
        assert_eq!(root["nodes"][0]["load"], json!(0.85));
    }
}
