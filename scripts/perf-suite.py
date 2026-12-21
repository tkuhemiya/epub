#!/usr/bin/env python3
"""Reproducible scenario-based performance runner, regression checker, and reporter.

Runs host (folio-cli bench) and optional Rune headless 120 FPS scenarios defined in
perf/scenarios.json with warm-up runs, repeated measurements (median/min/max/CV%),
absolute budget enforcement, relative-to-baseline regression detection, Markdown
summaries (for GitHub Actions step summaries), and append-only JSONL history.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
from typing import Any


def git_info() -> dict[str, str]:
    def g(*args: str) -> str:
        res = subprocess.run(["git", *args], capture_output=True, text=True)
        return res.stdout.strip() if res.returncode == 0 else "unknown"

    return {
        "sha": g("rev-parse", "--short=12", "HEAD"),
        "branch": g("rev-parse", "--abbrev-ref", "HEAD"),
        "timestamp": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }


def host_info() -> dict[str, Any]:
    return {
        "platform": platform.platform(),
        "machine": platform.machine(),
        "cpu_count": os.cpu_count() or 1,
        "python": platform.python_version(),
    }


def dig(obj: dict[str, Any], dotted: str) -> float | None:
    cur: Any = obj
    for part in dotted.split("."):
        if not isinstance(cur, dict) or part not in cur:
            return None
        cur = cur[part]
    if isinstance(cur, (int, float)) and not isinstance(cur, bool):
        return float(cur)
    return None


def summarize_samples(values: list[float]) -> dict[str, float]:
    s = sorted(values)
    med = statistics.median(s)
    mean = statistics.fmean(s)
    stdev = statistics.pstdev(s) if len(s) > 1 else 0.0
    cv_pct = (stdev / mean * 100.0) if mean > 0 else 0.0
    return {
        "median": round(med, 3),
        "mean": round(mean, 3),
        "min": round(s[0], 3),
        "max": round(s[-1], 3),
        "cv_pct": round(cv_pct, 2),
        "samples": len(s),
    }


def ensure_fixture(profile: str, path: str) -> None:
    if os.path.exists(path):
        return
    subprocess.run(
        [sys.executable, "scripts/generate-stress-epub.py", "--profile", profile, path],
        check=True,
    )


def run_host_scenario(
    scenario: dict[str, Any],
    cli_bin: str,
    warmup: int,
    runs: int,
) -> dict[str, Any]:
    fixture = scenario["fixture"]
    ensure_fixture(scenario["fixture_profile"], fixture)
    raw_runs: list[dict[str, Any]] = []
    for idx in range(warmup + runs):
        res = subprocess.run(
            [cli_bin, "bench", fixture],
            capture_output=True,
            text=True,
            check=True,
        )
        data = json.loads(res.stdout)
        if idx >= warmup:
            raw_runs.append(data)

    metrics: dict[str, dict[str, float]] = {}
    for metric_key in scenario["metrics"]:
        vals = [v for r in raw_runs if (v := dig(r, metric_key)) is not None]
        if vals:
            metrics[metric_key] = summarize_samples(vals)
    return {"metrics": metrics, "raw_runs": len(raw_runs)}


RUNE_PATTERNS = {
    "first_frame_ms": r"first frame ([0-9.]+) ms",
    "frame_cpu_mean_ms": r"frame cpu mean ([0-9.]+) ms",
    "frame_cpu_p50_ms": r"frame cpu mean [0-9.]+ ms p50 ([0-9.]+)",
    "frame_cpu_p95_ms": r"frame cpu mean [0-9.]+ ms p50 [0-9.]+ p95 ([0-9.]+)",
    "frame_cpu_max_ms": r"max ([0-9.]+), \d+ instances",
    "frame_cpu_p99_ms": r"frame cpu p99 ([0-9.]+) ms",
    "over_budget_after_first": r"over budget (\d+) of \d+ frames",
    "animating_cpu_p50_ms": r"animating frames \d+ \(cpu p50 ([0-9.]+)",
    "animating_cpu_p95_ms": r"animating frames \d+ \(cpu p50 [0-9.]+ p95 ([0-9.]+)",
    "at_rest_cpu_p95_ms": r"forced cpu p50 [0-9.]+ p95 ([0-9.]+)",
}


def parse_rune_stderr(text: str) -> dict[str, float]:
    out: dict[str, float] = {}
    for key, pat in RUNE_PATTERNS.items():
        m = re.search(pat, text)
        if m:
            out[key] = float(m.group(1))
    return out


def run_host_juggle_scenario(
    scenario: dict[str, Any],
    cli_bin: str,
    warmup: int,
    runs: int,
) -> dict[str, Any]:
    fixtures = scenario["fixtures"]
    for item in fixtures:
        ensure_fixture(item["profile"], item["path"])
    paths = [item["path"] for item in fixtures]
    raw_runs: list[dict[str, Any]] = []
    for idx in range(warmup + runs):
        res = subprocess.run(
            [cli_bin, "juggle", *paths],
            capture_output=True,
            text=True,
            check=True,
        )
        data = json.loads(res.stdout)
        if idx >= warmup:
            raw_runs.append(data)

    metrics: dict[str, dict[str, float]] = {}
    for metric_key in scenario["metrics"]:
        vals = [v for r in raw_runs if (v := dig(r, metric_key)) is not None]
        if vals:
            metrics[metric_key] = summarize_samples(vals)
    return {"metrics": metrics, "raw_runs": len(raw_runs)}


def run_rune_scenario(
    scenario: dict[str, Any],
    rune_bin: str,
    warmup: int,
    runs: int,
) -> dict[str, Any]:
    env = os.environ.copy()
    if "book" in scenario:
        book = scenario["book"]
        if book.endswith("stress-heavy.epub"):
            ensure_fixture("stress", book)
        env["FOLIO_BOOK"] = book

    cmd = [
        rune_bin,
        "--scene",
        scenario["scene"],
        "--frames",
        str(scenario.get("frames", 24)),
        "--fps",
        str(scenario.get("fps", 120)),
        "--settle",
    ]
    if "script" in scenario:
        cmd.extend(["--script", scenario["script"]])

    raw_runs: list[dict[str, float]] = []
    with tempfile.TemporaryDirectory(prefix="folio-perf-trace-") as td:
        for idx in range(warmup + runs):
            trace_path = os.path.join(td, f"run-{idx}.jsonl")
            res = subprocess.run(
                [*cmd, "--trace", trace_path],
                env=env,
                capture_output=True,
                text=True,
                check=True,
            )
            parsed = parse_rune_stderr(res.stdout + "\n" + res.stderr)
            if idx >= warmup:
                raw_runs.append(parsed)

    metrics: dict[str, dict[str, float]] = {}
    for metric_key in scenario["metrics"]:
        vals = [r[metric_key] for r in raw_runs if metric_key in r]
        if vals:
            metrics[metric_key] = summarize_samples(vals)
    return {"metrics": metrics, "raw_runs": len(raw_runs)}


def evaluate(
    spec: dict[str, Any],
    scenario: dict[str, Any],
    measured: dict[str, dict[str, float]],
    baseline_scenario: dict[str, Any] | None,
    disable_relative: bool,
) -> list[dict[str, Any]]:
    defaults = spec["defaults"]
    rows: list[dict[str, Any]] = []
    for metric_key, rules in scenario["metrics"].items():
        if metric_key not in measured:
            rows.append(
                {
                    "metric": metric_key,
                    "status": "SKIP",
                    "unit": rules.get("unit", ""),
                    "reason": "metric not produced",
                }
            )
            continue
        stat = measured[metric_key]
        val = stat["median"]
        limit = rules.get("gate", rules.get("max"))
        target = rules.get("target")
        base_val = None
        if baseline_scenario and "metrics" in baseline_scenario:
            b = baseline_scenario["metrics"].get(metric_key)
            if isinstance(b, dict) and "median" in b:
                base_val = float(b["median"])

        delta_pct = None
        if base_val is not None and base_val > 0:
            delta_pct = round((val - base_val) / base_val * 100.0, 1)

        failures: list[str] = []
        if limit is not None and val > float(limit):
            failures.append(f"abs {val:.2f} > gate {float(limit):.2f}")

        if (
            not disable_relative
            and not rules.get("no_relative", False)
            and base_val is not None
        ):
            kind = rules.get("kind", "timing")
            if kind == "memory":
                tol_pct = defaults["regression_pct_memory"]
                floor = defaults["regression_abs_floor_kb"]
            elif kind == "io":
                tol_pct = defaults.get("regression_pct_io", 35.0)
                floor = defaults["regression_abs_floor_ms"]
            else:
                tol_pct = defaults["regression_pct_timing"]
                floor = defaults["regression_abs_floor_ms"]
            allowed = max(base_val * (1.0 + tol_pct / 100.0), base_val + floor)
            if val > allowed:
                failures.append(f"reg {val:.2f} > {allowed:.2f} (base {base_val:.2f} +{tol_pct:.0f}%)")

        target_met = (target is None) or (val <= float(target))
        rows.append(
            {
                "metric": metric_key,
                "unit": rules.get("unit", ""),
                "median": val,
                "min": stat["min"],
                "max": stat["max"],
                "cv_pct": stat["cv_pct"],
                "budget": limit,
                "target": target,
                "target_met": target_met,
                "baseline": base_val,
                "delta_pct": delta_pct,
                "status": "FAIL" if failures else "PASS",
                "reason": "; ".join(failures),
            }
        )
    return rows


def render_markdown(report: dict[str, Any]) -> str:
    lines = [
        f"## Folio Performance Report (`{report['git']['sha']}` on `{report['git']['branch']}`)",
        "",
        f"- **Host:** {report['host']['platform']} ({report['host']['cpu_count']} cores)",
        f"- **Config:** warmup={report['config']['warmup']}, runs={report['config']['runs']}, relative_check={report['config']['relative_check']}",
        f"- **Overall:** **{report['summary']['status']}** "
        f"({report['summary']['passed']} pass, {report['summary']['failed']} fail, "
        f"{report['summary']['skipped_scenarios']} non-host/planned scenarios)",
        "",
    ]
    for sc in report["scenarios"]:
        lines.append(f"### `{sc['id']}` — {sc['name']} ({sc['status']})")
        if sc["status"] in ("requires_hardware", "blocked_on_feature", "scheduled_nightly", "skipped"):
            lines.append(f"> {sc['description']}")
            lines.append("")
            continue
        lines.append("| Metric | Median | Range (min–max, CV%) | Gate | Target | Baseline | Delta | Status |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|---|")
        for r in sc["results"]:
            if r["status"] == "SKIP":
                lines.append(f"| `{r['metric']}` | — | — | — | — | — | — | SKIP ({r['reason']}) |")
                continue
            unit = r["unit"]
            delta = f"{r['delta_pct']:+.1f}%" if r["delta_pct"] is not None else "—"
            base = f"{r['baseline']:.2f} {unit}" if r["baseline"] is not None else "—"
            bud = f"<= {r['budget']:.2f} {unit}" if r["budget"] is not None else "—"
            tgt = f"<= {r['target']:.2f} {unit}" if r.get("target") is not None else "—"
            if r["reason"]:
                status = f"**FAIL** ({r['reason']})"
            elif r.get("target") is not None and not r.get("target_met", True):
                status = "PASS (over target)"
            else:
                status = "PASS"
            lines.append(
                f"| `{r['metric']}` | {r['median']:.2f} {unit} | "
                f"{r['min']:.2f}–{r['max']:.2f} ({r['cv_pct']:.1f}%) | "
                f"{bud} | {tgt} | {base} | {delta} | {status} |"
            )
        lines.append("")
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description="Run Folio scenario-based performance suite.")
    ap.add_argument("--scenarios", default="perf/scenarios.json")
    ap.add_argument("--cli-bin", default="./target/release/folio-cli")
    ap.add_argument("--rune-bin", default="")
    ap.add_argument("--baseline", default="docs/perf-baseline/suite-baseline.json")
    ap.add_argument("--out", default="perf-report.json")
    ap.add_argument("--markdown", default="perf-report.md")
    ap.add_argument("--history", default="")
    ap.add_argument("--warmup", type=int, default=-1)
    ap.add_argument("--runs", type=int, default=-1)
    ap.add_argument("--no-relative", action="store_true")
    ap.add_argument("--update-baseline", action="store_true")
    args = ap.parse_args()

    spec = json.load(open(args.scenarios, encoding="utf-8"))
    warmup = spec["defaults"]["warmup_runs"] if args.warmup < 0 else args.warmup
    runs = spec["defaults"]["measured_runs"] if args.runs < 0 else args.runs
    baseline = None
    if args.baseline and os.path.exists(args.baseline):
        baseline = json.load(open(args.baseline, encoding="utf-8"))

    scenario_reports: list[dict[str, Any]] = []
    passed = failed = skipped_scenarios = 0
    for sc in spec["scenarios"]:
        runner = sc["runner"]
        if sc["status"] != "enforced":
            skipped_scenarios += 1
            scenario_reports.append(
                {
                    "id": sc["id"],
                    "name": sc["name"],
                    "status": sc["status"],
                    "description": sc["description"],
                    "results": [],
                    "metrics": {},
                }
            )
            continue
        if runner == "host":
            measured = run_host_scenario(sc, args.cli_bin, warmup, runs)
        elif runner == "host-juggle":
            measured = run_host_juggle_scenario(sc, args.cli_bin, warmup, runs)
        elif runner == "rune-headless":
            if not args.rune_bin or not os.path.exists(args.rune_bin):
                skipped_scenarios += 1
                scenario_reports.append(
                    {
                        "id": sc["id"],
                        "name": sc["name"],
                        "status": "skipped",
                        "description": "Skipped (pass --rune-bin built with --features rune/tooling).",
                        "results": [],
                        "metrics": {},
                    }
                )
                continue
            measured = run_rune_scenario(sc, args.rune_bin, warmup, runs)
        else:
            skipped_scenarios += 1
            continue

        b_sc = None
        if baseline:
            b_sc = next((x for x in baseline.get("scenarios", []) if x["id"] == sc["id"]), None)
        rows = evaluate(spec, sc, measured["metrics"], b_sc, args.no_relative)
        sc_failed = sum(1 for r in rows if r["status"] == "FAIL")
        passed += sum(1 for r in rows if r["status"] == "PASS")
        failed += sc_failed
        scenario_reports.append(
            {
                "id": sc["id"],
                "name": sc["name"],
                "status": "FAIL" if sc_failed else "PASS",
                "description": sc["description"],
                "metrics": measured["metrics"],
                "results": rows,
            }
        )

    report = {
        "schema_version": 1,
        "git": git_info(),
        "host": host_info(),
        "config": {
            "warmup": warmup,
            "runs": runs,
            "relative_check": not args.no_relative and baseline is not None,
        },
        "summary": {
            "status": "FAIL" if failed else "PASS",
            "passed": passed,
            "failed": failed,
            "skipped_scenarios": skipped_scenarios,
        },
        "scenarios": scenario_reports,
    }

    if os.path.dirname(args.out):
        os.makedirs(os.path.dirname(args.out), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2)
        fh.write("\n")

    md = render_markdown(report)
    if os.path.dirname(args.markdown):
        os.makedirs(os.path.dirname(args.markdown), exist_ok=True)
    with open(args.markdown, "w", encoding="utf-8") as fh:
        fh.write(md)

    if args.update_baseline:
        os.makedirs(os.path.dirname(args.baseline) or ".", exist_ok=True)
        with open(args.baseline, "w", encoding="utf-8") as fh:
            json.dump(report, fh, indent=2)
            fh.write("\n")
        print(f"Updated baseline: {args.baseline}")

    if args.history:
        os.makedirs(os.path.dirname(args.history) or ".", exist_ok=True)
        summary_entry = {
            "timestamp": report["git"]["timestamp"],
            "sha": report["git"]["sha"],
            "branch": report["git"]["branch"],
            "status": report["summary"]["status"],
            "metrics": {
                sc["id"]: {k: v["median"] for k, v in sc["metrics"].items()}
                for sc in scenario_reports
                if sc["metrics"]
            },
        }
        with open(args.history, "a", encoding="utf-8") as fh:
            fh.write(json.dumps(summary_entry) + "\n")

    print(md)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
