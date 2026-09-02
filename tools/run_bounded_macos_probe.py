#!/usr/bin/env python3
"""Launch WakFocus under a short resource watchdog, then stop it."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import time

APP = Path("/Applications/WakFocus.app")
EXECUTABLE = APP / "Contents/MacOS/WakFocus"
SAMPLE_INTERVAL_SECONDS = 0.5
MAX_WAKFOCUS_CPU = 80.0
MAX_WAKFOCUS_RSS_KB = 512 * 1024
MAX_WINDOWSERVER_CPU = 150.0
MAX_SCHEDULER_DELAY_SECONDS = 2.0
SUSTAINED_SAMPLES = 2
RELAUNCH_GRACE_SECONDS = 3.0


def matching_wakfocus_pids() -> list[int]:
    result = subprocess.run(
        ["pgrep", "-x", "WakFocus"], capture_output=True, text=True, check=False
    )
    matching: list[int] = []
    for value in result.stdout.split():
        pid = int(value)
        command = subprocess.run(
            ["ps", "-p", str(pid), "-o", "command="],
            capture_output=True,
            text=True,
            check=False,
        ).stdout.strip()
        if command == str(EXECUTABLE):
            matching.append(pid)
    return matching


def select_active_pid(previous_pid: int, current_pids: list[int]) -> int | None:
    if previous_pid in current_pids:
        return previous_pid
    if not current_pids:
        return None
    if len(current_pids) == 1:
        return current_pids[0]
    raise RuntimeError(f"multiple WakFocus replacement processes: {current_pids}")


def process_sample(pid: int) -> tuple[float, int] | None:
    result = subprocess.run(
        ["ps", "-p", str(pid), "-o", "%cpu=,rss="],
        capture_output=True,
        text=True,
        check=False,
    )
    values = result.stdout.split()
    if len(values) != 2:
        return None
    return float(values[0]), int(values[1])


def windowserver_cpu() -> float:
    result = subprocess.run(
        ["ps", "-Ao", "%cpu=,comm="], capture_output=True, text=True, check=False
    )
    for line in result.stdout.splitlines():
        try:
            cpu, command = line.strip().split(None, 1)
        except ValueError:
            continue
        if command.endswith("/WindowServer"):
            return float(cpu)
    return 0.0


def stop_pids(pids: list[int]) -> None:
    for pid in pids:
        try:
            os.kill(pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline and any(
        process_sample(pid) is not None for pid in pids
    ):
        time.sleep(0.1)
    for pid in pids:
        if process_sample(pid) is not None:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--duration", type=float, default=20.0)
    args = parser.parse_args()

    if not EXECUTABLE.is_file():
        raise SystemExit(f"Missing installed executable: {EXECUTABLE}")
    existing = matching_wakfocus_pids()
    if existing:
        raise SystemExit(f"WakFocus is already running: {existing}")

    subprocess.run(["open", "-n", str(APP)], check=True)
    deadline = time.monotonic() + 5.0
    pids: list[int] = []
    while time.monotonic() < deadline and not pids:
        pids = matching_wakfocus_pids()
        time.sleep(0.1)
    if not pids:
        raise SystemExit("Installed WakFocus did not launch")

    started = time.monotonic()
    expected_sample = started
    tracked_pid = pids[0]
    missing_since: float | None = None
    pid_transitions: list[dict[str, int | float]] = []
    samples: list[dict[str, float | int]] = []
    consecutive_breaches = 0
    watchdog_reason: str | None = None

    try:
        while time.monotonic() - started < args.duration:
            now = time.monotonic()
            scheduler_delay = max(0.0, now - expected_sample)
            try:
                active_pid = select_active_pid(tracked_pid, matching_wakfocus_pids())
            except RuntimeError as error:
                watchdog_reason = str(error)
                break
            if active_pid is None:
                missing_since = missing_since or now
                if now - missing_since >= RELAUNCH_GRACE_SECONDS:
                    watchdog_reason = "WakFocus exited during probe"
                    break
                expected_sample = now + SAMPLE_INTERVAL_SECONDS
                time.sleep(SAMPLE_INTERVAL_SECONDS)
                continue
            if active_pid != tracked_pid:
                pid_transitions.append(
                    {
                        "elapsed_seconds": round(now - started, 2),
                        "from_pid": tracked_pid,
                        "to_pid": active_pid,
                    }
                )
                tracked_pid = active_pid
            missing_since = None

            process_values = process_sample(tracked_pid)
            if process_values is None:
                expected_sample = now + SAMPLE_INTERVAL_SECONDS
                time.sleep(SAMPLE_INTERVAL_SECONDS)
                continue
            app_cpu, app_rss = process_values
            compositor_cpu = windowserver_cpu()
            samples.append(
                {
                    "elapsed_seconds": round(now - started, 2),
                    "wakfocus_cpu_percent": app_cpu,
                    "wakfocus_rss_kb": app_rss,
                    "windowserver_cpu_percent": compositor_cpu,
                    "scheduler_delay_seconds": round(scheduler_delay, 3),
                }
            )

            breached = (
                app_cpu > MAX_WAKFOCUS_CPU
                or app_rss > MAX_WAKFOCUS_RSS_KB
                or compositor_cpu > MAX_WINDOWSERVER_CPU
                or scheduler_delay > MAX_SCHEDULER_DELAY_SECONDS
            )
            consecutive_breaches = consecutive_breaches + 1 if breached else 0
            if consecutive_breaches >= SUSTAINED_SAMPLES:
                watchdog_reason = "resource threshold exceeded"
                break

            expected_sample = now + SAMPLE_INTERVAL_SECONDS
            time.sleep(SAMPLE_INTERVAL_SECONDS)
    finally:
        stop_targets = sorted({*pids, tracked_pid, *matching_wakfocus_pids()})
        stop_pids(stop_targets)
        replacements = matching_wakfocus_pids()
        if replacements:
            stop_pids(replacements)

    report = {
        "app": str(APP),
        "duration_requested_seconds": args.duration,
        "pid_transitions": pid_transitions,
        "samples": samples,
        "watchdog_fired": watchdog_reason is not None,
        "watchdog_reason": watchdog_reason,
        "max_wakfocus_cpu_percent": max(
            (sample["wakfocus_cpu_percent"] for sample in samples), default=0.0
        ),
        "max_wakfocus_rss_kb": max(
            (sample["wakfocus_rss_kb"] for sample in samples), default=0
        ),
        "max_windowserver_cpu_percent": max(
            (sample["windowserver_cpu_percent"] for sample in samples), default=0.0
        ),
    }
    print(json.dumps(report, indent=2))
    return 1 if watchdog_reason is not None else 0


if __name__ == "__main__":
    raise SystemExit(main())
