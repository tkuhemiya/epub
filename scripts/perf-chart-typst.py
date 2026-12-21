#!/usr/bin/env python3
"""Render a dark-themed before-vs-after performance report via Typst (no browser/packages).

Reads a JSON report produced by scripts/perf-suite.py and writes a self-contained .typ
document matching Folio's dark report palette (#0a0a0a canvas, #111111 cards, #f47189 before,
#26c485 after/improved, #ef4444 regression). Optionally compiles to PNG via `typst`.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from typing import Any


def find_metric(report: dict[str, Any], scenario_id: str, metric: str) -> dict[str, Any] | None:
    for sc in report.get("scenarios", []):
        if sc.get("id") == scenario_id:
            for row in sc.get("results", []):
                if row.get("metric") == metric and row.get("status") != "SKIP":
                    return row
    return None


def typ_escape(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("#", "\\#").replace("$", "\\$")


def fmt_val(v: float, unit: str) -> str:
    if unit == "KB":
        return f"{v / 1024.0:.1f} MB"
    if unit == "ms":
        return f"{v:.1f} ms" if v >= 10 else f"{v:.2f} ms"
    return f"{v:.1f} {unit}".strip()


def fmt_delta(delta_pct: float | None) -> str:
    if delta_pct is None:
        return "no base"
    sign = "+" if delta_pct > 0 else ""
    return f"{sign}{delta_pct:.1f}%"


def color_for(row: dict[str, Any]) -> str:
    if row.get("status") == "FAIL":
        return "#ef4444"
    d = row.get("delta_pct")
    if d is not None and d > 5.0:
        return "#f59e0b"
    return "#26c485"


def kpi_block(title: str, row: dict[str, Any] | None) -> str:
    if not row:
        return (
            f'kpi_card("{typ_escape(title)}", "—", "not run", rgb("#8f8f8f"))'
        )
    val = fmt_val(float(row["median"]), row.get("unit", ""))
    base = row.get("baseline")
    if base is not None:
        sub = f"was {fmt_val(float(base), row.get('unit', ''))} ({fmt_delta(row.get('delta_pct'))})"
    else:
        sub = f"gate <= {fmt_val(float(row['budget']), row.get('unit', ''))}" if row.get("budget") is not None else ""
    return (
        f'kpi_card("{typ_escape(title)}", "{typ_escape(val)}", '
        f'"{typ_escape(sub)}", rgb("{color_for(row)}"))'
    )


def chart_rows_typ(
    report: dict[str, Any],
    specs: list[tuple[str, str, str, float]],
    max_cap_override: float | None = None,
) -> tuple[str, float]:
    """Build Typst array literal of (label, before, after, after_hex, delta_text)."""
    items: list[tuple[str, float, float, str, str, str]] = []
    peak = 0.0
    for label, sc_id, metric, div in specs:
        row = find_metric(report, sc_id, metric)
        if not row:
            continue
        after = float(row["median"]) / div
        before = float(row["baseline"]) / div if row.get("baseline") is not None else after
        peak = max(peak, before, after)
        unit_label = "MB" if div == 1024.0 else row.get("unit", "")
        val_txt = f"{after:.1f}" if after >= 10 else f"{after:.2f}"
        delta = f" ({fmt_delta(row.get('delta_pct'))})" if row.get("delta_pct") is not None else ""
        items.append((label, before, after, color_for(row), f"{val_txt} {unit_label}{delta}".strip(), unit_label))

    if not items:
        return "()", 100.0
    scale_max = max_cap_override if max_cap_override else max(1.0, peak * 1.18)
    # Round up to a neat multiple for clean axis ticks
    if scale_max <= 5.0:
        step = 0.5
        scale_max = round((int(scale_max / step) + (0 if scale_max % step == 0 else 1)) * step, 2)
    else:
        step = 10.0 if scale_max <= 100 else (25.0 if scale_max <= 250 else 50.0)
        scale_max = float((int(scale_max / step) + 1) * step)
    entries = []
    for label, before, after, hex_c, txt, _ in items:
        entries.append(
            f'  (label: "{typ_escape(label)}", before: {before:.3f}, after: {after:.3f}, '
            f'color: rgb("{hex_c}"), note: "{typ_escape(txt)}"),'
        )
    return "(\n" + "\n".join(entries) + "\n)", float(scale_max)


def build_typst(report: dict[str, Any]) -> str:
    git = report.get("git", {})
    host = report.get("host", {})
    summary = report.get("summary", {})
    overall = summary.get("status", "UNKNOWN")
    badge_color = "#26c485" if overall == "PASS" else "#ef4444"
    sha = git.get("sha", "unknown")
    branch = git.get("branch", "unknown")
    passed = summary.get("passed", 0)
    failed = summary.get("failed", 0)
    cfg = report.get("config", {})
    failed_items = []
    for sc in report.get("scenarios", []):
        for row in sc.get("results", []):
            if row.get("status") == "FAIL":
                failed_items.append(f"{sc.get('id')}.{row.get('metric')} ({row.get('reason', '')})")
    failed_banner = ""
    if failed_items:
        joined = typ_escape(" · ".join(failed_items[:3]))
        if len(failed_items) > 3:
            joined += f" · +{len(failed_items) - 3} more"
        failed_banner = (
            f'\n#v(6pt)\n'
            f'#box(width: 100%, fill: rgb("#ef4444").transparentize(88%), '
            f'stroke: 0.7pt + rgb("#ef4444"), radius: 5pt, inset: (x: 9pt, y: 5pt))['
            f'#text(font: mono_font, size: 7.4pt, fill: rgb("#fca5a5"))[Failed: {joined}]]\n'
        )

    kpis = [
        kpi_block("Library Open Max", find_metric(report, "book_juggle_library_vs_files", "library_open.max_ms")),
        kpi_block("Library Open Median", find_metric(report, "book_juggle_library_vs_files", "library_open.median_ms")),
        kpi_block("Files Open Median", find_metric(report, "book_juggle_library_vs_files", "files_open.median_ms")),
        kpi_block("Anim CPU p95 (120Hz)", find_metric(report, "render_rapid_page_turns_120hz", "animating_cpu_p95_ms")),
    ]

    latency_rows, latency_max = chart_rows_typ(
        report,
        [
            ("Library open (max)", "book_juggle_library_vs_files", "library_open.max_ms", 1.0),
            ("Library open (p95)", "book_juggle_library_vs_files", "library_open.p95_ms", 1.0),
            ("Library open (median)", "book_juggle_library_vs_files", "library_open.median_ms", 1.0),
            ("Files open (max)", "book_juggle_library_vs_files", "files_open.max_ms", 1.0),
            ("Files open (median)", "book_juggle_library_vs_files", "files_open.median_ms", 1.0),
            ("Stress cold reflow", "complex_stress_doc", "reflow_chapter_0.theme_dark.ms", 1.0),
            ("Stress full load", "complex_stress_doc", "loading.load_full_ms", 1.0),
        ],
    )

    mem_rows, mem_max = chart_rows_typ(
        report,
        [
            ("Stress peak RSS (MB)", "complex_stress_doc", "memory_kb.peak_hwm", 1024.0),
            ("Juggle peak HWM (MB)", "book_juggle_library_vs_files", "memory_kb.peak_hwm", 1024.0),
            ("Large peak RSS (MB)", "large_doc_load_paginate", "memory_kb.peak_hwm", 1024.0),
            ("Small peak RSS (MB)", "small_doc_load_paginate", "memory_kb.peak_hwm", 1024.0),
        ],
    )

    render_rows, render_max = chart_rows_typ(
        report,
        [
            ("Menu p95 CPU (ms)", "render_reading_menu_blur_120hz", "frame_cpu_p95_ms", 1.0),
            ("Activity p95 CPU (ms)", "render_activity_grid_120hz", "frame_cpu_p95_ms", 1.0),
            ("Library p95 CPU (ms)", "render_library_cards_120hz", "frame_cpu_p95_ms", 1.0),
            ("Rapid turn anim p95", "render_rapid_page_turns_120hz", "animating_cpu_p95_ms", 1.0),
            ("Reading idle p95", "render_reading_light_120hz", "frame_cpu_p95_ms", 1.0),
        ],
        max_cap_override=2.0,
    )

    return f"""#set page(width: 560pt, height: auto, margin: 14pt, fill: rgb("#0a0a0a"))
#set text(font: "DejaVu Sans", fill: rgb("#f0f0f0"), size: 9.2pt)

#let bg_card = rgb("#111111")
#let bd_card = rgb("#262626")
#let fg_main = rgb("#f0f0f0")
#let fg_muted = rgb("#8f8f8f")
#let c_before = rgb("#f47189")
#let c_grid = rgb("#222222")
#let c_green = rgb("#26c485")
#let mono_font = "DejaVu Sans Mono"

#let kpi_card(label, value, sub, accent) = box(
  width: 100%,
  fill: bg_card,
  stroke: 0.8pt + bd_card,
  radius: 7pt,
  inset: (x: 10pt, y: 9pt),
)[
  #text(size: 7.8pt, fill: fg_muted)[#label]
  #v(2pt)
  #text(font: mono_font, size: 13.5pt, weight: "bold", fill: accent)[#value]
  #v(2pt)
  #text(size: 7.4pt, fill: fg_muted)[#sub]
]

#let bar_chart(rows, max_v, unit, show_legend: false) = {{
  let label_w = 132pt
  let bar_area_w = 258pt
  let note_w = 96pt
  let tick_count = 4
  block(width: 100%)[
    #for r in rows {{
      let bw = calc.max(2pt, (calc.min(r.before, max_v) / max_v) * bar_area_w)
      let aw = calc.max(2pt, (calc.min(r.after, max_v) / max_v) * bar_area_w)
      grid(
        columns: (label_w, bar_area_w, note_w),
        column-gutter: 7pt,
        align: (right + horizon, left + horizon, left + horizon),
        [#text(size: 8.5pt, fill: fg_main)[#r.label]],
        [
          #stack(
            dir: ttb,
            spacing: 2pt,
            rect(width: bw, height: 7.5pt, radius: 2pt, fill: c_before),
            rect(width: aw, height: 7.5pt, radius: 2pt, fill: r.color),
          )
        ],
        [#text(font: mono_font, size: 7.5pt, fill: fg_muted)[#r.note]],
      )
      v(6.5pt)
    }}
    #grid(
      columns: (label_w, bar_area_w, note_w),
      column-gutter: 7pt,
      [],
      [
        #line(length: bar_area_w, stroke: 0.6pt + c_grid)
        #v(2.5pt)
        #grid(
          columns: (1fr, 1fr, 1fr, 1fr, auto),
          ..range(0, tick_count + 1).map(i => {{
            let tv = max_v * i / tick_count
            let lbl = if calc.round(tv) == tv {{ str(int(tv)) }} else {{ str(calc.round(tv, digits: 1)) }}
            text(font: mono_font, size: 7.2pt, fill: fg_muted)[#lbl]
          }})
        )
      ],
      [],
    )
    #if show_legend [
      #v(7pt)
      #stack(
        dir: ltr,
        spacing: 11pt,
        [#box(width: 7pt, height: 7pt, radius: 1.5pt, fill: c_before) #h(3pt) #text(size: 7.8pt, fill: fg_muted)[Before (baseline)]],
        [#box(width: 7pt, height: 7pt, radius: 1.5pt, fill: c_green) #h(3pt) #text(size: 7.8pt, fill: fg_muted)[After (this run)]],
        [#box(width: 7pt, height: 7pt, radius: 1.5pt, fill: rgb("#f59e0b")) #h(3pt) #text(size: 7.8pt, fill: fg_muted)[Slower (>+5%)]],
        [#box(width: 7pt, height: 7pt, radius: 1.5pt, fill: rgb("#ef4444")) #h(3pt) #text(size: 7.8pt, fill: fg_muted)[FAIL]],
      )
    ]
  ]
}}

#let section_card(title, desc, body) = box(
  width: 100%,
  fill: bg_card,
  stroke: 0.8pt + bd_card,
  radius: 7pt,
  inset: (x: 13pt, y: 11pt),
)[
  #text(size: 10.8pt, weight: "bold", fill: fg_main)[#title]
  #v(1.5pt)
  #text(size: 8pt, fill: fg_muted)[#desc]
  #v(9pt)
  #body
]

// Header
#grid(
  columns: (1fr, auto),
  align: (left + horizon, right + horizon),
  [
    #text(size: 12.2pt, weight: "bold", fill: fg_main)[Folio CI Perf Report]
    #h(6pt)
    #text(font: mono_font, size: 7.8pt, fill: fg_muted)[{typ_escape(branch)} @ {typ_escape(sha)}]
  ],
  box(
    fill: rgb("{badge_color}").transparentize(82%),
    stroke: 0.8pt + rgb("{badge_color}"),
    radius: 5pt,
    inset: (x: 8pt, y: 3pt),
  )[#text(font: mono_font, size: 8.2pt, weight: "bold", fill: rgb("{badge_color}"))[{overall} · {passed}/{passed + failed}]],
)

#v(9pt){failed_banner}

// KPI row
#grid(
  columns: (1fr, 1fr, 1fr, 1fr),
  column-gutter: 7pt,
  {", ".join(kpis)},
)

#v(9pt)

#section_card(
  "Book Open, Juggle & Loading Latency (ms)",
  "Lower is better. Compared against docs/perf-baseline/suite-baseline.json.",
  bar_chart({latency_rows}, {latency_max:.1f}, "ms", show_legend: true),
)

#v(9pt)

#section_card(
  "Peak Memory (RSS / HWM, MB)",
  "Per-fixture memory ceilings across small, large, and stress EPUBs.",
  bar_chart({mem_rows}, {mem_max:.1f}, "MB"),
)

#v(9pt)

#section_card(
  "120 FPS Headless Frame CPU p95 (ms, budget <= 8.33)",
  "Rune frame encoding CPU per scene (target <= 1.50 ms).",
  bar_chart({render_rows}, {render_max:.1f}, "ms"),
)

#v(7pt)
#align(center)[
  #text(font: mono_font, size: 7.2pt, fill: fg_muted)[
    Host: {typ_escape(str(host.get('cpu_count', '?')))} cores · warmup={cfg.get('warmup', '?')} · runs={cfg.get('runs', '?')} · relative_check={cfg.get('relative_check', '?')}
  ]
]
"""


def main() -> int:
    ap = argparse.ArgumentParser(description="Generate Typst before/after PNG chart from perf-report.json.")
    ap.add_argument("--report", required=True, help="Path to perf-report.json")
    ap.add_argument("--typ", default="perf-report.typ", help="Output .typ path")
    ap.add_argument("--png", default="perf-report.png", help="Output .png path")
    ap.add_argument("--ppi", type=int, default=144)
    ap.add_argument("--no-compile", action="store_true")
    args = ap.parse_args()

    with open(args.report, encoding="utf-8") as fh:
        report = json.load(fh)
    typ_src = build_typst(report)
    if os.path.dirname(args.typ):
        os.makedirs(os.path.dirname(args.typ), exist_ok=True)
    with open(args.typ, "w", encoding="utf-8") as fh:
        fh.write(typ_src)

    if args.no_compile:
        print(f"Wrote {args.typ}")
        return 0
    typst = shutil.which("typst")
    if not typst:
        print("typst not found in PATH; install typst or pass --no-compile", file=sys.stderr)
        return 1
    if os.path.dirname(args.png):
        os.makedirs(os.path.dirname(args.png), exist_ok=True)
    subprocess.run([typst, "compile", "--ppi", str(args.ppi), args.typ, args.png], check=True)
    print(f"Rendered {args.png}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
