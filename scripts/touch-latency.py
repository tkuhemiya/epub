#!/usr/bin/env python3
"""Touch to new page on a connected phone (DoD Q2: p95 <= 50 ms).

Needs a build with the trace in it, and a book open in Folio with nothing over the page:

    rune android run -p folio --release --features touch-trace --abi arm64-v8a
    scripts/touch-latency.py [--taps 60] [--swipes 20] [--json out.json]

Each sample is one tap in the forward or back zone, or one swipe. It runs from the timestamp Android
gave the finger's lift to the moment the display showed the frame that answered it, as the driver
reports it. That frame is the new page (`the_first_frame_of_a_turn_is_the_new_page`). The touch
panel's own scan, before Android sees the finger, is not in it.
"""
import argparse
import json
import re
import subprocess
import sys

TARGET_MS = 50.0


def adb(command, timeout=100):
    done = subprocess.run(["adb", "shell", command], capture_output=True, text=True, timeout=timeout)
    return done.stdout


def rounds(count, act):
    """One shell script: `count` gestures, unevenly spaced so they don't settle into step with the
    display."""
    lines = []
    for i in range(count):
        lines.append(act(i))
        lines.append(f"sleep 0.{300 + (i * 37) % 160:03}")
    return "; ".join(lines)


def percentile(values, p):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(round(p * (len(ordered) - 1))))]


def milliseconds(field, text):
    """A `Some(1.5ms)` from Rust's debug output."""
    hit = re.search(field + r": Some\((\d+(?:\.\d+)?)(s|ms|µs|ns)\)", text)
    return float(hit.group(1)) * {"s": 1e3, "ms": 1, "µs": 1e-3, "ns": 1e-6}[hit.group(2)] if hit else None


def measure(name, count, act):
    adb("logcat -c")
    log = adb(f"{rounds(count, act)}; sleep 0.5; logcat -d -v epoch | grep folio-touch")
    # One gesture is a burst of touch frames. Its last one answers the lift.
    gestures, last = [], 0.0
    shown = {}
    for line in log.splitlines():
        at = float(line.split()[0])
        seq = int(re.search(r"seq: (\d+)", line).group(1))
        if "folio-touch encoded" in line:
            if at - last > 0.2:
                gestures.append(seq)
            gestures[-1], last = seq, at
        elif "status: Presented" in line:
            shown[seq] = milliseconds("latest_event_to_present", line)
    took = [shown[seq] for seq in gestures if shown.get(seq)]
    if not took:
        sys.exit(f"{name}: nothing measured in {len(log.splitlines())} log lines. "
                 "Is this a touch-trace build with a book open?")
    result = {
        "gestures": count, "seen": len(gestures), "samples": len(took),
        "p50_ms": round(percentile(took, 0.5), 1), "p95_ms": round(percentile(took, 0.95), 1),
        "max_ms": round(max(took), 1),
    }
    print(f"{name:7} {result}")
    return result, took


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--taps", type=int, default=60)
    args.add_argument("--swipes", type=int, default=20)
    args.add_argument("--json")
    opts = args.parse_args()
    width, height = map(int, re.findall(r"(\d+)x(\d+)", adb("wm size"))[-1])
    right, left, middle = width * 5 // 6, width // 10, height // 2
    # Longer than 50 ms, or the accidental-touch guard drops it.
    def tap(i):
        x = right if (i // 10) % 3 != 2 else left
        return f"input swipe {x} {middle} {x} {middle} 80"

    def swipe(i):
        a, b = (width * 3 // 4, width // 4) if i % 2 == 0 else (width // 4, width * 3 // 4)
        return f"input swipe {a} {middle} {b} {middle} 120"

    report = {}
    everything = []
    for name, count, act in (("taps", opts.taps, tap), ("swipes", opts.swipes, swipe)):
        if count:
            report[name], took = measure(name, count, act)
            everything += took
    report["all"] = {"samples": len(everything), "p95_ms": round(percentile(everything, 0.95), 1)}
    print(f"p95 of all {len(everything)}: {report['all']['p95_ms']} ms (target {TARGET_MS:.0f})")
    if opts.json:
        with open(opts.json, "w", encoding="utf-8") as out:
            json.dump(report, out, indent=2)
    sys.exit(0 if report["all"]["p95_ms"] <= TARGET_MS else 1)


main()
