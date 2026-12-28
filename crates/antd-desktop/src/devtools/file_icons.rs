//! Crisp vector IDE file-type icons (`24×24` stroke/fill silhouettes) replacing plain
//! letter badges in `FileTree`, `Dev Workbench` tabs, breadcrumbs, and `DiagnosticsPanel`.

use antd_primitives::core_icons;
use antd_tokens::types::hex;
use rune::{Color, Icon};

/// Rust source (`.rs`) gear silhouette.
pub static FILE_ICON_RUST: Icon = Icon {
    name: "devtools-file-rust",
    view: 24.0,
    body: r#"<path d="M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 2.5v2.4M12 19.1v2.4M4.9 4.9l1.7 1.7M17.4 17.4l1.7 1.7M2.5 12h2.4M19.1 12h2.4M4.9 19.1l1.7-1.7M17.4 6.6l1.7-1.7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><circle cx="12" cy="12" r="7.2" fill="none" stroke="currentColor" stroke-width="1.6"/>"#,
};

/// TypeScript (`.ts`, `.tsx`) angled module glyph.
pub static FILE_ICON_TS: Icon = Icon {
    name: "devtools-file-ts",
    view: 24.0,
    body: r#"<rect x="3" y="3" width="18" height="18" rx="3" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M6.5 9.5h5M9 9.5v6.5M14.2 15.2c.6.6 1.4.8 2.2.8 1.2 0 1.9-.6 1.9-1.5 0-.8-.5-1.2-1.8-1.6-1.3-.4-2-.9-2-1.9 0-1 .9-1.7 2.2-1.7.8 0 1.4.2 1.9.6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// JavaScript (`.js`, `.jsx`, `.mjs`) script glyph.
pub static FILE_ICON_JS: Icon = Icon {
    name: "devtools-file-js",
    view: 24.0,
    body: r#"<rect x="3" y="3" width="18" height="18" rx="3" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M9.5 9.5v5c0 1.1-.6 1.7-1.7 1.7-.7 0-1.2-.2-1.6-.6M13.5 15.2c.6.6 1.3.8 2.1.8 1.2 0 1.9-.6 1.9-1.5 0-.8-.5-1.2-1.8-1.6-1.3-.4-2-.9-2-1.9 0-1 .9-1.7 2.1-1.7.8 0 1.4.2 1.9.6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// JSON (`.json`, `.jsonc`) curly braces glyph.
pub static FILE_ICON_JSON: Icon = Icon {
    name: "devtools-file-json",
    view: 24.0,
    body: r#"<path d="M9 4.5C7 4.5 6.5 5.5 6.5 7.5v2.2c0 1.2-.6 2-1.8 2.3 1.2.3 1.8 1.1 1.8 2.3v2.2c0 2 .5 3 2.5 3M15 4.5c2 0 2.5 1 2.5 3v2.2c0 1.2.6 2 1.8 2.3-1.2.3-1.8 1.1-1.8 2.3v2.2c0 2-.5 3-2.5 3" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// TOML (`.toml`) config sliders/bracket glyph.
pub static FILE_ICON_TOML: Icon = Icon {
    name: "devtools-file-toml",
    view: 24.0,
    body: r#"<path d="M6.5 4.5h-2v15h2M17.5 4.5h2v15h-2M8.5 9h7M12 9v6.5" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// YAML (`.yaml`, `.yml`) structured hierarchy bars glyph.
pub static FILE_ICON_YAML: Icon = Icon {
    name: "devtools-file-yaml",
    view: 24.0,
    body: r#"<path d="M4.5 6.5h6M4.5 12h4.5M9.5 12h10M9.5 17.5h8M14 6.5h5.5" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>"#,
};

/// CSS / SCSS (`.css`, `.scss`) hash glyph.
pub static FILE_ICON_CSS: Icon = Icon {
    name: "devtools-file-css",
    view: 24.0,
    body: r#"<path d="M5 9.5h14M4 14.5h14M10.5 4.5l-2 15M15.5 4.5l-2 15" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>"#,
};

/// WGSL / GLSL shader (`.wgsl`, `.glsl`) prism diamond glyph.
pub static FILE_ICON_WGSL: Icon = Icon {
    name: "devtools-file-wgsl",
    view: 24.0,
    body: r#"<path d="M12 3L20.5 12 12 21 3.5 12 12 3z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M12 3v18M3.5 12h17" fill="none" stroke="currentColor" stroke-width="1.2" opacity="0.65"/>"#,
};

/// Environment / secret config (`.env*`) key-sheet glyph.
pub static FILE_ICON_ENV: Icon = Icon {
    name: "devtools-file-env",
    view: 24.0,
    body: r#"<circle cx="8.5" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="1.9"/><path d="M12.5 12h8M17.5 12v3M20.5 12v2.2" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/>"#,
};

/// Reuses official Ant Design `PROJECT` icon for Kanban board tabs.
pub static FILE_ICON_KANBAN: &Icon = &core_icons::PROJECT;

/// Returns the crisp vector folder icon (closed vs open) and theme-calibrated gold tint.
pub fn folder_icon(expanded: bool, dark: bool) -> (&'static Icon, Color) {
    let icon = if expanded {
        &core_icons::FOLDER_OPEN
    } else {
        &core_icons::FOLDER
    };
    let tint = hex(if dark { 0xE3B341 } else { 0xB45309 });
    (icon, tint)
}

/// Returns the vector file-type icon and semantic color for `name` (no plain letter boxes).
pub fn file_type_icon(name: &str, dark: bool) -> (&'static Icon, Color) {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".rs") {
        (&FILE_ICON_RUST, hex(if dark { 0xFFA657 } else { 0xC2410C }))
    } else if lower.ends_with(".ts") || lower.ends_with(".tsx") {
        (&FILE_ICON_TS, hex(if dark { 0x58A6FF } else { 0x0969DA }))
    } else if lower.ends_with(".js") || lower.ends_with(".jsx") || lower.ends_with(".mjs") {
        (&FILE_ICON_JS, hex(if dark { 0xE3B341 } else { 0x9A6700 }))
    } else if lower.ends_with(".json") || lower.ends_with(".jsonc") {
        (&FILE_ICON_JSON, hex(if dark { 0xF2CC60 } else { 0xA16207 }))
    } else if lower.ends_with(".toml") {
        (&FILE_ICON_TOML, hex(if dark { 0xFF9F6E } else { 0xB45309 }))
    } else if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        (&FILE_ICON_YAML, hex(if dark { 0x56D4DD } else { 0x0E7490 }))
    } else if lower.ends_with(".css") || lower.ends_with(".scss") {
        (&FILE_ICON_CSS, hex(if dark { 0x79C0FF } else { 0x1D4ED8 }))
    } else if lower.ends_with(".md") || lower.ends_with(".mdx") {
        (
            &core_icons::FILE_MARKDOWN,
            hex(if dark { 0x79C0FF } else { 0x0550AE }),
        )
    } else if lower.ends_with(".wgsl") || lower.ends_with(".glsl") {
        (&FILE_ICON_WGSL, hex(if dark { 0xD2A8FF } else { 0x722ED1 }))
    } else if lower == ".env" || lower.starts_with(".env.") || lower.ends_with(".env") {
        (&FILE_ICON_ENV, hex(if dark { 0x56D364 } else { 0x15803D }))
    } else if lower.ends_with(".kanban") {
        (FILE_ICON_KANBAN, hex(if dark { 0xB392F0 } else { 0x6D28D9 }))
    } else {
        (
            &core_icons::FILE_TEXT,
            hex(if dark { 0x8B949E } else { 0x57606A }),
        )
    }
}

/// Infers a syntax-highlighting language tag from a filename or path.
pub fn detect_language_from_name(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".rs") {
        "rust"
    } else if lower.ends_with(".ts") || lower.ends_with(".tsx") {
        "ts"
    } else if lower.ends_with(".js") || lower.ends_with(".jsx") || lower.ends_with(".mjs") {
        "js"
    } else if lower.ends_with(".json") || lower.ends_with(".jsonc") {
        "json"
    } else if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        "yaml"
    } else if lower.ends_with(".toml") {
        "toml"
    } else if lower.ends_with(".css") || lower.ends_with(".scss") {
        "css"
    } else if lower.ends_with(".md") || lower.ends_with(".mdx") {
        "markdown"
    } else if lower.ends_with(".wgsl") {
        "wgsl"
    } else if lower.ends_with(".env") || lower.contains(".env.") {
        "toml"
    } else {
        "text"
    }
}
