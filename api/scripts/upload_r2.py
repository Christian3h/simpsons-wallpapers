import os
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

API_DIR = Path(__file__).resolve().parent.parent
ENH_DIR = Path.home() / "Downloads/scenic_simpsons_library/enhanced"
BUCKET = "simpsons-wallpapers-images"


def upload_one(path: Path) -> str:
    key = f"enhanced/{path.name}"
    env = {**os.environ, "CI": "true", "WRANGLER_SEND_METRICS": "false", "WRANGLER_HIDE_BANNER": "true"}
    cmd = [
        "npx", "wrangler", "r2", "object", "put",
        f"{BUCKET}/{key}",
        "--file", str(path),
        "--content-type", "image/webp",
        "--remote",
    ]
    proc = subprocess.run(cmd, cwd=API_DIR, env=env, capture_output=True, text=True)
    if proc.returncode != 0:
        raise RuntimeError(f"{key}: {proc.stderr[-300:]}")
    return key


def main():
    files = sorted(ENH_DIR.glob("*.webp"))
    print(f"Uploading {len(files)} WebPs to R2 bucket '{BUCKET}'...", flush=True)
    t0 = time.perf_counter()
    done = 0
    errors = 0
    with ThreadPoolExecutor(max_workers=8) as ex:
        futs = [ex.submit(upload_one, p) for p in files]
        for f in as_completed(futs):
            try:
                f.result()
                done += 1
                if done % 100 == 0 or done == len(files):
                    print(f"  {done}/{len(files)} uploaded ({time.perf_counter() - t0:.1f}s)", flush=True)
            except Exception as e:
                errors += 1
                print(f"  ERROR: {e}", flush=True)
    print(f"Finished: {done} ok, {errors} errors in {time.perf_counter() - t0:.1f}s")


if __name__ == "__main__":
    main()
