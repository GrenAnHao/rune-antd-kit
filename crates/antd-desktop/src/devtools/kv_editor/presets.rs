//! Built-in environment preset templates and bidirectional `.env` ↔ row serialization for
//! [`KeyValueEditor`].

use super::KeyValueRow;

/// Formats `rows` into canonical `.env` syntax. Disabled rows are emitted as `# KEY=VALUE`
/// comments so toggling back to Table mode restores them intact.
pub fn serialize_rows_to_dotenv(rows: &[KeyValueRow]) -> String {
    let mut lines = Vec::with_capacity(rows.len());
    for r in rows {
        let key = r.key.trim();
        if key.is_empty() && r.value.is_empty() {
            continue;
        }
        let val = if r.value.contains(['\n', '\r']) {
            let escaped = r.value.replace('\\', "\\\\").replace('\n', "\\n");
            format!("\"{escaped}\"")
        } else if r.value.contains('#') && !r.value.starts_with('"') {
            format!("\"{}\"", r.value)
        } else {
            r.value.clone()
        };
        if r.enabled {
            lines.push(format!("{key}={val}"));
        } else {
            lines.push(format!("# {key}={val}"));
        }
    }
    lines.join("\n")
}

/// Parses `.env` text back into [`KeyValueRow`] entries, preserving `secret` flags from
/// `existing_rows` (or heuristically detecting `SECRET` / `TOKEN` / `PASSWORD` / `API_KEY`
/// names for brand-new keys) and round-tripping `# KEY=VAL` lines as disabled rows.
pub fn parse_dotenv_to_rows(text: &str, existing_rows: &[KeyValueRow]) -> Vec<KeyValueRow> {
    let mut out = Vec::new();
    let mut seq = 1usize;
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (enabled, body) = if let Some(commented) = trimmed.strip_prefix('#') {
            let c = commented.trim();
            if c.contains('=') {
                (false, c)
            } else {
                continue;
            }
        } else {
            (true, trimmed)
        };
        let body = body.strip_prefix("export ").unwrap_or(body).trim();
        let Some((k_raw, v_raw)) = body.split_once('=') else {
            continue;
        };
        let key = k_raw.trim();
        if key.is_empty() {
            continue;
        }
        let mut val = v_raw.trim().to_owned();
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = val[1..val.len() - 1].replace("\\n", "\n");
        }
        let prev = existing_rows.iter().find(|r| r.key.trim() == key);
        let id = prev
            .map(|r| r.id.clone())
            .filter(|id| !out.iter().any(|x: &KeyValueRow| x.id == *id))
            .unwrap_or_else(|| {
                let id_str = format!("env-{seq}");
                seq += 1;
                id_str
            });
        let secret = prev
            .map(|r| r.secret)
            .unwrap_or_else(|| looks_like_secret_key(key));
        out.push(
            KeyValueRow::new(id, key, val)
                .enabled(enabled)
                .secret(secret),
        );
    }
    out
}

pub(crate) fn looks_like_secret_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    upper.contains("SECRET")
        || upper.contains("TOKEN")
        || upper.contains("PASSWORD")
        || upper.contains("API_KEY")
        || upper.ends_with("_KEY")
}

pub(crate) fn is_valid_env_key(key: &str) -> bool {
    let k = key.trim();
    if k.is_empty() {
        return true;
    }
    let mut chars = k.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    first_ok && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

/// Built-in preset: **Rust Prod**.
pub fn preset_rust_prod() -> Vec<KeyValueRow> {
    vec![
        KeyValueRow::new("rp-1", "RUST_LOG", "info,antd_rune=debug"),
        KeyValueRow::new("rp-2", "APP_ENV", "production"),
        KeyValueRow::new("rp-3", "BIND_ADDR", "0.0.0.0:8443"),
        KeyValueRow::new("rp-4", "DATABASE_URL", "postgres://app:prod-secret@db:5432/core")
            .secret(true),
        KeyValueRow::new("rp-5", "TOKIO_WORKER_THREADS", "8"),
        KeyValueRow::new("rp-6", "METRICS_ENDPOINT", "127.0.0.1:9100").enabled(false),
    ]
}

/// Built-in preset: **LLM API**.
pub fn preset_llm_api() -> Vec<KeyValueRow> {
    vec![
        KeyValueRow::new("llm-1", "LLM_BASE_URL", "https://api.llm.example/v1"),
        KeyValueRow::new("llm-2", "LLM_API_KEY", "sk-demo-9f8a7b6c5d4e").secret(true),
        KeyValueRow::new("llm-3", "LLM_MODEL", "model-mini"),
        KeyValueRow::new("llm-4", "LLM_TIMEOUT_MS", "30000"),
        KeyValueRow::new("llm-5", "LLM_MAX_RETRIES", "3"),
    ]
}

/// Built-in preset: **SCADA Edge**.
pub fn preset_scada_edge() -> Vec<KeyValueRow> {
    vec![
        KeyValueRow::new("sc-1", "PLC_OPCUA_ENDPOINT", "opc.tcp://10.10.4.12:4840"),
        KeyValueRow::new("sc-2", "MODBUS_SLAVE_ID", "7"),
        KeyValueRow::new("sc-3", "POLL_INTERVAL_MS", "250"),
        KeyValueRow::new("sc-4", "EDGE_AUTH_TOKEN", "edg-tok-77a42c90b1").secret(true),
        KeyValueRow::new("sc-5", "ALARM_ESCALATION_SEC", "15"),
        KeyValueRow::new("sc-6", "SAFE_SIM_MODE", "true").enabled(false),
    ]
}
