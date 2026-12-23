//! Formula autocomplete suggestions (functions and column IDs) when editing `=...` cells.

/// One autocomplete suggestion entry for inline formula editing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormulaSuggestion {
    pub label: String,
    pub insert: String,
    pub is_function: bool,
}

pub(crate) const BUILTIN_FUNCTIONS: &[&str] = &[
    "SUM", "AVG", "AVERAGE", "MIN", "MAX", "COUNT", "COUNTA", "IF", "IFERROR", "AND", "OR", "NOT",
    "ISBLANK", "ROUND", "ABS", "FLOOR", "CEIL", "SQRT", "POWER", "MOD", "CONCAT", "LEN", "LOWER",
    "UPPER", "TRIM", "LEFT", "RIGHT", "MID", "COALESCE",
];

/// Returns matching function and `[colId]` suggestions for the token immediately preceding the
/// end of `draft`.
pub fn suggest_formula_completions(draft: &str, column_ids: &[String]) -> Vec<FormulaSuggestion> {
    let trimmed = draft.trim_start();
    if !trimmed.starts_with('=') {
        return Vec::new();
    }
    let body = &trimmed[1..];
    // Extract active trailing token after delimiters.
    let split = body
        .rfind(|c: char| matches!(c, '(' | ')' | ',' | '+' | '-' | '*' | '/' | ':' | ' ' | '&' | '=' | '<' | '>'))
        .map_or(0, |i| i + 1);
    let token = body[split..].trim();
    if token.starts_with('[') {
        let needle = token.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
        return column_ids
            .iter()
            .filter(|id| needle.is_empty() || id.to_ascii_lowercase().contains(&needle))
            .map(|id| FormulaSuggestion {
                label: format!("[{id}]"),
                insert: format!("[{id}]"),
                is_function: false,
            })
            .collect();
    }
    let needle = token.to_ascii_uppercase();
    let mut out = Vec::new();
    for &fn_name in BUILTIN_FUNCTIONS {
        if needle.is_empty() || fn_name.starts_with(&needle) {
            out.push(FormulaSuggestion {
                label: format!("{fn_name}(...)"),
                insert: format!("{fn_name}("),
                is_function: true,
            });
        }
    }
    for id in column_ids {
        if !needle.is_empty() && id.to_ascii_uppercase().contains(&needle) {
            out.push(FormulaSuggestion {
                label: format!("[{id}]"),
                insert: format!("[{id}]"),
                is_function: false,
            });
        }
    }
    out
}
