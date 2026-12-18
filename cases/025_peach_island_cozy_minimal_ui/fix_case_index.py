import json

idx_p = r"E:\YYeGame\Github\PhotoCraft\cases\index.json"
idx = json.load(open(idx_p, encoding="utf-8"))
idx["next_case_number"] = 26
with open(idx_p, "w", encoding="utf-8") as f:
    json.dump(idx, f, ensure_ascii=False, indent=2)

rm_p = r"E:\YYeGame\Github\PhotoCraft\cases\README.md"
lines = open(rm_p, encoding="utf-8").read().splitlines()
tag25 = "| `025` |"
tag24 = "| `024` |"
row025 = [l for l in lines if l.startswith(tag25)][0]
lines = [l for l in lines if not l.startswith(tag25)]
out = []
inserted = False
for l in lines:
    out.append(l)
    if l.startswith(tag24) and not inserted:
        out.append(row025)
        inserted = True
with open(rm_p, "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(out) + "\n")
print("Updated index.json (next_case_number=26) and README.md inserted=", inserted)
