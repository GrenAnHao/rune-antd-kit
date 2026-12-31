#!/usr/bin/env python3
"""Windows-native WASM/WebGPU builder, asset stager, and static server for antd-gallery."""

from __future__ import annotations

import argparse
import functools
import gzip
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tomllib

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
WORKSPACE_LIB_CRATES = (
    "antd-tokens",
    "antd-primitives",
    "antd-widgets",
    "antd-desktop",
    "antd-pro-kit",
    "antd-rune",
)
INTER_FACES = ("Inter-Regular.ttf", "Inter-Medium.ttf", "Inter-SemiBold.ttf")
MATH_ASSETS = ("ratex-math.wasm.deflate", "katex-fonts.pack.deflate")


def run(cmd: list[str], *, env: dict[str, str] | None = None, capture: bool = False) -> subprocess.CompletedProcess[str]:
    print(f"[web] $ {' '.join(cmd)}", flush=True)
    return subprocess.run(
        cmd,
        cwd=REPO_ROOT,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        capture_output=capture,
        check=True,
    )


def find_cargo() -> str:
    found = shutil.which("cargo")
    if not found:
        sys.exit("error: `cargo` not found on PATH")
    return found


def expected_wasm_bindgen_version() -> str:
    lock_path = REPO_ROOT / "Cargo.lock"
    with lock_path.open("rb") as fh:
        lock = tomllib.load(fh)
    for pkg in lock.get("package", []):
        if pkg.get("name") == "wasm-bindgen":
            return str(pkg["version"])
    sys.exit("error: `wasm-bindgen` not found in Cargo.lock")


def verify_wasm_bindgen_cli() -> str:
    expected = expected_wasm_bindgen_version()
    exe = shutil.which("wasm-bindgen")
    if not exe:
        sys.exit(
            f"error: `wasm-bindgen` not found on PATH. Install it with:\n"
            f"  cargo install wasm-bindgen-cli --version {expected} --locked"
        )
    proc = subprocess.run([exe, "--version"], text=True, capture_output=True, check=True)
    actual = proc.stdout.strip()
    if actual != f"wasm-bindgen {expected}":
        sys.exit(
            f"error: wasm-bindgen version mismatch (found {actual!r}, expected 'wasm-bindgen {expected}').\n"
            f"Install matching CLI:\n"
            f"  cargo install wasm-bindgen-cli --version {expected} --locked"
        )
    return exe


def get_target_dir(cargo: str) -> pathlib.Path:
    proc = run([cargo, "metadata", "--no-deps", "--format-version", "1"], capture=True)
    meta = json.loads(proc.stdout)
    return pathlib.Path(meta["target_directory"])


def get_wasm_metadata(cargo: str) -> dict:
    manifest = str(REPO_ROOT / "examples" / "antd-gallery" / "Cargo.toml")
    base = [
        cargo,
        "metadata",
        "--format-version",
        "1",
        "--filter-platform",
        "wasm32-unknown-unknown",
        "--manifest-path",
        manifest,
    ]
    try:
        proc = run([*base, "--offline"], capture=True)
    except subprocess.CalledProcessError:
        proc = run(base, capture=True)
    return json.loads(proc.stdout)


def resolved_dependency_packages(meta: dict, root_name: str = "antd-gallery") -> list[tuple[dict, dict]]:
    pkgs = {p["id"]: p for p in meta["packages"]}
    members = set(meta.get("workspace_members", []))
    root_id = next(
        (p["id"] for p in meta["packages"] if p["id"] in members and p["name"] == root_name),
        None,
    )
    if root_id is None:
        root_id = next((p["id"] for p in meta["packages"] if p["name"] == root_name), None)
    if root_id is None:
        sys.exit(f"error: package {root_name!r} missing from cargo metadata")

    nodes = {n["id"]: n for n in (meta.get("resolve") or {}).get("nodes", [])}
    if root_id not in nodes:
        sys.exit(f"error: package {root_name!r} missing from resolve graph")

    seen = {root_id}
    todo = [root_id]
    out: list[tuple[dict, dict]] = []
    while todo:
        cur = todo.pop()
        node = nodes.get(cur)
        if node is None:
            continue
        out.append((pkgs[cur], node))
        for dep in node.get("deps", []):
            kinds = dep.get("dep_kinds") or [{"kind": None}]
            if not any(dk.get("kind") is None for dk in kinds):
                continue
            pid = dep["pkg"]
            if pid not in seen and pid in pkgs:
                seen.add(pid)
                todo.append(pid)
    return out


def pkg_dir(pkg: dict) -> pathlib.Path:
    return pathlib.Path(pkg["manifest_path"]).resolve().parent


def copy_inter_faces(deps: list[tuple[dict, dict]], out_dir: pathlib.Path) -> None:
    candidates: list[pathlib.Path] = []
    fallback: list[pathlib.Path] = []
    for pkg, node in deps:
        name = pkg["name"]
        feats = set(node.get("features", []))
        if not ({"embedded-fonts", "embedded-sans"} & feats):
            continue
        web_dir = pkg_dir(pkg) / "assets" / "web"
        if web_dir.is_dir():
            if name in ("rune-text-fonts", "rune-ui-text-fonts"):
                candidates.append(web_dir)
            elif name in ("rune", "rune-ui"):
                fallback.append(web_dir)
    chosen = candidates[0] if candidates else (fallback[0] if fallback else None)
    if chosen is None:
        print("[web] note: no embedded Inter font directory found; skipping font copy", flush=True)
        return
    for face in INTER_FACES:
        src = chosen / face
        if not src.is_file():
            sys.exit(f"error: missing Rune Inter face: {src}")
        shutil.copy2(src, out_dir / face)
    print(f"[web] copied Inter fonts from {chosen}", flush=True)


def copy_math_assets(deps: list[tuple[dict, dict]], out_dir: pathlib.Path) -> None:
    for pkg, node in deps:
        if pkg["name"] != "rune-kit-core":
            continue
        feats = set(node.get("features", []))
        if "math" not in feats:
            continue
        math_dir = pkg_dir(pkg) / "assets" / "math"
        if not math_dir.is_dir():
            sys.exit(f"error: missing Rune math assets dir: {math_dir}")
        dst_dir = out_dir / "math"
        dst_dir.mkdir(parents=True, exist_ok=True)
        for asset in MATH_ASSETS:
            src = math_dir / asset
            if not src.is_file():
                sys.exit(f"error: missing Rune math asset: {src}")
            shutil.copy2(src, dst_dir / asset)
        print(f"[web] copied math assets from {math_dir}", flush=True)
        return
    print("[web] note: rune-kit-core/math not enabled; skipping math assets", flush=True)


def copy_highlights_wasm(deps: list[tuple[dict, dict]], out_dir: pathlib.Path) -> None:
    for pkg, _node in deps:
        if pkg["name"] != "rune-highlights":
            continue
        src = pkg_dir(pkg) / "vendor" / "highlights.wasm"
        if not src.is_file():
            sys.exit(f"error: missing Rune highlights module: {src}")
        shutil.copy2(src, out_dir / "highlights.wasm")
        print(f"[web] copied highlights.wasm from {src}", flush=True)
        return
    print("[web] note: rune-highlights not in dependency graph; skipping highlights.wasm", flush=True)


def stage_mermaid_wasm(
    cargo: str,
    deps: list[tuple[dict, dict]],
    target_dir: pathlib.Path,
    out_dir: pathlib.Path,
) -> None:
    mm_pkg = next((pkg for pkg, _ in deps if pkg["name"] == "rune-mermaid"), None)
    if mm_pkg is None:
        print("[web] note: rune-mermaid not in dependency graph; skipping mermaid.wasm", flush=True)
        return
    mm_dir = pkg_dir(mm_pkg)
    prebuilt = mm_dir / "assets" / "mermaid.wasm"
    if prebuilt.is_file():
        shutil.copy2(prebuilt, out_dir / "mermaid.wasm")
        print(f"[web] copied prebuilt mermaid.wasm from {prebuilt}", flush=True)
        return

    guest_target = target_dir / "mermaid-wasm"
    cached = guest_target / "wasm32-unknown-unknown" / "release" / "mermaid_wasm.wasm"
    if cached.is_file():
        shutil.copy2(cached, out_dir / "mermaid.wasm")
        print(f"[web] copied cached mermaid.wasm from {cached}", flush=True)
        return

    guest_manifest = mm_dir.parent.parent / "tools" / "mermaid-wasm" / "Cargo.toml"
    if not guest_manifest.is_file():
        print(
            f"[web] warning: mermaid guest crate not found at {guest_manifest}; skipping mermaid.wasm",
            flush=True,
        )
        return

    env = os.environ.copy()
    env.update(
        {
            "CARGO_PROFILE_RELEASE_OPT_LEVEL": "z",
            "CARGO_PROFILE_RELEASE_LTO": "true",
            "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1",
            "CARGO_PROFILE_RELEASE_DEBUG": "0",
            "CARGO_PROFILE_RELEASE_STRIP": "true",
        }
    )
    existing_flags = env.get("RUSTFLAGS", "").strip()
    link_flag = "-C link-arg=--max-memory=67108864"
    env["RUSTFLAGS"] = f"{existing_flags} {link_flag}".strip()
    run(
        [
            cargo,
            "build",
            "--locked",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
            str(guest_manifest),
            "--target-dir",
            str(guest_target),
        ],
        env=env,
    )
    if not cached.is_file():
        sys.exit(f"error: expected compiled mermaid module at {cached}")
    shutil.copy2(cached, out_dir / "mermaid.wasm")
    print(f"[web] built and copied mermaid.wasm -> {out_dir / 'mermaid.wasm'}", flush=True)


def optimize_wasm_file(path: pathlib.Path) -> None:
    wasm_opt = shutil.which("wasm-opt")
    if not wasm_opt:
        print(f"[web] note: `wasm-opt` not found on PATH; skipping optimization for {path.name}", flush=True)
        return
    tmp = path.with_suffix(".opt.wasm")
    orig_size = path.stat().st_size
    cmd = [
        wasm_opt,
        "-Oz",
        "--enable-bulk-memory",
        "--enable-nontrapping-float-to-int",
        "--enable-sign-ext",
        "--enable-reference-types",
        str(path),
        "-o",
        str(tmp),
    ]
    try:
        run(cmd)
    except subprocess.CalledProcessError as exc:
        print(f"[web] warning: wasm-opt failed on {path.name} ({exc}); keeping original", flush=True)
        tmp.unlink(missing_ok=True)
        return
    if tmp.is_file():
        opt_size = tmp.stat().st_size
        if opt_size < orig_size:
            tmp.replace(path)
            saved = orig_size - opt_size
            print(
                f"[web] wasm-opt -Oz {path.name}: {orig_size:,} -> {opt_size:,} bytes (saved {saved:,} bytes)",
                flush=True,
            )
        else:
            tmp.unlink(missing_ok=True)
            print(f"[web] wasm-opt -Oz {path.name}: kept original ({orig_size:,} bytes <= {opt_size:,})", flush=True)


def sha256_16(path: pathlib.Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()[:16]


def write_index_html(out_dir: pathlib.Path) -> None:
    js_hash = sha256_16(out_dir / "app.js")
    wasm_path = out_dir / "app_bg.wasm"
    wasm_hash = sha256_16(wasm_path)
    wasm_size = wasm_path.stat().st_size
    favicon = (
        "data:image/svg+xml,"
        "%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E"
        "%3Cpath fill='%231677FF' d='M16 2 30 16 16 30 2 16z'/%3E"
        "%3Ccircle cx='16' cy='16' r='5' fill='%23fff'/%3E"
        "%3C/svg%3E"
    )
    html = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<meta name="color-scheme" content="light dark">
<meta name="description" content="142 native GPU-rendered Ant Design v6, DSP/Oscilloscope, SCADA, FlowCanvas, Blockly, IDE &amp; Charts components in 100% Safe Rust — live in your browser via WebGPU / WASM.">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Ant Design Rune">
<meta property="og:title" content="Ant Design Rune — 142 GPU-Rendered UI Components in 100% Safe Rust">
<meta property="og:description" content="Zero Electron, zero DOM, zero WebView, strict 0-FPS idle. Try all 145 routes live in your browser via WebGPU / WASM.">
<meta property="og:url" content="https://grenanhao.github.io/rune-antd-kit/">
<meta property="og:image" content="https://grenanhao.github.io/rune-antd-kit/social-preview.png">
<meta property="og:image:width" content="1280">
<meta property="og:image:height" content="640">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="Ant Design Rune — Native GPU UI Suite in 100% Safe Rust">
<meta name="twitter:description" content="142 GPU-rendered components (AntD v6, DSP/FFT, SCADA, FlowCanvas, Blockly, IDE, Charts) running live in WebGPU / WASM.">
<meta name="twitter:image" content="https://grenanhao.github.io/rune-antd-kit/social-preview.png">
<link rel="icon" type="image/svg+xml" href="{favicon}">
<title>Ant Design Rune — Live WebGPU / WASM Demo</title>
<style>
html,body{{margin:0;width:100%;height:100%;overflow:hidden;overscroll-behavior:none;touch-action:pinch-zoom;background:#ffffff;color:#141414}}
#status{{position:fixed;inset:0;display:flex;align-items:center;justify-content:center;padding:24px;font:14px/1.5 system-ui,-apple-system,"Segoe UI","Microsoft YaHei",sans-serif;background:#f5f5f5;color:#1f1f1f;z-index:10}}
.card{{width:min(400px,100%);padding:24px 28px;border-radius:12px;background:#ffffff;box-shadow:0 6px 24px rgba(0,0,0,0.08);border:1px solid #f0f0f0}}
.title{{font-size:17px;font-weight:600;margin-bottom:4px}}
.sub{{font-size:12px;color:#8c8c8c;margin-bottom:16px}}
.track{{width:100%;height:6px;border-radius:999px;background:#f0f0f0;overflow:hidden}}
#bar{{height:100%;width:0%;border-radius:999px;background:#1677FF;transition:width .12s ease-out}}
#label{{margin-top:10px;font-size:12px;color:#595959;font-variant-numeric:tabular-nums;word-break:break-word}}
.meta{{margin-top:14px;display:flex;justify-content:space-between;align-items:center;font-size:11px;color:#8c8c8c}}
.meta a{{color:#1677FF;text-decoration:none}}
.meta a:hover{{text-decoration:underline}}
.err #bar{{background:#ff4d4f;width:100%}}
.err #label{{color:#cf1322}}
@media (prefers-color-scheme: dark){{
  html,body{{background:#141414;color:#f5f5f5}}
  #status{{background:#0a0a0a;color:#f5f5f5}}
  .card{{background:#1f1f1f;border-color:#303030;box-shadow:0 6px 24px rgba(0,0,0,0.45)}}
  .sub,.meta{{color:#8c8c8c}}
  .track{{background:#303030}}
  #label{{color:#bfbfbf}}
  .err #label{{color:#ff7875}}
}}
:focus-visible{{outline:2px solid var(--rune-focus,Highlight);outline-offset:2px}}
</style>
</head>
<body>
<main id="status" aria-live="polite">
  <div class="card">
    <div class="title">Ant Design Rune</div>
    <div class="sub" id="sub">145-route Safe Rust GPU UI Suite · WebGPU / WASM</div>
    <div class="track"><div id="bar"></div></div>
    <div id="label">Loading WASM module…</div>
    <div class="meta">
      <span id="hint">Zero DOM · WebGPU + auto CPU fallback</span>
      <a href="https://github.com/GrenAnHao/rune-antd-kit" target="_blank" rel="noopener">GitHub ↗</a>
    </div>
  </div>
</main>
<script type="module">
import init from './app.js?v={js_hash}';
const WASM_BYTES = {wasm_size};
const statusEl = document.querySelector('#status');
const subEl = document.querySelector('#sub');
const hintEl = document.querySelector('#hint');
const barEl = document.querySelector('#bar');
const labelEl = document.querySelector('#label');
const qLocale = new URLSearchParams(window.location.search).get('locale') || '';
const navLang = (qLocale || navigator.language || '').toLowerCase();
const isZh = navLang.startsWith('zh');
document.documentElement.lang = isZh ? 'zh-CN' : 'en';
if (isZh) {{
    if (subEl) subEl.textContent = '145 路由纯 Safe Rust 原生 GPU 组件库 · WebGPU / WASM';
    if (hintEl) hintEl.textContent = '零 DOM · WebGPU 渲染 + 自动 CPU 回退';
    if (labelEl) labelEl.textContent = '正在加载 WASM 模块…';
}}
const fmtMb = (n) => (n / (1024 * 1024)).toFixed(1);
try {{
    const resp = await fetch('./app_bg.wasm?v={wasm_hash}');
    if (!resp.ok) {{
        throw new Error(`HTTP ${{resp.status}} ${{resp.statusText}} while fetching app_bg.wasm`);
    }}
    let moduleSource = resp;
    if (resp.body) {{
        const reader = resp.body.getReader();
        let loaded = 0;
        const stream = new ReadableStream({{
            async pull(controller) {{
                const {{ done, value }} = await reader.read();
                if (done) {{
                    if (barEl) barEl.style.width = '100%';
                    if (labelEl) labelEl.textContent = isZh ? '正在初始化 WebGPU 运行时…' : 'Initializing WebGPU runtime…';
                    controller.close();
                    return;
                }}
                loaded += value.byteLength;
                const pct = WASM_BYTES > 0 ? Math.min(100, (loaded / WASM_BYTES) * 100) : 0;
                if (barEl) barEl.style.width = `${{pct.toFixed(1)}}%`;
                if (labelEl) {{
                    labelEl.textContent = isZh
                        ? `正在下载 WASM: ${{fmtMb(loaded)}} / ${{fmtMb(WASM_BYTES)}} MB (${{Math.round(pct)}}%)`
                        : `Loading WASM: ${{fmtMb(loaded)}} / ${{fmtMb(WASM_BYTES)}} MB (${{Math.round(pct)}}%)`;
                }}
                controller.enqueue(value);
            }},
            cancel(reason) {{
                return reader.cancel(reason);
            }},
        }});
        moduleSource = new Response(stream, {{
            status: 200,
            headers: {{ 'Content-Type': 'application/wasm' }},
        }});
    }}
    await init({{ module_or_path: moduleSource }});
    statusEl?.remove();
}} catch (error) {{
    statusEl?.classList.add('err');
    if (labelEl) labelEl.textContent = String(error);
    console.error(error);
}}
</script>
</body>
</html>
"""
    (out_dir / "index.html").write_text(html, encoding="utf-8", newline="\n")
    print(f"[web] wrote {out_dir / 'index.html'} (js={js_hash}, wasm={wasm_hash}, raw={wasm_size:,} B)", flush=True)


def build_web(out_dir: pathlib.Path, *, release: bool, skip_mermaid: bool, opt: bool, locked: bool = False) -> None:
    cargo = find_cargo()
    wasm_bindgen = verify_wasm_bindgen_cli()
    target_dir = get_target_dir(cargo)
    out_dir.mkdir(parents=True, exist_ok=True)

    env = os.environ.copy()
    if release:
        profile = "release"
        env.update(
            {
                "CARGO_PROFILE_RELEASE_OPT_LEVEL": env.get("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s"),
                "CARGO_PROFILE_RELEASE_LTO": env.get("CARGO_PROFILE_RELEASE_LTO", "thin"),
                "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": env.get("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "16"),
                "CARGO_PROFILE_RELEASE_DEBUG": env.get("CARGO_PROFILE_RELEASE_DEBUG", "0"),
                "CARGO_PROFILE_RELEASE_STRIP": env.get("CARGO_PROFILE_RELEASE_STRIP", "debuginfo"),
            }
        )
        cargo_cmd = [
            cargo,
            "build",
            "-p",
            "antd-gallery",
            "--lib",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
        ]
    else:
        profile = "web-dev"
        cargo_cmd = [
            cargo,
            "build",
            "-p",
            "antd-gallery",
            "--lib",
            "--target",
            "wasm32-unknown-unknown",
            "--profile",
            "web-dev",
            "--config",
            'profile.web-dev.inherits="dev"',
            "--config",
            "profile.web-dev.debug=0",
            "--config",
            'profile.web-dev.package."*".opt-level=1',
        ]
        for crate in WORKSPACE_LIB_CRATES:
            cargo_cmd.extend(["--config", f'profile.web-dev.package."{crate}".opt-level=1'])

    if locked:
        cargo_cmd.append("--locked")

    run(cargo_cmd, env=env)

    artifact = target_dir / "wasm32-unknown-unknown" / profile / "antd_gallery.wasm"
    if not artifact.is_file():
        sys.exit(f"error: expected WASM artifact at {artifact}")

    snippets_dir = out_dir / "snippets"
    if snippets_dir.is_dir():
        shutil.rmtree(snippets_dir)

    wb_cmd = [
        wasm_bindgen,
        "--target",
        "web",
        "--out-dir",
        str(out_dir),
        "--out-name",
        "app",
    ]
    if release:
        wb_cmd.append("--remove-name-section")
    wb_cmd.append(str(artifact))
    run(wb_cmd)

    meta = get_wasm_metadata(cargo)
    deps = resolved_dependency_packages(meta, "antd-gallery")
    copy_inter_faces(deps, out_dir)
    copy_math_assets(deps, out_dir)
    copy_highlights_wasm(deps, out_dir)
    if not skip_mermaid:
        stage_mermaid_wasm(cargo, deps, target_dir, out_dir)
    else:
        print("[web] skipping mermaid.wasm (--skip-mermaid)", flush=True)

    if opt:
        optimize_wasm_file(out_dir / "app_bg.wasm")
        mermaid_wasm = out_dir / "mermaid.wasm"
        if mermaid_wasm.is_file():
            optimize_wasm_file(mermaid_wasm)

    social_preview = REPO_ROOT / "docs" / "assets" / "social-preview.png"
    if social_preview.is_file():
        shutil.copy2(social_preview, out_dir / "social-preview.png")
        print(f"[web] copied social-preview.png -> {out_dir / 'social-preview.png'}", flush=True)

    demo_video = REPO_ROOT / "examples" / "antd-gallery" / "assets" / "demo_video.mp4"
    if not demo_video.is_file():
        sys.exit(f"error: missing gallery demo video asset: {demo_video}")
    shutil.copy2(demo_video, out_dir / "demo_video.mp4")
    print(f"[web] copied demo_video.mp4 -> {out_dir / 'demo_video.mp4'}", flush=True)

    (out_dir / ".nojekyll").write_text("", encoding="utf-8")
    write_index_html(out_dir)

    wasm_bytes = (out_dir / "app_bg.wasm").read_bytes()
    gz_size = len(gzip.compress(wasm_bytes, mtime=0))
    print(
        f"[web] build complete ({profile}): {out_dir} "
        f"(app_bg.wasm = {len(wasm_bytes):,} bytes raw, {gz_size:,} bytes gzip)",
        flush=True,
    )


class WebHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript; charset=utf-8",
        ".mjs": "text/javascript; charset=utf-8",
        ".ttf": "font/ttf",
        ".json": "application/json; charset=utf-8",
        ".html": "text/html; charset=utf-8",
        ".svg": "image/svg+xml",
        ".mp4": "video/mp4",
        ".m4v": "video/mp4",
        ".mov": "video/quicktime",
        ".webm": "video/webm",
    }

    _range_slice: tuple[int, int] | None = None

    def send_head(self):
        self._range_slice = None
        range_header = self.headers.get("Range")
        if not range_header or not range_header.startswith("bytes="):
            return super().send_head()
        path = self.translate_path(self.path)
        if os.path.isdir(path) or not os.path.isfile(path):
            return super().send_head()
        spec = range_header[6:].split(",", 1)[0].strip()
        if "-" not in spec:
            return super().send_head()
        start_s, end_s = spec.split("-", 1)
        size = os.path.getsize(path)
        try:
            if start_s == "":
                suffix = int(end_s)
                if suffix <= 0:
                    raise ValueError
                start = max(0, size - suffix)
                end = size - 1
            else:
                start = int(start_s)
                end = int(end_s) if end_s else size - 1
        except ValueError:
            self.send_response(416)
            self.send_header("Content-Range", f"bytes */{size}")
            self.end_headers()
            return None
        if start < 0 or start >= size or end < start:
            self.send_response(416)
            self.send_header("Content-Range", f"bytes */{size}")
            self.end_headers()
            return None
        end = min(end, size - 1)
        length = end - start + 1
        fh = open(path, "rb")
        fh.seek(start)
        self._range_slice = (start, length)
        self.send_response(206)
        self.send_header("Content-type", self.guess_type(path))
        self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.send_header("Content-Length", str(length))
        self.end_headers()
        return fh

    def copyfile(self, source, outputfile) -> None:
        if self._range_slice is None:
            super().copyfile(source, outputfile)
            return
        _, remaining = self._range_slice
        while remaining > 0:
            chunk = source.read(min(65536, remaining))
            if not chunk:
                break
            outputfile.write(chunk)
            remaining -= len(chunk)

    def end_headers(self) -> None:
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()


def serve_web(out_dir: pathlib.Path, *, bind: str, port: int) -> None:
    if not out_dir.is_dir():
        sys.exit(f"error: output directory does not exist: {out_dir}")
    handler = functools.partial(WebHandler, directory=str(out_dir))
    server = http.server.ThreadingHTTPServer((bind, port), handler)
    url = f"http://{bind}:{port}/"
    print(f"[web] serving {out_dir} at {url}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\n[web] server stopped", flush=True)
    finally:
        server.server_close()


def main() -> None:
    parser = argparse.ArgumentParser(description="Build and serve antd-gallery for Web (WASM/WebGPU)")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dev", action="store_true", help="Fast web-dev build (default)")
    mode.add_argument("--release", action="store_true", help="Optimized release build")
    parser.add_argument("--out", default="target/web", help="Output directory (default: target/web)")
    parser.add_argument("--skip-mermaid", action="store_true", help="Skip building mermaid.wasm")
    parser.add_argument("--opt", action="store_true", help="Run wasm-opt -Oz when available on PATH")
    parser.add_argument("--locked", action="store_true", help="Pass --locked to cargo build")
    parser.add_argument("--serve", action="store_true", help="Start HTTP server after building")
    parser.add_argument("--serve-only", action="store_true", help="Skip building and serve existing output")
    parser.add_argument("--port", type=int, default=8080, help="HTTP server port (default: 8080)")
    parser.add_argument("--bind", default="127.0.0.1", help="HTTP bind address (default: 127.0.0.1)")
    args = parser.parse_args()

    out_dir = pathlib.Path(args.out)
    if not out_dir.is_absolute():
        out_dir = REPO_ROOT / out_dir

    if not args.serve_only:
        build_web(
            out_dir,
            release=args.release,
            skip_mermaid=args.skip_mermaid,
            opt=args.opt,
            locked=args.locked,
        )

    if args.serve or args.serve_only:
        serve_web(out_dir, bind=args.bind, port=args.port)


if __name__ == "__main__":
    main()
