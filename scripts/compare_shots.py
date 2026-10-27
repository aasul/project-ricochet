#!/usr/bin/env python3
"""Compare two directories of deterministic benchmark screenshots (MAE, RMSE, PSNR, SSIM-like)."""
import os
import sys
import json
import math
import numpy as np
from PIL import Image


def compare_pair(path_a: str, path_b: str, diff_out: str | None = None) -> dict:
    a = np.asarray(Image.open(path_a).convert("RGB"), dtype=np.float32)
    b = np.asarray(Image.open(path_b).convert("RGB"), dtype=np.float32)
    if a.shape != b.shape:
        return {"error": f"shape mismatch {a.shape} vs {b.shape}"}

    diff = np.abs(a - b)
    mae = float(np.mean(diff))
    mse = float(np.mean(diff * diff))
    rmse = math.sqrt(mse)
    psnr = 99.9 if mse < 1e-9 else 20.0 * math.log10(255.0 / rmse)
    pct_diff_gt_8 = float(np.mean(np.max(diff, axis=2) > 8.0) * 100.0)
    pct_diff_gt_24 = float(np.mean(np.max(diff, axis=2) > 24.0) * 100.0)

    # Structural luminance correlation (global SSIM approximation)
    ya = 0.299 * a[:, :, 0] + 0.587 * a[:, :, 1] + 0.114 * a[:, :, 2]
    yb = 0.299 * b[:, :, 0] + 0.587 * b[:, :, 1] + 0.114 * b[:, :, 2]
    mu_a, mu_b = float(ya.mean()), float(yb.mean())
    var_a, var_b = float(ya.var()), float(yb.var())
    cov = float(np.mean((ya - mu_a) * (yb - mu_b)))
    c1, c2 = (0.01 * 255) ** 2, (0.03 * 255) ** 2
    ssim = ((2 * mu_a * mu_b + c1) * (2 * cov + c2)) / (
        (mu_a**2 + mu_b**2 + c1) * (var_a + var_b + c2)
    )

    if diff_out:
        os.makedirs(os.path.dirname(diff_out), exist_ok=True)
        vis = np.clip(diff * 4.0, 0, 255).astype(np.uint8)
        Image.fromarray(vis).save(diff_out)

    return {
        "mae": round(mae, 3),
        "rmse": round(rmse, 3),
        "psnr_db": round(psnr, 2),
        "ssim": round(ssim, 4),
        "pct_px_gt_8": round(pct_diff_gt_8, 3),
        "pct_px_gt_24": round(pct_diff_gt_24, 3),
    }


def main():
    if len(sys.argv) < 3:
        print("Usage: compare_shots.py <baseline_dir> <candidate_dir> [diff_dir]")
        sys.exit(2)
    dir_a, dir_b = sys.argv[1], sys.argv[2]
    diff_dir = sys.argv[3] if len(sys.argv) > 3 else None

    files = sorted(f for f in os.listdir(dir_a) if f.endswith(".png"))
    results = {}
    for fname in files:
        pa = os.path.join(dir_a, fname)
        pb = os.path.join(dir_b, fname)
        if not os.path.exists(pb):
            results[fname] = {"error": "missing in candidate"}
            continue
        dout = os.path.join(diff_dir, fname) if diff_dir else None
        res = compare_pair(pa, pb, dout)
        results[fname] = res
        print(
            f"{fname:32s} | PSNR={res.get('psnr_db', 0):5.2f} dB | SSIM={res.get('ssim', 0):.4f} | "
            f"MAE={res.get('mae', 0):5.2f} | >8px={res.get('pct_px_gt_8', 0):5.2f}% | >24px={res.get('pct_px_gt_24', 0):5.2f}%"
        )

    if diff_dir:
        with open(os.path.join(diff_dir, "visual_diff.json"), "w") as f:
            json.dump(results, f, indent=2)


if __name__ == "__main__":
    main()
