#!/usr/bin/env python3
"""Compare two benchmark JSON reports produced by `--bench`."""
import json
import sys


def load(path: str) -> dict:
    with open(path) as f:
        return json.load(f)


def fmt_delta(base: float, cur: float, lower_is_better: bool = True) -> str:
    if abs(base) < 1e-6:
        return "   n/a"
    pct = (cur - base) / base * 100.0
    sign = "+" if pct >= 0 else ""
    return f"{sign}{pct:5.1f}%"


def main():
    if len(sys.argv) < 3:
        print("Usage: compare_bench.py <baseline.json> <candidate.json>")
        sys.exit(2)
    b = load(sys.argv[1])
    c = load(sys.argv[2])

    print(
        f"Startup: {b['startup_to_main_menu_ms']:.1f}ms -> {c['startup_to_main_menu_ms']:.1f}ms "
        f"({fmt_delta(b['startup_to_main_menu_ms'], c['startup_to_main_menu_ms'])})"
    )
    print(
        f"Peak HWM RAM: {b['peak_hwm_mb']:.1f}MB -> {c['peak_hwm_mb']:.1f}MB "
        f"({fmt_delta(b['peak_hwm_mb'], c['peak_hwm_mb'])}) | "
        f"Final VRAM: {b['final_vram_mb']:.1f}MB -> {c['final_vram_mb']:.1f}MB"
    )
    print()
    hdr = (
        f"{'Scenario':26s} | {'FPS (B -> C)':18s} | {'Med ms':16s} | {'P99 ms':16s} | "
        f"{'1%Low FPS':16s} | {'CPU ms':14s} | {'GPU ms':14s} | {'VisMesh':13s} | {'Allocs/f':14s}"
    )
    print(hdr)
    print("-" * len(hdr))

    cmap = {s["id"]: s for s in c["scenarios"]}
    for bs in b["scenarios"]:
        cs = cmap.get(bs["id"])
        if not cs:
            continue
        print(
            f"{bs['id']:26s} | "
            f"{bs['avg_fps']:5.0f}->{cs['avg_fps']:5.0f} ({fmt_delta(bs['avg_fps'], cs['avg_fps'], False):>6s}) | "
            f"{bs['median_frame_ms']:4.2f}->{cs['median_frame_ms']:4.2f} ({fmt_delta(bs['median_frame_ms'], cs['median_frame_ms']):>6s}) | "
            f"{bs['p99_frame_ms']:4.2f}->{cs['p99_frame_ms']:4.2f} ({fmt_delta(bs['p99_frame_ms'], cs['p99_frame_ms']):>6s}) | "
            f"{bs['low_1pct_fps']:5.0f}->{cs['low_1pct_fps']:5.0f} ({fmt_delta(bs['low_1pct_fps'], cs['low_1pct_fps'], False):>6s}) | "
            f"{bs['mean_cpu_main_ms']:4.2f}->{cs['mean_cpu_main_ms']:4.2f} | "
            f"{bs['mean_gpu_ms']:4.2f}->{cs['mean_gpu_ms']:4.2f} | "
            f"{bs['render_stats']['mean_visible_meshes']:4.0f}->{cs['render_stats']['mean_visible_meshes']:4.0f} | "
            f"{bs['memory']['mean_allocs_per_frame']:6.0f}->{cs['memory']['mean_allocs_per_frame']:6.0f}"
        )


if __name__ == "__main__":
    main()
