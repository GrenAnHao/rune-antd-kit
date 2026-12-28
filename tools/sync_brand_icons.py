#!/usr/bin/env python3
"""Syncs extended vector icons from configurable primary and secondary source directories
into `crates/antd-desktop/src/brand_icons/`.

Outputs:
  - `crates/antd-desktop/src/brand_icons/brands_a_m.rs`  (brands A..=M statics)
  - `crates/antd-desktop/src/brand_icons/brands_n_z.rs`  (brands N..=Z statics)
  - `crates/antd-desktop/src/brand_icons/catalog.rs`     (`ALL_BRAND_ICONS: &[BrandIconMeta]`)
  - `crates/antd-desktop/src/brand_icons/stroke_extra.rs` (37 extended stroke icons + `STROKE_*` aliases)
  - `crates/antd-desktop/src/brand_icons/model_map.rs`   (`MODEL_MAPPINGS` + `PROVIDER_MAPPINGS`)

Zero external dependencies (Python 3.10+ stdlib only).
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def resolve_ref_root() -> Path:
    local_ref = ROOT / ".ref"
    if local_ref.exists():
        return local_ref
    try:
        common = subprocess.check_output(
            ["git", "-C", str(ROOT), "rev-parse", "--git-common-dir"],
            text=True,
            stderr=subprocess.DEVNULL,
        ).strip()
        if common:
            common_path = Path(common)
            if not common_path.is_absolute():
                common_path = (ROOT / common_path).resolve()
            cand = common_path.parent / ".ref"
            if cand.exists():
                return cand
    except Exception:
        pass
    return local_ref


REF_ROOT = resolve_ref_root()
PRIMARY_ICONS_DIR = Path(os.environ["ANTD_PRIMARY_ICONS_DIR"]) if os.environ.get("ANTD_PRIMARY_ICONS_DIR") else (REF_ROOT / "brand-icons-src")
SECONDARY_ICONS_DIR = Path(os.environ["ANTD_SECONDARY_ICONS_DIR"]) if os.environ.get("ANTD_SECONDARY_ICONS_DIR") else (REF_ROOT / "extra-icons-src")
OUT_DIR = ROOT / "crates" / "antd-desktop" / "src" / "brand_icons"

BRANDS_A_M_RS = OUT_DIR / "brands_a_m.rs"
BRANDS_N_Z_RS = OUT_DIR / "brands_n_z.rs"
CATALOG_RS = OUT_DIR / "catalog.rs"
STROKE_RS = OUT_DIR / "stroke_extra.rs"
MODEL_MAP_RS = OUT_DIR / "model_map.rs"

SKIP_PRIMARY_DIRS = {"components", "features", "hooks", "icons", "styles", "types", "utils"}

AUTH_BRANDS = {
    "Auth0",
    "Authelia",
    "Authentik",
    "Casdoor",
    "Clerk",
    "Logto",
    "MicrosoftEntra",
    "NextAuth",
    "Zitadel",
}

MESSAGING_BRANDS = {
    "DingTalk",
    "Discord",
    "GoogleChat",
    "IMessage",
    "Lark",
    "Line",
    "MicrosoftTeams",
    "QQ",
    "Slack",
    "Telegram",
    "WeChat",
    "WeCom",
    "WhatsApp",
}

CAMEL_ATTR_MAP = {
    "fillRule=": "fill-rule=",
    "fillOpacity=": "fill-opacity=",
    "clipRule=": "clip-rule=",
    "clipPath=": "clip-path=",
    "strokeWidth=": "stroke-width=",
    "strokeLinecap=": "stroke-linecap=",
    "strokeLinejoin=": "stroke-linejoin=",
    "strokeMiterlimit=": "stroke-miterlimit=",
    "strokeOpacity=": "stroke-opacity=",
    "strokeDasharray=": "stroke-dasharray=",
    "strokeDashoffset=": "stroke-dashoffset=",
    "stopColor=": "stop-color=",
    "stopOpacity=": "stop-opacity=",
    "colorInterpolationFilters=": "color-interpolation-filters=",
    "floodOpacity=": "flood-opacity=",
    "floodColor=": "flood-color=",
    "xlinkHref=": "xlink:href=",
    "className=": "class=",
}

# Exact names that must never collide with antd-primitives/antd-widgets icon constants.
ANTD_ICON_FILES = [
    ROOT / "crates" / "antd-primitives" / "src" / "core_icons.rs",
    ROOT / "crates" / "antd-widgets" / "src" / "icons" / "outlined.rs",
    ROOT / "crates" / "antd-widgets" / "src" / "icons" / "filled.rs",
    ROOT / "crates" / "antd-widgets" / "src" / "icons" / "illustrations.rs",
]


@dataclass
class BrandData:
    source: str  # "primary" | "secondary"
    folder: str
    const_name: str
    slug: str
    title: str
    category: str  # "Ai" | "Auth" | "Messaging"
    color_primary_u32: str
    mono_body: str | None  # None when mono aliases color (CogVideo, CogView)
    mono_is_full_svg: bool
    color_svg: str | None
    inner_body: str | None
    inner_is_full_svg: bool
    avatar_variant: str  # "Mono" | "Color" | "Inner"
    avatar_fg_u32: str | None
    avatar_icon_scale: float
    notice: str | None


def to_snake(name: str) -> str:
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    return s.lower()


def to_kebab(name: str) -> str:
    return to_snake(name).replace("_", "-")


def to_screaming(name: str) -> str:
    out = re.sub(r"[^A-Za-z0-9]+", "_", to_snake(name)).strip("_").upper()
    if not out or out[0].isdigit():
        out = f"BRAND_{out}"
    return out


def parse_hex_u32(raw: str) -> str:
    s = raw.strip()
    m = re.search(r"#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b", s)
    if not m:
        if "black" in s.lower():
            return "0x000000"
        if "white" in s.lower():
            return "0xFFFFFF"
        return "0x000000"
    h = m.group(1)
    if len(h) == 3:
        h = "".join(ch * 2 for ch in h)
    return f"0x{h.upper()}"


def rust_raw_str(s: str) -> str:
    hashes = "#"
    while f'"{hashes}' in s:
        hashes += "#"
    return f'r{hashes}"{s}"{hashes}'


def escape_rust_str(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"')


def load_antd_reserved_names() -> set[str]:
    names: set[str] = set()
    for p in ANTD_ICON_FILES:
        if p.exists():
            txt = p.read_text(encoding="utf-8")
            names.update(re.findall(r"^pub static ([A-Z0-9_]+):\s*Icon\b", txt, flags=re.M))
            names.update(re.findall(r"^\s+pub static ([A-Z0-9_]+):\s*Icon\b", txt, flags=re.M))
    return names


def extract_string_consts(tsx_text: str) -> dict[str, str]:
    consts: dict[str, str] = {}
    for m in re.finditer(r"\bconst\s+([A-Z][A-Z0-9_]*)\s*=\s*['\"]([^'\"]+)['\"]\s*;", tsx_text):
        consts[m.group(1)] = m.group(2)
    return consts


def parse_fill_id_bindings(tsx_text: str, slug: str) -> dict[str, str]:
    repls: dict[str, str] = {}
    if re.search(r"\buseFillId\s*\(", tsx_text):
        gid = f"brand-{slug}-0"
        repls["id"] = gid
        repls["fill"] = f"url(#{gid})"
    for m in re.finditer(r"const\s*\[([^\]]+)\]\s*=\s*useFillIds\s*\(", tsx_text, flags=re.S):
        vars_list = [v.strip() for v in m.group(1).split(",") if v.strip()]
        for idx, var in enumerate(vars_list):
            gid = f"brand-{slug}-{idx}"
            repls[f"{var}.id"] = gid
            repls[f"{var}.fill"] = f"url(#{gid})"
    return repls


def convert_inline_style(match: re.Match[str]) -> str:
    inner = match.group(1)
    pairs: list[str] = []
    for k, v in re.findall(r"([a-zA-Z]+)\s*:\s*['\"]([^'\"]+)['\"]", inner):
        css_k = re.sub(r"([A-Z])", r"-\1", k).lower()
        pairs.append(f"{css_k}:{v}")
    if not pairs:
        return ""
    return f' style="{";".join(pairs)}"'


def convert_jsx_svg(
    tsx_path: Path,
    slug: str,
    mono_mode: bool,
    extra_consts: dict[str, str] | None = None,
) -> tuple[str | None, bool]:
    """Returns `(svg_or_body, is_full_svg)`. Returns `(None, False)` if file delegates to `<Color />`."""
    text = tsx_path.read_text(encoding="utf-8")
    m = re.search(r"(<svg\b.*</svg>)", text, flags=re.S)
    if not m:
        if re.search(r"<Color\b", text):
            return None, False
        raise ValueError(f"Could not locate <svg> in {tsx_path}")
    svg = m.group(1)

    # Remove <title>...</title>
    svg = re.sub(r"<title>.*?</title>", "", svg, flags=re.S)

    # Strip root JSX-only attributes
    svg = re.sub(r"\s+style=\{\{\s*flex:\s*'none'.*?\}\}", "", svg, flags=re.S)
    svg = re.sub(r"\s+style=\{\{([^}]*)\}\}", convert_inline_style, svg, flags=re.S)
    svg = re.sub(r"\s+\{\.\.\.rest\}", "", svg)
    svg = re.sub(r"\s+(?:width|height)=\{size\}", "", svg)

    # Resolve template literal url(#${x.id}) and `url(#${id})`
    repls = parse_fill_id_bindings(text, slug)
    if extra_consts:
        repls.update(extra_consts)
    repls.update(extract_string_consts(text))

    def replace_tpl(tm: re.Match[str]) -> str:
        expr = tm.group(1).strip()
        # e.g. a.id -> url(#brand-slug-0)
        if expr in repls:
            return f'"url(#{repls[expr]})"'
        raise ValueError(f"Unresolved template url expr {expr!r} in {tsx_path}")

    svg = re.sub(r"\{`url\(#\$\{([^}]+)\}\)`\}", replace_tpl, svg)

    # Substitute `{var}`, `{a.id}`, `{a.fill}`, `{CONST}`
    for k, v in repls.items():
        svg = svg.replace("{" + k + "}", f'"{v}"')

    # Convert numeric JSX attributes: attr={0.5} -> attr="0.5"
    svg = re.sub(r"=\{\s*(-?\d*\.?\d+)\s*\}", r'="\1"', svg)

    # Convert JSX camelCase SVG attributes (keeping viewBox, gradientUnits, etc.)
    for old, new in CAMEL_ATTR_MAP.items():
        svg = svg.replace(old, new)

    # Ensure root xmlns and viewBox
    root_m = re.match(r"<svg([^>]*)>", svg, flags=re.S)
    if not root_m:
        raise ValueError(f"Malformed <svg> start tag in {tsx_path}")
    attrs = root_m.group(1)
    if "xmlns=" not in attrs:
        attrs += ' xmlns="http://www.w3.org/2000/svg"'
    if "viewBox=" not in attrs:
        attrs += ' viewBox="0 0 24 24"'
    svg = f"<svg{attrs}>" + svg[root_m.end():]
    svg = re.sub(r"\s+", " ", svg).replace("> <", "><").strip()

    if "{" in svg or "}" in svg:
        raise ValueError(f"Unresolved JSX expression in {tsx_path}: {svg[:240]}")

    root = ET.fromstring(svg)

    if not mono_mode:
        if "viewBox" not in root.attrib:
            raise ValueError(f"Missing viewBox in {tsx_path}")
        return svg, True

    vb = root.attrib.get("viewBox", "0 0 24 24")
    has_complex = any(
        tag in svg
        for tag in ("<defs", "<mask", "<clipPath", "<filter", "<g ", "<g>", "<linearGradient", "<radialGradient")
    )
    if vb != "0 0 24 24" or has_complex:
        # Preserve root `<svg>` wrapper (ensure `fill="currentColor"` when absent).
        if "fill" not in root.attrib:
            svg = re.sub(r"^<svg\b", '<svg fill="currentColor"', svg, count=1)
        ET.fromstring(svg)
        return svg, True

    inherited_fill_rule = root.attrib.get("fill-rule")
    inherited_clip_rule = root.attrib.get("clip-rule")
    inner_m = re.search(r"<svg[^>]*>(.*)</svg>$", svg, flags=re.S)
    if not inner_m:
        raise ValueError(f"Could not extract inner SVG body from {tsx_path}")
    body = inner_m.group(1).strip()

    def enrich_elem(match: re.Match[str]) -> str:
        tag = match.group(1)
        ea = match.group(2)
        closing = match.group(3)
        if "fill=" not in ea:
            ea += ' fill="currentColor"'
        if inherited_fill_rule and "fill-rule=" not in ea:
            ea += f' fill-rule="{inherited_fill_rule}"'
        if inherited_clip_rule and "clip-rule=" not in ea:
            ea += f' clip-rule="{inherited_clip_rule}"'
        return f"<{tag}{ea}{closing}>"

    body = re.sub(r"<(path|circle|rect|ellipse|polygon)([^>/]*?)(/?)>", enrich_elem, body)
    body = re.sub(r"\s{2,}", " ", body)
    ET.fromstring(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{body}</svg>')
    return body, False


def parse_style_ts(style_path: Path, folder: str) -> tuple[str, str, str | None, float]:
    """Returns `(title, color_primary_u32, avatar_fg_u32, avatar_icon_scale)`."""
    st = style_path.read_text(encoding="utf-8")
    t_m = re.search(r"TITLE\s*=\s*['\"]([^'\"]+)['\"]", st)
    title = t_m.group(1) if t_m else folder

    cp_m = re.search(r"COLOR_PRIMARY\s*=\s*['\"]([^'\"]+)['\"]", st)
    av_bg_m = re.search(r"AVATAR_BACKGROUND\s*=\s*['\"]([^'\"]+)['\"]", st)
    raw_bg = cp_m.group(1) if cp_m else (av_bg_m.group(1) if av_bg_m else "#000000")
    if av_bg_m and "linear-gradient" not in av_bg_m.group(1) and not cp_m:
        raw_bg = av_bg_m.group(1)
    color_primary_u32 = parse_hex_u32(raw_bg)

    av_col_m = re.search(r"AVATAR_COLOR\s*=\s*['\"]([^'\"]+)['\"]", st)
    avatar_fg_u32 = parse_hex_u32(av_col_m.group(1)) if av_col_m else None

    av_mult_m = re.search(r"AVATAR_ICON_MULTIPLE\s*=\s*([0-9.]+)", st)
    avatar_icon_scale = float(av_mult_m.group(1)) if av_mult_m else 0.75
    return title, color_primary_u32, avatar_fg_u32, avatar_icon_scale


def load_brand_from_dir(d: Path, source: str) -> BrandData:
    comps = d / "components"
    style_path = d / "style.ts"
    title, color_primary_u32, style_fg_u32, style_scale = parse_style_ts(style_path, d.name)

    slug = to_kebab(d.name)
    const_name = to_screaming(d.name)
    if d.name in AUTH_BRANDS:
        category = "Auth"
    elif d.name in MESSAGING_BRANDS:
        category = "Messaging"
    else:
        category = "Ai"

    mono_path = comps / "Mono.tsx"
    color_path = comps / "Color.tsx"
    inner_path = comps / "Inner.tsx"

    color_svg: str | None = None
    style_consts = {"COLOR_PRIMARY": f"#{color_primary_u32[2:]}"}
    if color_path.exists():
        color_svg, _ = convert_jsx_svg(
            color_path, f"{slug}-color", mono_mode=False, extra_consts=style_consts
        )

    mono_body: str | None = None
    mono_is_full_svg = False
    if mono_path.exists():
        mono_body, mono_is_full_svg = convert_jsx_svg(
            mono_path, f"{slug}-mono", mono_mode=True, extra_consts=style_consts
        )
    if mono_body is None and color_svg is None:
        raise ValueError(f"Brand {d.name} has neither Mono nor Color SVG")

    inner_body: str | None = None
    inner_is_full_svg = False
    if inner_path.exists():
        inner_body, inner_is_full_svg = convert_jsx_svg(
            inner_path, f"{slug}-inner", mono_mode=True, extra_consts=style_consts
        )

    av_path = comps / "Avatar.tsx"
    av_var = "Mono"
    av_fg_u32 = style_fg_u32
    av_scale = style_scale
    if av_path.exists():
        av_txt = av_path.read_text(encoding="utf-8")
        av_var_m = re.search(r"Icon=\{(Mono|Color|Inner|AvatarGlyph)\}", av_txt)
        if av_var_m:
            raw_v = av_var_m.group(1)
            if raw_v == "AvatarGlyph":
                av_var = "Inner" if inner_body is not None else "Mono"
            else:
                av_var = raw_v
        elif color_svg is not None and mono_body is None:
            av_var = "Color"

        av_fg_m = re.search(r"\bcolor=\{'([^']+)'\}|\bcolor=\"([^\"]+)\"", av_txt)
        if av_fg_m:
            av_fg_u32 = parse_hex_u32(av_fg_m.group(1) or av_fg_m.group(2))
        elif source == "secondary" and av_var == "Color":
            av_fg_u32 = None

        av_mult_m = re.search(r"iconMultiple=\{([0-9.]+)\}", av_txt)
        if av_mult_m:
            av_scale = float(av_mult_m.group(1))

    if av_var == "Color" and color_svg is None:
        av_var = "Mono"
    if av_var == "Inner" and inner_body is None:
        av_var = "Mono"
    if av_var == "Mono" and mono_body is None:
        av_var = "Color"

    notice = (
        None
    )
    return BrandData(
        source=source,
        folder=d.name,
        const_name=const_name,
        slug=slug,
        title=title,
        category=category,
        color_primary_u32=color_primary_u32,
        mono_body=mono_body,
        mono_is_full_svg=mono_is_full_svg,
        color_svg=color_svg,
        inner_body=inner_body,
        inner_is_full_svg=inner_is_full_svg,
        avatar_variant=av_var,
        avatar_fg_u32=av_fg_u32,
        avatar_icon_scale=av_scale,
        notice=notice,
    )


def collect_all_brands() -> list[BrandData]:
    brands_by_key: dict[str, BrandData] = {}
    seen_const: set[str] = set()
    seen_slug: set[str] = set()

    def register(b: BrandData) -> None:
        key = b.folder.lower()
        if key in brands_by_key:
            return
        if b.const_name in seen_const:
            raise ValueError(f"Duplicate brand const name: {b.const_name} ({b.folder})")
        if b.slug in seen_slug:
            raise ValueError(f"Duplicate brand slug: {b.slug} ({b.folder})")
        seen_const.add(b.const_name)
        seen_slug.add(b.slug)
        brands_by_key[key] = b

    # 1. Primary icon directory
    for d in sorted(PRIMARY_ICONS_DIR.iterdir(), key=lambda p: p.name.lower()):
        if not d.is_dir() or d.name in SKIP_PRIMARY_DIRS:
            continue
        if not (d / "components").exists():
            continue
        register(load_brand_from_dir(d, "primary"))

    # 2. Secondary icon directory (Auth & Messaging sets not in primary)
    if SECONDARY_ICONS_DIR.exists():
        for d in sorted(SECONDARY_ICONS_DIR.iterdir(), key=lambda p: p.name.lower()):
            if not d.is_dir() or d.name == "strokeExtra":
                continue
            if not (d / "components").exists():
                continue
            register(load_brand_from_dir(d, "secondary"))

    return sorted(brands_by_key.values(), key=lambda b: b.const_name)


def emit_icon_static(const_name: str, icon_name: str, body: str, is_full_svg: bool) -> str:
    if is_full_svg:
        return f"pub static {const_name}: Icon = Icon::svg({rust_raw_str(icon_name)}, {rust_raw_str(body)});"
    return (
        f"pub static {const_name}: Icon = Icon {{ "
        f"name: {rust_raw_str(icon_name)}, view: 24.0, "
        f"body: {rust_raw_str(body)} }};"
    )


def render_brands_chunk(title: str, brands: list[BrandData]) -> str:
    lines = [
        f"//! {title}",
        "//!",
        "//! Auto-generated via `tools/sync_brand_icons.py`.",
        "//!",
        "//! Extended vector icon statics.",
        "",
        "use rune::Icon;",
        "",
    ]
    for b in brands:
        if b.notice:
            lines.append(f"// {b.notice}")
        if b.mono_body is not None:
            lines.append(
                emit_icon_static(
                    f"{b.const_name}_MONO",
                    f"brand-{b.slug}-mono",
                    b.mono_body,
                    b.mono_is_full_svg,
                )
            )
        if b.color_svg is not None:
            lines.append(
                emit_icon_static(
                    f"{b.const_name}_COLOR",
                    f"brand-{b.slug}-color",
                    b.color_svg,
                    True,
                )
            )
        if b.inner_body is not None:
            lines.append(
                emit_icon_static(
                    f"{b.const_name}_INNER",
                    f"brand-{b.slug}-inner",
                    b.inner_body,
                    b.inner_is_full_svg,
                )
            )
    lines.append("")
    return "\n".join(lines)


def render_catalog_rs(brands: list[BrandData]) -> str:
    mono_cnt = sum(1 for b in brands if b.mono_body is not None)
    color_cnt = sum(1 for b in brands if b.color_svg is not None)
    inner_cnt = sum(1 for b in brands if b.inner_body is not None)
    lines = [
        f"//! Extended brand catalog metadata ({len(brands)} brands: {mono_cnt} mono / {color_cnt} color / {inner_cnt} inner).",
        "//!",
        "//! Auto-generated via `tools/sync_brand_icons.py`.",
        "",
        "use antd_primitives::icons::{BrandIconCategory, BrandIconMeta, BrandIconVariant};",
        "",
        "use super::brands_a_m::*;",
        "use super::brands_n_z::*;",
        "",
        f"/// All {len(brands)} vendored brand / AI / auth / messaging icon sets.",
        "pub const ALL_BRAND_ICONS: &[BrandIconMeta] = &[",
    ]
    for b in brands:
        mono_ref = f"&{b.const_name}_MONO" if b.mono_body is not None else f"&{b.const_name}_COLOR"
        color_opt = f"Some(&{b.const_name}_COLOR)" if b.color_svg is not None else "None"
        inner_opt = f"Some(&{b.const_name}_INNER)" if b.inner_body is not None else "None"
        fg_opt = f"Some({b.avatar_fg_u32})" if b.avatar_fg_u32 is not None else "None"
        lines.extend(
            [
                "    BrandIconMeta {",
                f'        id: "{b.slug}",',
                f'        title: "{escape_rust_str(b.title)}",',
                f"        category: BrandIconCategory::{b.category},",
                f"        color_primary: {b.color_primary_u32},",
                f"        mono: {mono_ref},",
                f"        color: {color_opt},",
                f"        inner: {inner_opt},",
                f"        avatar_variant: BrandIconVariant::{b.avatar_variant},",
                f"        avatar_fg: {fg_opt},",
                f"        avatar_icon_scale: {b.avatar_icon_scale:.2f},",
                "    },",
            ]
        )
    lines.append("];")
    lines.append("")
    return "\n".join(lines)


def collect_stroke_extra() -> list[tuple[str, str, str, str]]:
    le_dir = SECONDARY_ICONS_DIR / "strokeExtra"
    items: list[tuple[str, str, str, str]] = []
    for f in sorted(le_dir.glob("*.tsx"), key=lambda p: p.stem.lower()):
        txt = f.read_text(encoding="utf-8")
        name_m = re.search(r"create\w+Icon\(\s*['\"]([^'\"]+)['\"]", txt)
        if not name_m:
            raise ValueError(f"Missing icon factory call in {f}")
        display_name = name_m.group(1)
        base_stem = f.stem.removesuffix("Icon")
        const_name = to_screaming(base_stem)
        slug = to_kebab(base_stem)

        elems = re.findall(r"\[\s*'(\w+)'\s*,\s*\{([^}]*)\}\s*,?\s*\]", txt, flags=re.S)
        if not elems:
            raise ValueError(f"No SVG elements found in {f}")
        paths: list[str] = []
        for tag, body in elems:
            if tag != "path":
                raise ValueError(f"Unexpected element {tag!r} in {f}")
            dm = re.search(r"d\s*:\s*['\"]([^'\"]+)['\"]", body)
            if not dm:
                raise ValueError(f"Missing path d attribute in {f}")
            paths.append(
                f'<path d="{dm.group(1)}" fill="none" stroke="currentColor" '
                f'stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>'
            )
        svg_body = "".join(paths)
        ET.fromstring(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{svg_body}</svg>')
        items.append((const_name, display_name, slug, svg_body))
    return items


def render_stroke_rs(items: list[tuple[str, str, str, str]]) -> str:
    lines = [
        "//! Extended 24x24 stroke-based SVG icons.",
        "//!",
        "//! Auto-generated via `tools/sync_brand_icons.py`.",
        "//!",
        "//! Top-level re-exports inside `antd_rune::icons` use `STROKE_<NAME>` prefixes so every icon",
        "//! can be passed uniformly as `&icons::STROKE_MCP` with `AntIcon::new(...)`.",
        "",
        "use rune::Icon;",
        "",
    ]
    for const_name, _, slug, body in items:
        lines.append(
            f"pub static {const_name}: Icon = Icon {{ "
            f"name: {rust_raw_str(f'stroke-extra-{slug}')}, view: 24.0, "
            f"body: {rust_raw_str(body)} }};"
        )
    lines.append("")
    lines.append("/// Flat `STROKE_*` aliases for unified `icons::STROKE_XXX` access (zero duplication).")
    lines.append("pub mod aliases {")
    for const_name, _, _, _ in items:
        lines.append(f"    pub use super::{const_name} as STROKE_{const_name};")
    lines.append("}")
    lines.append("")
    lines.append(f"/// All {len(items)} vendored extended stroke icons `(DisplayName, &Icon)`.")
    lines.append("pub const LIST: &[(&str, &Icon)] = &[")
    for const_name, display_name, _, _ in items:
        lines.append(f'    ("{display_name}", &{const_name}),')
    lines.append("];")
    lines.append("")
    return "\n".join(lines)


def parse_provider_enum() -> dict[str, str]:
    enum_path = PRIMARY_ICONS_DIR / "features" / "providerEnum.ts"
    txt = enum_path.read_text(encoding="utf-8")
    out: dict[str, str] = {}
    for m in re.finditer(r"^\s*([A-Za-z0-9_]+)\s*=\s*'([^']+)'", txt, flags=re.M):
        out[f"ModelProvider.{m.group(1)}"] = m.group(2)
    return out


def parse_mappings_ts(ts_path: Path, brand_ids_by_folder: dict[str, str], provider_enum: dict[str, str]) -> list[tuple[str, list[str]]]:
    txt = ts_path.read_text(encoding="utf-8")
    # Slice starting at the actual array initializer so interface definitions are skipped.
    eq_idx = txt.find("= [")
    if eq_idx >= 0:
        txt = txt[eq_idx:]
    entries: list[tuple[str, list[str]]] = []
    # Match `{ ... Icon: Ident ... keywords: [...] }` blocks cleanly.
    for m in re.finditer(r"Icon:\s*([A-Za-z0-9_]+)\b[^}]*?keywords:\s*\[([^\]]*)\]", txt, flags=re.S):
        folder = m.group(1)
        kw_block = m.group(2)
        brand_id = brand_ids_by_folder.get(folder.lower())
        if not brand_id:
            continue
        kws: list[str] = []
        for km in re.finditer(r"(ModelProvider\.[A-Za-z0-9_]+)|'([^']*)'|\"([^\"]*)\"", kw_block):
            if km.group(1):
                val = provider_enum.get(km.group(1))
                if val:
                    kws.append(val.lower())
            else:
                val = (km.group(2) if km.group(2) is not None else km.group(3)).strip()
                # Unescape JS single-quoted string double backslashes (`\\d` -> `\d`).
                val = val.replace("\\\\", "\\")
                if val:
                    kws.append(val.lower())
        if kws:
            entries.append((brand_id, kws))
    return entries


def render_model_map_rs(brands: list[BrandData]) -> str:
    brand_ids_by_folder = {b.folder.lower(): b.slug for b in brands}
    provider_enum = parse_provider_enum()
    model_entries = parse_mappings_ts(PRIMARY_ICONS_DIR / "features" / "modelConfig.ts", brand_ids_by_folder, provider_enum)
    provider_entries = parse_mappings_ts(PRIMARY_ICONS_DIR / "features" / "providerConfig.tsx", brand_ids_by_folder, provider_enum)

    def emit_table(name: str, entries: list[tuple[str, list[str]]]) -> list[str]:
        out = [f"pub const {name}: &[(&str, &[&str])] = &["]
        for brand_id, kws in entries:
            kw_list = ", ".join(f'"{escape_rust_str(k)}"' for k in kws)
            out.append(f'    ("{brand_id}", &[{kw_list}]),')
        out.append("];")
        return out

    lines = [
        "//! Model & provider keyword lookup tables for brand icon resolution.",
        "//!",
        "//! Auto-generated via `tools/sync_brand_icons.py`.",
        "",
    ]
    lines.extend(emit_table("MODEL_MAPPINGS", model_entries))
    lines.append("")
    lines.extend(emit_table("PROVIDER_MAPPINGS", provider_entries))
    lines.append("")
    return "\n".join(lines)


def verify_no_antd_collisions(brands: list[BrandData], stroke_items: list[tuple[str, str, str, str]]) -> None:
    reserved = load_antd_reserved_names()
    collisions: list[str] = []
    for b in brands:
        for suffix in ("_MONO", "_COLOR", "_INNER"):
            if (suffix == "_MONO" and b.mono_body is None) or (suffix == "_COLOR" and b.color_svg is None) or (suffix == "_INNER" and b.inner_body is None):
                continue
            cname = f"{b.const_name}{suffix}"
            if cname in reserved:
                collisions.append(cname)
    for cname, _, _, _ in stroke_items:
        alias = f"STROKE_{cname}"
        if alias in reserved:
            collisions.append(alias)
    if collisions:
        raise ValueError(f"Constant name collisions with antd icons: {collisions}")


def write_or_check(out_path: Path, content: str, check: bool, label: str) -> bool:
    if check:
        if not out_path.exists():
            print(f"OUT OF SYNC (missing): {out_path.relative_to(ROOT)}", file=sys.stderr)
            return False
        existing = out_path.read_text(encoding="utf-8").replace("\r\n", "\n")
        if existing != content:
            print(f"OUT OF SYNC (differs): {out_path.relative_to(ROOT)}", file=sys.stderr)
            return False
        print(f"OK {out_path.relative_to(ROOT)} ({label})")
        return True
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(content, encoding="utf-8", newline="\n")
    print(f"Wrote {out_path.relative_to(ROOT)} ({label})")
    return True


def main() -> int:
    check = "--check" in sys.argv[1:]
    if not PRIMARY_ICONS_DIR.exists():
        print(f"Missing primary icon source directory at {PRIMARY_ICONS_DIR} (set ANTD_PRIMARY_ICONS_DIR)", file=sys.stderr)
        return 1

    brands = collect_all_brands()
    stroke_items = collect_stroke_extra()
    verify_no_antd_collisions(brands, stroke_items)

    brands_a_m = [b for b in brands if b.const_name[0] <= "M"]
    brands_n_z = [b for b in brands if b.const_name[0] > "M"]

    ok = True
    ok &= write_or_check(BRANDS_A_M_RS, render_brands_chunk("Extended brand SVG icons (A..=M).", brands_a_m), check, f"{len(brands_a_m)} brands")
    ok &= write_or_check(BRANDS_N_Z_RS, render_brands_chunk("Extended brand SVG icons (N..=Z).", brands_n_z), check, f"{len(brands_n_z)} brands")
    ok &= write_or_check(CATALOG_RS, render_catalog_rs(brands), check, f"{len(brands)} metadata entries")
    ok &= write_or_check(STROKE_RS, render_stroke_rs(stroke_items), check, f"{len(stroke_items)} stroke icons")
    ok &= write_or_check(MODEL_MAP_RS, render_model_map_rs(brands), check, "model & provider maps")

    total_bytes = sum(
        p.stat().st_size for p in (BRANDS_A_M_RS, BRANDS_N_Z_RS, CATALOG_RS, STROKE_RS, MODEL_MAP_RS) if p.exists()
    )
    print(f"Total generated size: {total_bytes / 1024:.1f} KB (0 collisions with antd icons)")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
