#!/usr/bin/env bash
# Reproducible Android profiling & telemetry helper for Folio (read-only adb metrics).
# UI interactions (launch, tap, swipe, back) should be driven via T3 Code's bound agent-device CLI.
#
# Usage:
#   scripts/perf-android.sh specs                  # Device hardware, display, GPU, tool availability
#   scripts/perf-android.sh prepare                # Push corpus EPUBs (incl. stress-heavy.epub) to Download/
#   scripts/perf-android.sh reset                  # Reset gfxinfo, logcat crash buffer, batterystats
#   scripts/perf-android.sh pid                    # Print current app.folio PID (empty if not running)
#   scripts/perf-android.sh gfxinfo [out.txt]      # Capture & parse dumpsys gfxinfo app.folio framestats
#   scripts/perf-android.sh sf-latency [layer]     # Capture SurfaceFlinger --latency timestamps
#   scripts/perf-android.sh meminfo [out.txt]      # Capture & parse dumpsys meminfo app.folio
#   scripts/perf-android.sh cpu <secs> [out.json]  # Sample /proc/<pid>/stat & /task/*/stat over <secs>
#   scripts/perf-android.sh gpu                    # Probe dumpsys gpu / SurfaceFlinger VRAM visibility
#   scripts/perf-android.sh io-power               # Probe /proc/<pid>/io, procstats, batterystats
#   scripts/perf-android.sh idle <secs>            # Frames the reading surface drew in <secs> (DoD Q1)
#   scripts/perf-android.sh crashes                # Dump app.folio / libhwui fatal crash entries
set -euo pipefail

PKG="app.folio"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

if [[ -f "$HOME/.local/share/folio-env.sh" ]]; then
  # shellcheck disable=SC1091
  source "$HOME/.local/share/folio-env.sh"
fi

get_pid() {
  adb shell pidof "$PKG" 2>/dev/null | tr -d '\r' | awk '{print $1}'
}

cmd="${1:-specs}"
shift || true

case "$cmd" in
  specs)
    python3 - <<'PY'
import json, subprocess

def sh(cmd):
    return subprocess.run(cmd, capture_output=True, text=True).stdout.strip()

def adb(arg):
    return sh(["adb", "shell", arg])

info = {
    "model": adb("getprop ro.product.model"),
    "manufacturer": adb("getprop ro.product.manufacturer"),
    "android_release": adb("getprop ro.build.version.release"),
    "sdk": adb("getprop ro.build.version.sdk"),
    "cpu_cores": adb("nproc"),
    "mem_total_kb": adb("awk '/MemTotal/{print $2}' /proc/meminfo"),
    "mem_avail_kb": adb("awk '/MemAvailable/{print $2}' /proc/meminfo"),
    "display_size": adb("wm size"),
    "display_density": adb("wm density"),
    "refresh_rate": adb("dumpsys SurfaceFlinger | grep -m1 'refresh-rate'"),
    "gles": adb("dumpsys SurfaceFlinger | grep -m1 'GLES:'"),
    "supported_modes": adb("dumpsys display | grep -m1 'supportedModes'"),
    "tools": {
        "simpleperf": bool(adb("which simpleperf 2>/dev/null")),
        "atrace": bool(adb("which atrace 2>/dev/null")),
        "perfetto": bool(adb("which perfetto 2>/dev/null")),
    },
    "package_last_update": adb("dumpsys package app.folio | grep -m1 lastUpdateTime"),
}
print(json.dumps(info, indent=2))
PY
    ;;

  prepare)
    for f in pg-alice.epub pg-pride-and-prejudice.epub stress-heavy.epub; do
      src="$REPO_ROOT/corpus/$f"
      if [[ ! -f "$src" ]]; then
        echo "missing $src" >&2
        exit 1
      fi
      adb push "$src" "/sdcard/Download/$f"
      adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE \
        -d "file:///sdcard/Download/$f" >/dev/null
    done
    adb shell ls -lh /sdcard/Download/*.epub
    ;;

  reset)
    adb shell dumpsys gfxinfo "$PKG" reset >/dev/null 2>&1 || true
    adb shell dumpsys batterystats --reset >/dev/null 2>&1 || true
    adb logcat -b crash -c 2>/dev/null || true
    echo "reset complete"
    ;;

  pid)
    get_pid || true
    ;;

  gfxinfo)
    out="${1:-}"
    raw="$(adb shell dumpsys gfxinfo "$PKG" framestats 2>/dev/null | tr -d '\r')"
    if [[ -n "$out" ]]; then
      printf '%s\n' "$raw" >"$out"
    fi
    RAW_GFX="$raw" python3 - <<'PY'
import json, os, re

raw = os.environ["RAW_GFX"]
def grab_int(pat):
    m = re.search(pat, raw)
    return int(m.group(1)) if m else None

def grab_pct(label):
    m = re.search(rf"{re.escape(label)}:\s*(\d+)ms", raw)
    return int(m.group(1)) if m else None

# Parse framestats CSV rows between ---PROFILEDATA--- markers.
# Android 12 columns: Flags(0), FrameTimelineVsyncId(1), IntendedVsync(2), Vsync(3),
# InputEventId(4), HandleInputStart(5), AnimationStart(6), PerformTraversalsStart(7),
# DrawStart(8), FrameDeadline(9), FrameInterval(10), SyncQueued(11), SyncStart(12),
# IssueDrawCommandsStart(13), SwapBuffers(14), FrameCompleted(15), DequeueBufferDuration(16),
# QueueBufferDuration(17), GpuCompleted(18), ...
frame_total_ms = []
input_to_vsync_ms = []
gpu_ms = []
ui_draw_ms = []
missed_vsync_intervals = 0
in_data = False
last_vsync = None
for line in raw.splitlines():
    if line.startswith("---PROFILEDATA---"):
        in_data = not in_data
        continue
    if not in_data or line.startswith("Flags,") or not line.strip():
        continue
    cols = line.split(",")
    if len(cols) < 19:
        continue
    try:
        flags = int(cols[0])
        intended = int(cols[2])
        vsync = int(cols[3])
        draw_start = int(cols[8])
        sync_queued = int(cols[11])
        swap = int(cols[14])
        completed = int(cols[15])
        gpu_completed = int(cols[18])
    except ValueError:
        continue
    if flags != 0 or intended <= 0 or completed <= 0 or completed < intended:
        continue
    total = (completed - intended) / 1e6
    if 0.0 < total < 10000.0:
        frame_total_ms.append(total)
    if vsync > intended:
        input_to_vsync_ms.append((vsync - intended) / 1e6)
    if draw_start > 0 and sync_queued >= draw_start:
        ui_draw_ms.append((sync_queued - draw_start) / 1e6)
    if swap > 0 and gpu_completed >= swap:
        gpu_ms.append((gpu_completed - swap) / 1e6)
    if last_vsync is not None and vsync > last_vsync:
        dt = (vsync - last_vsync) / 1e6
        if dt > 20.0:
            missed_vsync_intervals += 1
    last_vsync = vsync

def stats(xs):
    if not xs:
        return None
    s = sorted(xs)
    n = len(s)
    def pct(p):
        return round(s[min(n - 1, int((n - 1) * p / 100))], 2)
    return {
        "count": n,
        "mean_ms": round(sum(s) / n, 2),
        "p50_ms": pct(50),
        "p95_ms": pct(95),
        "p99_ms": pct(99),
        "max_ms": round(s[-1], 2),
        "over_8_33ms": sum(1 for x in s if x > 8.33),
        "over_16_67ms": sum(1 for x in s if x > 16.67),
    }

result = {
    "total_frames_rendered": grab_int(r"Total frames rendered:\s*(\d+)"),
    "janky_frames": grab_int(r"Janky frames:\s*(\d+)"),
    "janky_frames_legacy": grab_int(r"Janky frames \(legacy\):\s*(\d+)"),
    "missed_vsync": grab_int(r"Number Missed Vsync:\s*(\d+)"),
    "slow_ui_thread": grab_int(r"Number Slow UI thread:\s*(\d+)"),
    "slow_issue_draw": grab_int(r"Number Slow issue draw commands:\s*(\d+)"),
    "high_input_latency": grab_int(r"Number High input latency:\s*(\d+)"),
    "gfxinfo_p50_ms": grab_pct("50th percentile"),
    "gfxinfo_p90_ms": grab_pct("90th percentile"),
    "gfxinfo_p95_ms": grab_pct("95th percentile"),
    "gfxinfo_p99_ms": grab_pct("99th percentile"),
    "framestats_total_ms": stats(frame_total_ms),
    "framestats_ui_draw_ms": stats(ui_draw_ms),
    "framestats_gpu_after_swap_ms": stats(gpu_ms),
    "framestats_vsync_delay_ms": stats(input_to_vsync_ms),
    "large_vsync_gaps_over_20ms": missed_vsync_intervals,
}
print(json.dumps(result, indent=2))
PY
    ;;

  sf-latency)
    layer="${1:-}"
    if [[ -z "$layer" ]]; then
      layer="$(adb shell dumpsys SurfaceFlinger --list 2>/dev/null | tr -d '\r' | grep -m1 'SurfaceView.*BLAST' || adb shell dumpsys SurfaceFlinger --list 2>/dev/null | tr -d '\r' | grep -m1 'app.folio/app.folio.FolioActivity' || true)"
    fi
    if [[ -z "$layer" ]]; then
      echo '{"error": "no active SurfaceFlinger layer for app.folio"}'
      exit 0
    fi
    esc_layer="${layer//\'/\'\\\'\'}"
    raw="$(adb shell "dumpsys SurfaceFlinger --latency '$esc_layer'" 2>/dev/null | tr -d '\r')"
    LAYER="$layer" RAW_SF="$raw" python3 - <<'PY'
import json, os

lines = [l.strip() for l in os.environ["RAW_SF"].splitlines() if l.strip()]
refresh_ns = int(lines[0]) if lines and lines[0].isdigit() else None
present = []
for l in lines[1:]:
    parts = l.split()
    if len(parts) != 3:
        continue
    try:
        app, actual, ready = map(int, parts)
    except ValueError:
        continue
    if actual > 0 and actual < (1 << 62):
        present.append((app, actual, ready))
deltas = [(present[i][1] - present[i-1][1]) / 1e6 for i in range(1, len(present)) if present[i][1] > present[i-1][1]]
active_deltas = [d for d in deltas if d < 250.0]
pipeline_ms = [(p[1] - p[0]) / 1e6 for p in present if p[0] > 0 and p[1] >= p[0] and (p[1] - p[0]) / 1e6 < 250.0]
def pct(xs, p):
    if not xs:
        return None
    s = sorted(xs)
    return round(s[min(len(s) - 1, int((len(s) - 1) * p / 100))], 2)
avg_fps = round(1000.0 / (sum(active_deltas) / len(active_deltas)), 2) if active_deltas else None
print(json.dumps({
    "layer": os.environ["LAYER"],
    "refresh_period_ms": round(refresh_ns / 1e6, 3) if refresh_ns else None,
    "samples": len(present),
    "active_intervals": len(active_deltas),
    "active_mean_ms": round(sum(active_deltas) / len(active_deltas), 2) if active_deltas else None,
    "active_p50_ms": pct(active_deltas, 50),
    "active_p95_ms": pct(active_deltas, 95),
    "active_p99_ms": pct(active_deltas, 99),
    "active_max_ms": round(max(active_deltas), 2) if active_deltas else None,
    "active_effective_fps": avg_fps,
    "pipeline_p50_ms": pct(pipeline_ms, 50),
    "pipeline_p95_ms": pct(pipeline_ms, 95),
    "pipeline_max_ms": round(max(pipeline_ms), 2) if pipeline_ms else None,
    "dropped_over_20ms": sum(1 for d in active_deltas if d > 20.0),
    "dropped_over_33_3ms": sum(1 for d in active_deltas if d > 33.34),
}, indent=2))
PY
    ;;

  meminfo)
    out="${1:-}"
    raw="$(adb shell dumpsys meminfo "$PKG" 2>/dev/null | tr -d '\r')"
    if [[ -n "$out" ]]; then
      printf '%s\n' "$raw" >"$out"
    fi
    RAW_MEM="$raw" python3 - <<'PY'
import json, os, re

raw = os.environ["RAW_MEM"]
def grab_line(label):
    m = re.search(rf"^\s*{re.escape(label)}:\s*(\d+)", raw, re.M)
    return int(m.group(1)) if m else None

def grab_inline(label):
    m = re.search(rf"{re.escape(label)}:\s*(\d+)", raw)
    return int(m.group(1)) if m else None

def grab_pair(label):
    m = re.search(rf"^\s*{re.escape(label)}\s+(\d+)\s+\d+\s+\d+\s+\d+\s+(\d+)", raw, re.M)
    return {"pss_kb": int(m.group(1)), "rss_kb": int(m.group(2))} if m else None

out = {
    "total_pss_kb": grab_inline("TOTAL PSS") or grab_line("TOTAL"),
    "total_rss_kb": grab_inline("TOTAL RSS"),
    "java_heap_kb": grab_line("Java Heap"),
    "native_heap_kb": grab_line("Native Heap"),
    "code_kb": grab_line("Code"),
    "stack_kb": grab_line("Stack"),
    "graphics_kb": grab_line("Graphics"),
    "private_other_kb": grab_line("Private Other"),
    "system_kb": grab_line("System"),
    "unknown_detail": grab_pair("Unknown"),
    "gl_mtrack": grab_pair("GL mtrack"),
    "egl_mtrack": grab_pair("EGL mtrack"),
}
print(json.dumps(out, indent=2))
PY
    ;;

  cpu)
    secs="${1:-10}"
    out="${2:-}"
    pid="$(get_pid)"
    if [[ -z "$pid" ]]; then
      echo '{"error": "app.folio not running"}'
      exit 1
    fi
    snap_stat() {
      adb shell "cat /proc/$pid/stat; echo '---THREADS---'; for f in /proc/$pid/task/*/stat; do cat \"\$f\" 2>/dev/null || true; done; echo '---SYS---'; head -n1 /proc/stat; getconf CLK_TCK" 2>/dev/null | tr -d '\r'
    }
    s0="$(snap_stat)"
    sleep "$secs"
    s1="$(snap_stat)"
    S0="$s0" S1="$s1" SECS="$secs" python3 - <<'PY'
import json, os

def parse(text):
    sec_proc, rest = text.split("---THREADS---", 1)
    sec_thr, sec_sys = rest.split("---SYS---", 1)
    def pstat(line):
        rp = line.rfind(")")
        if rp < 0:
            return None
        pid_comm = line[:rp+1]
        pid = pid_comm.split(" ", 1)[0]
        comm = pid_comm[pid_comm.find("(")+1:rp]
        fields = line[rp+2:].split()
        if len(fields) < 15:
            return None
        return (pid, comm, int(fields[11]), int(fields[12])) # utime, stime
    proc = pstat(sec_proc.strip().splitlines()[0]) if sec_proc.strip() else None
    threads = {}
    for l in sec_thr.splitlines():
        p = pstat(l.strip())
        if p:
            threads[p[0]] = p
    sys_lines = [l.strip() for l in sec_sys.splitlines() if l.strip()]
    clk_tck = int(sys_lines[-1]) if sys_lines and sys_lines[-1].isdigit() else 100
    cpu_vals = [int(x) for x in sys_lines[0].split()[1:]] if sys_lines else []
    sys_total = sum(cpu_vals)
    sys_idle = cpu_vals[3] + (cpu_vals[4] if len(cpu_vals) > 4 else 0)
    return proc, threads, sys_total, sys_idle, clk_tck

p0, t0, st0, si0, hz = parse(os.environ["S0"])
p1, t1, st1, si1, _ = parse(os.environ["S1"])
secs = float(os.environ["SECS"])
proc_ticks = ((p1[2] - p0[2]) + (p1[3] - p0[3])) if (p0 and p1) else 0
sys_dt = max(1, st1 - st0)
sys_busy_pct = round(100.0 * (1.0 - (si1 - si0) / sys_dt), 2)
thr_deltas = []
for tid, (_, comm, u1, s1) in t1.items():
    if tid in t0:
        _, _, u0, s0 = t0[tid]
        dt = (u1 - u0) + (s1 - s0)
        if dt > 0:
            thr_deltas.append({
                "tid": tid,
                "name": comm,
                "cpu_s": round(dt / hz, 3),
                "one_core_pct": round(100.0 * dt / (hz * secs), 2),
            })
thr_deltas.sort(key=lambda x: x["cpu_s"], reverse=True)
print(json.dumps({
    "duration_s": secs,
    "clk_tck": hz,
    "app_cpu_s": round(proc_ticks / hz, 3),
    "app_one_core_pct": round(100.0 * proc_ticks / (hz * secs), 2),
    "system_busy_pct": sys_busy_pct,
    "top_threads": thr_deltas[:10],
}, indent=2))
PY
    if [[ -n "$out" ]]; then
      true
    fi
    ;;

  gpu)
    gpu_dump="$(adb shell dumpsys gpu 2>/dev/null | tr -d '\r' | head -n 40 || true)"
    sf_vram="$(adb shell dumpsys SurfaceFlinger 2>/dev/null | tr -d '\r' | grep -iE 'GLES:|GraphicBuffer|Allocated|total.*byte|hwbinder' | head -n 20 || true)"
    mem_gpu="$(adb shell dumpsys meminfo "$PKG" 2>/dev/null | tr -d '\r' | grep -iE 'Graphics|GL mtrack|EGL mtrack|DMA' || true)"
    GPU_DUMP="$gpu_dump" SF_VRAM="$sf_vram" MEM_GPU="$mem_gpu" python3 - <<'PY'
import json, os
gd = os.environ["GPU_DUMP"]
print(json.dumps({
    "dumpsys_gpu_excerpt": gd.splitlines()[:15],
    "gpu_memory_map_available": ("empty" not in gd.lower()) and bool(gd.strip()),
    "meminfo_graphics_lines": [l.strip() for l in os.environ["MEM_GPU"].splitlines() if l.strip()],
    "surfaceflinger_gpu_lines": [l.strip() for l in os.environ["SF_VRAM"].splitlines() if l.strip()][:10],
    "note": "Non-root SM-A125F PowerVR GE8320 does not expose live GPU utilization % or VRAM map via dumpsys gpu.",
}, indent=2))
PY
    ;;

  io-power)
    pid="$(get_pid || true)"
    io_raw="unavailable (app not running)"
    if [[ -n "$pid" ]]; then
      io_raw="$(adb shell "cat /proc/$pid/io 2>&1" | tr -d '\r' || true)"
    fi
    batt="$(adb shell "dumpsys batterystats $PKG 2>/dev/null | head -n 60" | tr -d '\r' || true)"
    procstats="$(adb shell "dumpsys procstats --hours 1 $PKG 2>/dev/null | head -n 40" | tr -d '\r' || true)"
    IO_RAW="$io_raw" BATT="$batt" PSTAT="$procstats" python3 - <<'PY'
import json, os
io_raw = os.environ["IO_RAW"].strip()
io_perm_denied = "Permission denied" in io_raw or "unavailable" in io_raw
io_map = {}
if not io_perm_denied:
    for line in io_raw.splitlines():
        if ":" in line:
            k, v = line.split(":", 1)
            io_map[k.strip()] = v.strip()
print(json.dumps({
    "proc_io": "unavailable (non-root Permission denied)" if io_perm_denied else io_map,
    "proc_io_raw": io_raw.splitlines()[:10],
    "batterystats_excerpt": [l for l in os.environ["BATT"].splitlines() if any(w in l for w in ("Estimated power", "Uid u0", "Wake", "CPU", "Fg", "Bg", "Screen", "Sensor", "Wifi"))][:20],
    "procstats_excerpt": [l for l in os.environ["PSTAT"].splitlines() if l.strip()][:15],
}, indent=2))
PY
    ;;

  idle)
    # Counted from the reading surface itself. gfxinfo only sees the window around it: it reports
    # one frame for a page turn that draws twenty.
    secs="${1:-30}"
    layer="$(adb shell dumpsys SurfaceFlinger --list | tr -d '\r' | grep 'SurfaceView.*app\.folio.*(BLAST)' | tail -1 || true)"
    if [[ -z "$layer" ]]; then
      echo '{"error": "no surface for app.folio: is it on screen?"}'
      exit 1
    fi
    adb shell "dumpsys SurfaceFlinger --latency-clear '$layer'"
    sleep "$secs"
    total="$(adb shell "dumpsys SurfaceFlinger --latency '$layer'" | tr -d '\r' | awk 'NF==3 && $2>0 {c++} END {print c+0}')"
    echo "{\"idle_seconds\": $secs, \"frames_drawn\": $total}"
    ;;

  crashes)
    adb logcat -b crash -d 2>/dev/null | tr -d '\r' | grep -E "app\.folio|libhwui|FATAL EXCEPTION|Fatal signal|SIGABRT|SIGSEGV" -C 3 || echo "no crashes"
    ;;

  *)
    echo "unknown command: $cmd" >&2
    exit 1
    ;;
esac
