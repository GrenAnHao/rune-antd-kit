#!/usr/bin/env python3
"""Capture showcase PNGs, 56 flagship pillar PNGs, all 71 Tier-1 component PNGs, and all 16 Tier-2 desktop suite PNGs for README."""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG = ROOT / "examples/antd-gallery/src/catalog.rs"
DESKTOP_MOD = ROOT / "examples/antd-gallery/src/desktop_docs/mod.rs"
SHOWCASE_DIR = ROOT / "docs/assets/showcase"
PILLARS_DIR = ROOT / "docs/assets/pillars"
COMPONENT_DIR = ROOT / "docs/assets/components"
DESKTOP_DIR = ROOT / "docs/assets/desktop"

EXPECTED_COUNTS = {
    "general": 4,
    "layout": 7,
    "navigation": 7,
    "data-entry": 18,
    "data-display": 20,
    "feedback": 11,
    "other": 4,
}
EXPECTED_DESKTOP_COUNT = 16


def default_exe_dir() -> str:
    env_dir = os.environ.get("CARGO_TARGET_DIR")
    if env_dir:
        return str(Path(env_dir) / "test-quick")
    ext_dir = Path(r"E:\cargo-target\test-quick")
    if ext_dir.exists():
        return str(ext_dir)
    return str(ROOT / "target/test-quick")

ENTRY_RE = re.compile(
    r'ComponentMeta\s*\{\s*'
    r'slug:\s*"(?P<slug>[^"]+)",\s*'
    r'en:\s*"(?P<en>[^"]+)",\s*'
    r'zh:\s*"(?P<zh>[^"]+)",\s*'
    r'category:\s*"(?P<category>[^"]+)",\s*'
    r'version_tag:\s*(?:Some\("(?P<version>[^"]+)"\)|None),\s*'
    r'summary:\s*"(?P<summary>(?:[^"\\]|\\.)*)",',
    re.S,
)


def parse_catalog() -> list[dict[str, str]]:
    items: list[dict[str, str]] = []
    for path in (CATALOG,):
        text = path.read_text(encoding="utf-8")
        for m in ENTRY_RE.finditer(text):
            items.append(
                {
                    "slug": m.group("slug"),
                    "en": m.group("en"),
                    "zh": m.group("zh"),
                    "category": m.group("category"),
                    "version": m.group("version") or "",
                    "summary": m.group("summary").replace('\\"', '"'),
                }
            )
    counts: dict[str, int] = {}
    for item in items:
        counts[item["category"]] = counts.get(item["category"], 0) + 1
    if len(items) != 71 or counts != EXPECTED_COUNTS:
        raise RuntimeError(f"Unexpected catalog counts: total={len(items)}, counts={counts}")
    return items


def parse_desktop_suites() -> list[dict[str, str]]:
    text = DESKTOP_MOD.read_text(encoding="utf-8")
    items: list[dict[str, str]] = []
    for m in ENTRY_RE.finditer(text):
        if m.group("category") != "desktop":
            continue
        slug = m.group("slug")
        items.append(
            {
                "slug": slug,
                "out_name": slug.removeprefix("desktop-"),
                "en": m.group("en"),
                "zh": m.group("zh"),
                "category": "desktop",
                "summary": m.group("summary").replace('\\"', '"'),
            }
        )
    if len(items) != EXPECTED_DESKTOP_COUNT:
        raise RuntimeError(f"Unexpected desktop suite count: total={len(items)}, expected={EXPECTED_DESKTOP_COUNT}")
    return items


def optimize_and_verify(path: Path) -> tuple[int, int, int]:
    if not path.exists() or path.stat().st_size < 4096:
        raise RuntimeError(f"Snapshot missing or too small: {path}")
    try:
        from PIL import Image, ImageStat

        with Image.open(path) as img:
            rgb = img.convert("RGB")
            w, h = rgb.size
            stat = ImageStat.Stat(rgb)
            if sum(stat.stddev) < 1.0:
                raise RuntimeError(f"Blank image detected (stddev ~ 0): {path}")
            img.save(path, format="PNG", optimize=True)
        return path.stat().st_size, w, h
    except ImportError:
        return path.stat().st_size, 0, 0


def run_snap(exe: Path, args: list[str], out_path: Path) -> tuple[int, int, int]:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [str(exe), *args, "--snap", str(out_path)]
    proc = subprocess.run(
        cmd,
        cwd=str(ROOT),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=90,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"Command failed ({proc.returncode}): {' '.join(cmd)}\n{proc.stderr[-800:]}")
    return optimize_and_verify(out_path)


def main() -> int:
    parser = argparse.ArgumentParser(description="Capture DX12 showcase and component snapshots.")
    parser.add_argument("--exe-dir", default=default_exe_dir(), help="Directory with test-quick binaries")
    parser.add_argument("--only-showcase", action="store_true")
    parser.add_argument("--only-pillars", action="store_true")
    parser.add_argument("--only-components", action="store_true")
    parser.add_argument("--only-desktop", action="store_true")
    parser.add_argument("--slug", help="Capture only one component or desktop suite slug")
    parser.add_argument("--slugs", help="Comma-separated list of component or desktop suite slugs")
    parser.add_argument("--match", help="Comma-separated filename substrings to filter showcase/pillar jobs")
    parser.add_argument("--skip-existing", action="store_true")
    args = parser.parse_args()

    exe_dir = Path(args.exe_dir)
    gallery_exe = exe_dir / "antd-gallery.exe"
    pro_exe = exe_dir / "antd-pro.exe"
    if not gallery_exe.exists():
        print(f"Missing {gallery_exe}", file=sys.stderr)
        return 2
    slug_filter: set[str] | None = None
    if args.slug or args.slugs:
        slug_filter = set()
        if args.slug:
            slug_filter.add(args.slug)
        if args.slugs:
            slug_filter.update(s.strip() for s in args.slugs.split(",") if s.strip())
    match_filter: tuple[str, ...] | None = None
    if args.match:
        tokens = tuple(s.strip() for s in args.match.split(",") if s.strip())
        if tokens:
            match_filter = tokens

    def matches_name(filename: str) -> bool:
        return not match_filter or any(tok in filename for tok in match_filter)

    want_all = not (
        args.only_showcase
        or args.only_pillars
        or args.only_components
        or args.only_desktop
        or slug_filter
    )
    showcase_jobs = [
        ("overview-light.png", gallery_exe, ["--scene", "overview", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("overview-dark.png", gallery_exe, ["--scene", "dark", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("overview-mobile.png", gallery_exe, ["--scene", "overview", "--size", "480x820", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("spec-introduce.png", gallery_exe, ["--scene", "spec", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("desktop-workbench.png", gallery_exe, ["--scene", "desktop", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("data-grid-finance.png", gallery_exe, ["--scene", "desktop-data-grid-finance", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("pro-dashboard.png", pro_exe, ["--scene", "dashboard", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
        ("pro-table.png", pro_exe, ["--scene", "table", "--size", "1440x900", "--scale", "1.5", "--settle", "--at", "0.25"]),
    ]
    need_pro = (want_all or args.only_showcase) and any(
        exe == pro_exe and matches_name(name) for name, exe, _ in showcase_jobs
    )
    if need_pro and not pro_exe.exists():
        print(f"Missing {pro_exe}", file=sys.stderr)
        return 2

    items = parse_catalog()
    desktop_items = parse_desktop_suites()
    if slug_filter:
        known = {c["slug"] for c in items} | {d["slug"] for d in desktop_items}
        unknown = sorted(slug_filter - known)
        if unknown:
            print(f"Unknown slug(s): {', '.join(unknown)}", file=sys.stderr)
            return 2

    t0 = time.time()
    captured = 0
    total_bytes = 0
    failures: list[tuple[str, str]] = []

    if want_all or args.only_showcase:
        for filename, exe, cli_args in showcase_jobs:
            if not matches_name(filename):
                continue
            out_path = SHOWCASE_DIR / filename
            if args.skip_existing and out_path.exists():
                continue
            try:
                sz, w, h = run_snap(exe, cli_args, out_path)
                captured += 1
                total_bytes += sz
                print(f"[showcase] {filename} -> {sz / 1024:.1f} KB ({w}x{h})", flush=True)
            except Exception as exc:
                failures.append((filename, str(exc)))
                print(f"[ERROR showcase] {filename}: {exc}", file=sys.stderr, flush=True)

    if want_all or args.only_pillars:
        pillar_jobs = [
            # BlocklyWorkspace (2)
            ("blockly-ide.png", gallery_exe, ["--scene", "blockly-workspace-dark", "--demo", "blockly-workspace/blk-ide-workbench", "--size", "1440x760", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("blockly-renderer-styles.png", gallery_exe, ["--scene", "blockly-workspace", "--demo", "blockly-workspace/blk-renderer-styles", "--size", "1440x560", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # NodeGraph / FlowCanvas (6)
            ("node-graph-video.png", gallery_exe, ["--scene", "node-graph-video-dark", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("node-graph-3d.png", gallery_exe, ["--scene", "node-graph-3d-dark", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("node-graph-whiteboard.png", gallery_exe, ["--scene", "node-graph-whiteboard", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("node-graph-subflow.png", gallery_exe, ["--scene", "node-graph-subflow-dark", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("node-graph-blueprint.png", gallery_exe, ["--scene", "node-graph-blueprint-dark", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("node-graph-120.png", gallery_exe, ["--scene", "node-graph-120-dark", "--demo", "node-graph-canvas/ng-flagship-canvas", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # Ant Design Charts (GPU, 24)
            ("charts-dashboard.png", gallery_exe, ["--scene", "chart-dashboard-dark", "--demo", "chart-dashboard/chart-dash-flagship", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-stock.png", gallery_exe, ["--scene", "chart-stock-dark", "--demo", "chart-stock/chart-stock-demo", "--size", "1280x450", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-relation.png", gallery_exe, ["--scene", "chart-relation-graph-dark", "--demo", "chart-relation-graph/chart-relation-demo", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-geo-map.png", gallery_exe, ["--scene", "chart-geo-map-dark", "--demo", "chart-geo-map/chart-geo-choro-demo", "--size", "1280x580", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-treemap.png", gallery_exe, ["--scene", "chart-treemap-sankey-dark", "--demo", "chart-treemap-sankey/chart-treemap-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-sankey.png", gallery_exe, ["--scene", "chart-treemap-sankey-dark", "--demo", "chart-treemap-sankey/chart-sankey-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-liquid.png", gallery_exe, ["--scene", "chart-rose-funnel-liquid-dark", "--demo", "chart-rose-funnel-liquid/chart-liquid-demo", "--size", "1280x295", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-radar.png", gallery_exe, ["--scene", "chart-radar-scatter-box-dark", "--demo", "chart-radar-scatter-box/chart-radar-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-geo-scatter.png", gallery_exe, ["--scene", "chart-geo-map-dark", "--demo", "chart-geo-map/chart-geo-scatter-demo", "--size", "1280x550", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-flow-dir.png", gallery_exe, ["--scene", "chart-relation-graph-dark", "--demo", "chart-relation-graph/chart-flow-dir-demo", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-violin.png", gallery_exe, ["--scene", "chart-violin-histogram-dark", "--demo", "chart-violin-histogram/chart-violin-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-histogram.png", gallery_exe, ["--scene", "chart-violin-histogram-dark", "--demo", "chart-violin-histogram/chart-histogram-fd", "--size", "1280x400", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-bidirectional-bar.png", gallery_exe, ["--scene", "chart-bidirectional-mix-dark", "--demo", "chart-bidirectional-mix/chart-bibar-demo", "--size", "1280x400", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-mix.png", gallery_exe, ["--scene", "chart-bidirectional-mix-dark", "--demo", "chart-bidirectional-mix/chart-mix-demo", "--size", "1280x760", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-gauge.png", gallery_exe, ["--scene", "chart-gauge-venn-dark", "--demo", "chart-gauge-venn/chart-gauge-demo", "--size", "1280x360", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-venn.png", gallery_exe, ["--scene", "chart-gauge-venn-dark", "--demo", "chart-gauge-venn/chart-venn-3-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-wordcloud.png", gallery_exe, ["--scene", "chart-wordcloud-packing-dark", "--demo", "chart-wordcloud-packing/chart-wordcloud-demo", "--size", "1280x430", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-circle-packing.png", gallery_exe, ["--scene", "chart-wordcloud-packing-dark", "--demo", "chart-wordcloud-packing/chart-circle-packing-demo", "--size", "1280x450", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-sunburst.png", gallery_exe, ["--scene", "chart-sunburst-chord-dark", "--demo", "chart-sunburst-chord/chart-sunburst-demo", "--size", "1280x480", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-chord.png", gallery_exe, ["--scene", "chart-sunburst-chord-dark", "--demo", "chart-sunburst-chord/chart-chord-directed-demo", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-indented-tree.png", gallery_exe, ["--scene", "chart-tree-graphs-dark", "--demo", "chart-tree-graphs/chart-indented-tree-demo", "--size", "1280x520", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-fishbone.png", gallery_exe, ["--scene", "chart-tree-graphs-dark", "--demo", "chart-tree-graphs/chart-fishbone-demo", "--size", "1280x530", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-dendrogram.png", gallery_exe, ["--scene", "chart-tree-graphs-dark", "--demo", "chart-tree-graphs/chart-dendrogram-demo", "--size", "1280x540", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("charts-network-graph.png", gallery_exe, ["--scene", "chart-network-graph-dark", "--demo", "chart-network-graph/chart-network-demo", "--size", "1280x640", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # Developer Workbench IDE (6)
            ("devtools-workbench.png", gallery_exe, ["--scene", "dev-workbench-dark", "--demo", "dev-workbench/dev-wb-flagship", "--size", "1440x820", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("devtools-diff-viewer.png", gallery_exe, ["--scene", "dev-diff-viewer-dark", "--demo", "dev-diff-viewer/dev-diff-split", "--size", "1280x430", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("devtools-kanban.png", gallery_exe, ["--scene", "dev-kanban-drawer-dark", "--demo", "dev-kanban/dev-kanban-demo", "--size", "1440x510", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("devtools-log-viewer.png", gallery_exe, ["--scene", "dev-log-viewer-dark", "--demo", "dev-log-viewer/dev-log-demo", "--size", "1440x560", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("devtools-json-tree.png", gallery_exe, ["--scene", "dev-json-tree-dark", "--demo", "dev-json-tree/dev-json-demo", "--size", "1280x455", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("devtools-kv-editor.png", gallery_exe, ["--scene", "dev-kv-editor-dark", "--demo", "dev-kv-editor/dev-kv-demo", "--size", "1280x320", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # Industrial & SCADA (6)
            ("industrial-scada.png", gallery_exe, ["--scene", "ind-scada-dashboard-dark", "--demo", "ind-scada-dashboard/ind-scada-flagship", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("industrial-switches.png", gallery_exe, ["--scene", "ind-mechanical-switches-dark", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("industrial-pid-faceplate.png", gallery_exe, ["--scene", "ind-pid-mimics-dark", "--demo", "ind-pid-mimics/ind-pid-faceplate-demo", "--size", "540x430", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("industrial-compass-adi.png", gallery_exe, ["--scene", "ind-compass-power-dark", "--demo", "ind-compass-power/ind-compass-adi-demo", "--size", "780x355", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("industrial-sync-multimeter.png", gallery_exe, ["--scene", "ind-compass-power-dark", "--demo", "ind-compass-power/ind-sync-multimeter-demo", "--size", "820x375", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("industrial-bit-register.png", gallery_exe, ["--dark", "--demo", "ind-safety-io/ind-reg-demo", "--size", "1280x420", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # Signal & GPU DSP Suite (8)
            ("signal-dsp-lab.png", gallery_exe, ["--dark", "--demo", "signal-dsp-lab/dsp-lab-flagship", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-logic-analyzer.png", gallery_exe, ["--dark", "--demo", "signal-logic-analyzer/la-protocol-decoder", "--size", "1280x430", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-oscilloscope.png", gallery_exe, ["--scene", "signal-oscilloscope-dark", "--demo", "signal-oscilloscope/osc-dual-channel", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-spectrum-fft.png", gallery_exe, ["--dark", "--demo", "signal-spectrum-fft/fft-analyzer-main", "--size", "1280x460", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-spectrogram.png", gallery_exe, ["--dark", "--demo", "signal-spectrogram/sg-main-demo", "--size", "1280x460", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-audio-waveform.png", gallery_exe, ["--dark", "--demo", "signal-audio-waveform/daw-audio-editor", "--size", "1280x390", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-bode-plot.png", gallery_exe, ["--dark", "--demo", "signal-bode-rf/bode-gm-pm-demo", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("signal-rf-eye-constellation.png", gallery_exe, ["--dark", "--demo", "signal-bode-rf/rf-eye-constellation-demo", "--size", "1280x375", "--scale", "1.25", "--settle", "--at", "0.25"]),
            # AI & Chat Workbench (4)
            ("ai-workbench.png", gallery_exe, ["--scene", "ai-workbench-dark", "--demo", "ai-workbench/ai-wb-flagship", "--size", "1440x860", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("ai-chat.png", gallery_exe, ["--scene", "ai-chat", "--demo", "ai-chat/ai-chat-stream", "--size", "1280x640", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("ai-thought-chain.png", gallery_exe, ["--dark", "--demo", "ai-thought-chain/ai-thought-demo", "--size", "1280x500", "--scale", "1.25", "--settle", "--at", "0.25"]),
            ("ai-welcome.png", gallery_exe, ["--dark", "--demo", "ai-welcome/ai-welcome-demo", "--size", "1280x520", "--scale", "1.25", "--settle", "--at", "0.25"]),
        ]
        for filename, exe, cli_args in pillar_jobs:
            if not matches_name(filename):
                continue
            out_path = PILLARS_DIR / filename
            if args.skip_existing and out_path.exists():
                continue
            try:
                sz, w, h = run_snap(exe, cli_args, out_path)
                captured += 1
                total_bytes += sz
                print(f"[pillar] {filename} -> {sz / 1024:.1f} KB ({w}x{h})", flush=True)
            except Exception as exc:
                failures.append((filename, str(exc)))
                print(f"[ERROR pillar] {filename}: {exc}", file=sys.stderr, flush=True)

    if want_all or args.only_components or slug_filter:
        targets = [c for c in items if not slug_filter or c["slug"] in slug_filter]
        for idx, comp in enumerate(targets, 1):
            slug = comp["slug"]
            out_path = COMPONENT_DIR / f"{slug}.png"
            if args.skip_existing and out_path.exists():
                continue
            cli_args = ["--component", slug, "--size", "1280x800", "--scale", "1", "--settle", "--at", "0.25"]
            try:
                sz, w, h = run_snap(gallery_exe, cli_args, out_path)
                captured += 1
                total_bytes += sz
                print(f"[{idx:02d}/{len(targets):02d}] {slug}.png -> {sz / 1024:.1f} KB ({w}x{h})", flush=True)
            except Exception as exc:
                failures.append((slug, str(exc)))
                print(f"[ERROR {slug}] {exc}", file=sys.stderr, flush=True)

    if want_all or args.only_desktop or slug_filter:
        targets = [d for d in desktop_items if not slug_filter or d["slug"] in slug_filter]
        for idx, suite in enumerate(targets, 1):
            slug = suite["slug"]
            out_name = suite["out_name"]
            out_path = DESKTOP_DIR / f"{out_name}.png"
            if args.skip_existing and out_path.exists():
                continue
            cli_args = ["--scene", slug, "--size", "1280x800", "--scale", "1", "--settle", "--at", "0.25"]
            try:
                sz, w, h = run_snap(gallery_exe, cli_args, out_path)
                captured += 1
                total_bytes += sz
                print(f"[desktop {idx:02d}/{len(targets):02d}] {out_name}.png -> {sz / 1024:.1f} KB ({w}x{h})", flush=True)
            except Exception as exc:
                failures.append((slug, str(exc)))
                print(f"[ERROR desktop {slug}] {exc}", file=sys.stderr, flush=True)

    elapsed = time.time() - t0
    print(f"\nDone in {elapsed:.1f}s: captured={captured}, total={total_bytes / (1024 * 1024):.2f} MB, failures={len(failures)}")
    if failures:
        for name, err in failures:
            print(f"  FAIL {name}: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
