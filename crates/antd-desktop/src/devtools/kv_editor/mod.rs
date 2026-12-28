//! Structured [`KeyValueEditor`] with `Table` ↔ `Bulk .env` bidirectional sync, row up/down
//! reorder, validation status badge, preset templates (`Rust Prod`, `LLM API`, `SCADA Edge`),
//! duplicate-key detection, secret masking, and inline export (`.env` / `JSON` / `cURL` / `Headers`).

pub mod presets;
mod render;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use antd_primitives::context::UiCtx;
use antd_primitives::primitives::PartModifiers;
use rune::{El, StateAccess, TextEdit, Tx};

pub use presets::{
    parse_dotenv_to_rows, preset_llm_api, preset_rust_prod, preset_scada_edge,
    serialize_rows_to_dotenv,
};

/// One row in [`KeyValueEditor`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyValueRow {
    pub id: String,
    pub key: String,
    pub value: String,
    pub enabled: bool,
    pub secret: bool,
}

impl KeyValueRow {
    pub fn new(id: impl Into<String>, key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            value: value.into(),
            enabled: true,
            secret: false,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }
}

/// Export preview format for [`KeyValueEditor`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyValueExportFormat {
    #[default]
    DotEnv,
    Json,
    Curl,
    Headers,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum KvEditMode {
    #[default]
    Table,
    BulkEnv,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct KeyValueEditorUiState {
    pub rows: Option<Vec<KeyValueRow>>,
    pub next_seq: usize,
    pub revealed: HashSet<String>,
    pub edit_mode: KvEditMode,
    pub bulk_draft: TextEdit,
    pub show_export: bool,
    pub export_format: KeyValueExportFormat,
    pub copied_export: bool,
    pub key_drafts: HashMap<String, TextEdit>,
    pub val_drafts: HashMap<String, TextEdit>,
}

/// Semantic sub-parts exposed by [`KeyValueEditor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyValueEditorPart {
    Root,
    Toolbar,
    Table,
    ExportPreview,
}

pub type KvRowsChangeFn = Rc<dyn Fn(StateAccess<'_>, Vec<KeyValueRow>, &mut Tx)>;

/// Interactive `.env` / HTTP header editor with secret mask, bulk sync, presets & strict `0-FPS` idle.
pub struct KeyValueEditor {
    pub(crate) key: String,
    pub(crate) title: Option<String>,
    pub(crate) rows: Vec<KeyValueRow>,
    pub(crate) show_export_default: bool,
    pub(crate) show_presets: bool,
    pub(crate) borderless: bool,
    pub(crate) flex_height: bool,
    pub(crate) max_height: Option<f32>,
    pub(crate) on_change: Option<KvRowsChangeFn>,
    pub(crate) parts: PartModifiers<KeyValueEditorPart>,
}

impl KeyValueEditor {
    pub fn new(key: impl Into<String>, rows: Vec<KeyValueRow>) -> Self {
        Self {
            key: key.into(),
            title: None,
            rows,
            show_export_default: false,
            show_presets: true,
            borderless: false,
            flex_height: false,
            max_height: None,
            on_change: None,
            parts: PartModifiers::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn show_export(mut self, show: bool) -> Self {
        self.show_export_default = show;
        self
    }

    pub fn show_presets(mut self, show: bool) -> Self {
        self.show_presets = show;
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
        self.max_height = Some(height.max(160.0));
        self
    }

    pub fn on_change<S: 'static>(
        mut self,
        f: impl Fn(&mut S, Vec<KeyValueRow>, &mut Tx) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(move |sa, next, tx| {
            f(sa.downcast::<S>(), next, tx);
        }));
        self
    }

    pub fn parts(mut self, parts: PartModifiers<KeyValueEditorPart>) -> Self {
        self.parts = parts;
        self
    }

    pub fn build(self, cx: &UiCtx) -> El {
        render::build_kv_editor(self, cx)
    }
}

pub(crate) fn format_kv_export(rows: &[KeyValueRow], fmt: KeyValueExportFormat) -> String {
    match fmt {
        KeyValueExportFormat::DotEnv => serialize_rows_to_dotenv(rows),
        KeyValueExportFormat::Json => {
            let mut map = serde_json::Map::new();
            for r in rows.iter().filter(|r| r.enabled && !r.key.trim().is_empty()) {
                map.insert(r.key.trim().to_owned(), serde_json::Value::String(r.value.clone()));
            }
            serde_json::to_string_pretty(&serde_json::Value::Object(map)).unwrap_or_default()
        }
        KeyValueExportFormat::Curl => {
            let mut parts = vec!["curl -X POST https://api.example.com/v1/sync".to_owned()];
            for r in rows.iter().filter(|r| r.enabled && !r.key.trim().is_empty()) {
                let k = r.key.trim();
                let v = r.value.replace('\'', "'\\''");
                parts.push(format!("  -H '{k}: {v}'"));
            }
            parts.join(" \\\n")
        }
        KeyValueExportFormat::Headers => rows
            .iter()
            .filter(|r| r.enabled && !r.key.trim().is_empty())
            .map(|r| format!("{}: {}", r.key.trim(), r.value))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dotenv_round_trips_enabled_disabled_and_secrets() {
        let orig = vec![
            KeyValueRow::new("r1", "APP_ENV", "production"),
            KeyValueRow::new("r2", "API_TOKEN", "sk-secret-123").secret(true),
            KeyValueRow::new("r3", "METRICS_ADDR", "127.0.0.1:9090").enabled(false),
        ];
        let serialized = serialize_rows_to_dotenv(&orig);
        assert!(serialized.contains("APP_ENV=production"));
        assert!(serialized.contains("# METRICS_ADDR=127.0.0.1:9090"));
        let parsed = parse_dotenv_to_rows(&serialized, &orig);
        assert_eq!(parsed.len(), 3);
        assert!(parsed[0].enabled);
        assert!(parsed[1].secret);
        assert!(!parsed[2].enabled);
        assert_eq!(parsed[2].value, "127.0.0.1:9090");
    }

    #[test]
    fn curl_export_includes_enabled_headers() {
        let rows = vec![
            KeyValueRow::new("a", "Authorization", "Bearer demo"),
            KeyValueRow::new("b", "X-Skip", "no").enabled(false),
        ];
        let out = format_kv_export(&rows, KeyValueExportFormat::Curl);
        assert!(out.contains("curl -X POST"));
        assert!(out.contains("-H 'Authorization: Bearer demo'"));
        assert!(!out.contains("X-Skip"));
    }
}
