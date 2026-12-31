import json
from pathlib import Path

MANIFEST = Path.home() / "Downloads/scenic_simpsons_library/manifest.json"
OUT = Path(__file__).resolve().parent.parent / "seed.sql"

data = json.loads(MANIFEST.read_text())
lines = []
for item in data["items"]:
    if item["category"] == "vertical_excluded" or not item.get("enhanced_file"):
        continue
    wid = item["id"].replace("'", "''")
    r2_key = item["enhanced_file"].replace("'", "''")
    cat = item["category"]
    lines.append(
        f"INSERT OR IGNORE INTO wallpapers (id, r2_key, category, orig_w, orig_h, enh_w, enh_h, aspect) "
        f"VALUES ('{wid}', '{r2_key}', '{cat}', {item['orig_w']}, {item['orig_h']}, {item['enh_w']}, {item['enh_h']}, {item['aspect']});"
    )

OUT.write_text("\n".join(lines) + "\n")
print(f"Wrote {len(lines)} SQL rows to {OUT}")
