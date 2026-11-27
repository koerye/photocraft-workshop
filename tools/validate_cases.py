"""Read-only validator for PhotoCraft's permanent Case Library (`cases/`).

Checks:
  (a) Every case directory under `cases/` matches `cases/index.json` (no orphans or missing dirs).
  (b) `next_case_number > max(number)` and `root_dir` is a portable relative path.
  (c) Every referenced file/directory path in `cases/index.json` and each `case_meta.json` exists on disk.
  (d) Every `metrics.svg_skins` count matches `svg_kit/skins/*.svg` on disk when present, with no
      contradictory `craftsvg_skins` duplicate field.
  (e) `cases/README.md` main Markdown table has consistent 7-column pipe formatting, no blank line
      splitting the table, no misplaced table rows outside the main table, non-decreasing case
      numbering covering every indexed case, and all links resolve on disk.

Exits 0 on pass, 1 on any error. Never writes or modifies files.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any, List, Set, Tuple
from urllib.parse import unquote

FILE_EXTS = (
    ".json",
    ".png",
    ".jpg",
    ".jpeg",
    ".webp",
    ".psd",
    ".svg",
    ".md",
    ".ttf",
    ".otf",
    ".txt",
)

IGNORED_DIRS = {"__pycache__", ".git", ".pytest_cache"}

SINGLE_PATH_KEYS = (
    "dir",
    "meta",
    "case_meta",
    "reference",
    "primary_preview",
    "base_color",
    "layered_psd",
    "godot_pack",
)

LIST_PATH_KEYS = (
    "verification_sheets",
    "editable_sources",
    "engine_packs",
    "layered_psds",
    "psd_files",
)


def _load_json(path: Path) -> Any:
    return json.loads(path.read_text(encoding="utf-8-sig"))


def _resolve_meta_path(case_dir: Path, repo_root: Path, raw: str) -> Path | None:
    cand_rel = case_dir / raw
    if cand_rel.exists():
        return cand_rel
    cand_root = repo_root / raw
    if cand_root.exists():
        return cand_root
    cand_abs = Path(raw)
    if cand_abs.is_absolute() and cand_abs.exists():
        return cand_abs
    return None


def _looks_like_path(val: str) -> bool:
    if not val or val.startswith(("http://", "https://")):
        return False
    low = val.lower()
    if any(low.endswith(ext) for ext in FILE_EXTS):
        return True
    if val.endswith("/") and " " not in val:
        return True
    return False


def _validate_case_meta_paths(
    case_id: str,
    case_dir: Path,
    repo_root: Path,
    meta_obj: Any,
    errors: List[str],
) -> int:
    checked = 0

    def walk(key_path: str, val: Any) -> None:
        nonlocal checked
        if isinstance(val, str):
            if _looks_like_path(val):
                # Skip prose sentences that merely mention a filename
                if " " in val and _resolve_meta_path(case_dir, repo_root, val) is None:
                    return
                checked += 1
                if _resolve_meta_path(case_dir, repo_root, val) is None:
                    errors.append(
                        f"[{case_id}] case_meta.json broken path at `{key_path}`: {val!r}"
                    )
        elif isinstance(val, list):
            for idx, item in enumerate(val):
                walk(f"{key_path}[{idx}]", item)
        elif isinstance(val, dict):
            for k, v in val.items():
                walk(f"{key_path}.{k}", v)

    walk("case_meta", meta_obj)
    return checked


def _split_md_row(line: str) -> List[str]:
    stripped = line.strip()
    if stripped.startswith("|"):
        stripped = stripped[1:]
    if stripped.endswith("|"):
        stripped = stripped[:-1]
    return [cell.strip() for cell in stripped.split("|")]


def _resolve_md_link(href: str, readme_dir: Path, repo_root: Path) -> Path | None:
    href = href.strip()
    if not href or href.startswith(("http://", "https://", "#")):
        return None
    if href.lower().startswith("file:///"):
        raw = unquote(href[len("file:///"):])
        p = Path(raw)
        if p.exists():
            return p
        # Fallback: map trailing `cases/...` or `outputs/...` under repo_root for portability
        m = re.search(r"(?:^|/)(cases|outputs)/(.+)$", raw.replace("\\", "/"), re.IGNORECASE)
        if m:
            cand = repo_root / m.group(1) / m.group(2)
            if cand.exists():
                return cand
        return p
    raw = unquote(href)
    cand = (readme_dir / raw).resolve()
    if cand.exists():
        return cand
    cand_root = (repo_root / raw).resolve()
    if cand_root.exists():
        return cand_root
    return cand


def _validate_readme(
    readme_path: Path,
    repo_root: Path,
    expected_cases: List[Tuple[int, str]],
    errors: List[str],
) -> int:
    if not readme_path.is_file():
        errors.append(f"Missing cases/README.md at {readme_path}")
        return 0

    lines = readme_path.read_text(encoding="utf-8-sig").splitlines()
    table_header_idx: int | None = None
    for idx, line in enumerate(lines):
        if line.strip().startswith("|") and "编号" in line and "类型" in line:
            table_header_idx = idx
            break

    if table_header_idx is None:
        errors.append("cases/README.md: could not locate main Markdown table header (`| 编号 | ...`)")
        return 0

    header_cols = len(_split_md_row(lines[table_header_idx]))
    if header_cols != 7:
        errors.append(
            f"cases/README.md:L{table_header_idx + 1}: expected 7 table columns, found {header_cols}"
        )

    if table_header_idx + 1 >= len(lines) or not lines[table_header_idx + 1].strip().startswith("|---"):
        errors.append(f"cases/README.md:L{table_header_idx + 2}: missing Markdown separator row")
        return 0

    row_start = table_header_idx + 2
    row_end = row_start
    table_rows: List[Tuple[int, str]] = []
    while row_end < len(lines) and lines[row_end].strip().startswith("|"):
        table_rows.append((row_end + 1, lines[row_end]))
        row_end += 1

    # Detect any misplaced pipe-table rows anywhere outside [table_header_idx, row_end)
    for idx, line in enumerate(lines):
        if table_header_idx <= idx < row_end:
            continue
        if line.strip().startswith("|"):
            errors.append(
                f"cases/README.md:L{idx + 1}: misplaced table row outside main table (possible blank-line split or stray row): {line.strip()[:90]}"
            )

    seen_numbers: List[int] = []
    found_case_ids: Set[str] = set()
    links_checked = 0
    link_re = re.compile(r"\[[^\]]+\]\(([^)]+)\)")

    for lineno, row in table_rows:
        cells = _split_md_row(row)
        if len(cells) != header_cols:
            errors.append(
                f"cases/README.md:L{lineno}: column count mismatch (expected {header_cols}, got {len(cells)})"
            )
            continue

        num_match = re.search(r"(\d+)", cells[0])
        if not num_match:
            errors.append(f"cases/README.md:L{lineno}: first column missing numeric case id: {cells[0]!r}")
        else:
            num = int(num_match.group(1))
            if seen_numbers and num < seen_numbers[-1]:
                errors.append(
                    f"cases/README.md:L{lineno}: table row number {num:03d} out of order after {seen_numbers[-1]:03d}"
                )
            seen_numbers.append(num)

        for cid_match in re.finditer(r"cases/([0-9]{3}_[a-zA-Z0-9_]+)/", row):
            found_case_ids.add(cid_match.group(1))

        for m in link_re.finditer(row):
            href = m.group(1)
            resolved = _resolve_md_link(href, readme_path.parent, repo_root)
            if resolved is not None:
                links_checked += 1
                if not resolved.exists():
                    errors.append(
                        f"cases/README.md:L{lineno}: broken link {href!r} -> {resolved}"
                    )

    expected_ids = {cid for _, cid in expected_cases}
    missing_in_readme = sorted(expected_ids - found_case_ids)
    extra_in_readme = sorted(found_case_ids - expected_ids)
    if missing_in_readme:
        errors.append(f"cases/README.md: indexed cases missing from main table: {missing_in_readme}")
    if extra_in_readme:
        errors.append(f"cases/README.md: table references unindexed cases: {extra_in_readme}")
    if len(table_rows) != len(expected_cases):
        errors.append(
            f"cases/README.md: main table has {len(table_rows)} rows, expected {len(expected_cases)} indexed cases"
        )

    return links_checked


def validate_cases(repo_root: Path) -> Tuple[List[str], dict[str, int]]:
    errors: List[str] = []
    stats = {
        "disk_dirs": 0,
        "indexed_cases": 0,
        "index_paths_checked": 0,
        "meta_paths_checked": 0,
        "skin_counts_checked": 0,
        "readme_links_checked": 0,
    }

    cases_dir = repo_root / "cases"
    index_path = cases_dir / "index.json"
    readme_path = cases_dir / "README.md"

    if not cases_dir.is_dir():
        return [f"Missing cases directory: {cases_dir}"], stats
    if not index_path.is_file():
        return [f"Missing cases/index.json: {index_path}"], stats

    try:
        index_data = _load_json(index_path)
    except Exception as exc:
        return [f"Failed to parse cases/index.json: {exc}"], stats

    # Check top-level root_dir portability
    root_dir_val = index_data.get("root_dir", "")
    if not isinstance(root_dir_val, str) or not root_dir_val or Path(root_dir_val).is_absolute() or ":" in root_dir_val:
        errors.append(
            f"cases/index.json: `root_dir` must be a portable relative path (e.g. 'cases'), got {root_dir_val!r}"
        )

    # (a) Directory coverage check
    disk_dirs = sorted(
        p.name for p in cases_dir.iterdir() if p.is_dir() and p.name not in IGNORED_DIRS
    )
    stats["disk_dirs"] = len(disk_dirs)

    cases_list = index_data.get("cases")
    if not isinstance(cases_list, list) or not cases_list:
        errors.append("cases/index.json: `cases` must be a non-empty list")
        return errors, stats

    stats["indexed_cases"] = len(cases_list)
    indexed_dir_names: Set[str] = set()
    seen_ids: Set[str] = set()
    case_numbers: List[int] = []
    expected_cases: List[Tuple[int, str]] = []

    for i, entry in enumerate(cases_list):
        cid = entry.get("id")
        num = entry.get("number")
        cdir_rel = entry.get("dir")
        if not isinstance(cid, str) or not cid:
            errors.append(f"cases/index.json: cases[{i}] missing string `id`")
            continue
        if cid in seen_ids:
            errors.append(f"cases/index.json: duplicate case id `{cid}`")
        seen_ids.add(cid)

        if not isinstance(num, int):
            errors.append(f"[{cid}] missing integer `number`")
        else:
            case_numbers.append(num)
            expected_cases.append((num, cid))

        if not isinstance(cdir_rel, str) or not cdir_rel:
            errors.append(f"[{cid}] missing `dir`")
            continue
        cdir = repo_root / cdir_rel
        indexed_dir_names.add(cdir.name)
        if not cdir.is_dir():
            errors.append(f"[{cid}] `dir` does not exist on disk: {cdir_rel}")
            continue

        # Normalized schema check: require `meta`
        if "meta" not in entry:
            errors.append(f"[{cid}] missing normalized `meta` field in cases/index.json")

        # (c) Check every referenced path in index.json entry
        for key in SINGLE_PATH_KEYS:
            val = entry.get(key)
            if isinstance(val, str) and val:
                stats["index_paths_checked"] += 1
                if not (repo_root / val).exists():
                    errors.append(f"[{cid}] index.json `{key}` path not found on disk: {val}")
        for key in LIST_PATH_KEYS:
            vals = entry.get(key)
            if isinstance(vals, list):
                for j, item in enumerate(vals):
                    if isinstance(item, str) and item:
                        stats["index_paths_checked"] += 1
                        if not (repo_root / item).exists():
                            errors.append(
                                f"[{cid}] index.json `{key}[{j}]` path not found on disk: {item}"
                            )

        # (c) Validate case_meta.json parse & referenced paths
        meta_rel = entry.get("meta") or entry.get("case_meta") or f"{cdir_rel}/case_meta.json"
        meta_path = repo_root / meta_rel
        if not meta_path.is_file():
            errors.append(f"[{cid}] missing case_meta.json at {meta_rel}")
        else:
            try:
                meta_obj = _load_json(meta_path)
                stats["meta_paths_checked"] += _validate_case_meta_paths(
                    cid, cdir, repo_root, meta_obj, errors
                )
            except Exception as exc:
                errors.append(f"[{cid}] invalid JSON in {meta_rel}: {exc}")

        # (d) Verify svg_skins metric matches svg_kit/skins/*.svg on disk when present
        metrics = entry.get("metrics") or {}
        if isinstance(metrics, dict):
            if "svg_skins" in metrics and "craftsvg_skins" in metrics:
                errors.append(
                    f"[{cid}] metrics has contradictory duplicate keys `svg_skins` and `craftsvg_skins`"
                )
            if "svg_skins" in metrics:
                skins_dir = cdir / "svg_kit" / "skins"
                disk_skins = len(list(skins_dir.glob("*.svg"))) if skins_dir.is_dir() else 0
                stats["skin_counts_checked"] += 1
                if metrics["svg_skins"] != disk_skins:
                    errors.append(
                        f"[{cid}] metrics.svg_skins={metrics['svg_skins']} != disk svg_kit/skins/*.svg ({disk_skins})"
                    )

    # Check orphan or missing directories under cases/
    disk_set = set(disk_dirs)
    orphans = sorted(disk_set - indexed_dir_names)
    missing_dirs = sorted(indexed_dir_names - disk_set)
    if orphans:
        errors.append(f"Unindexed orphan directories in cases/: {orphans}")
    if missing_dirs:
        errors.append(f"Indexed directories missing from cases/: {missing_dirs}")

    # (b) next_case_number > max(number)
    next_num = index_data.get("next_case_number")
    max_num = max(case_numbers) if case_numbers else 0
    if not isinstance(next_num, int) or next_num <= max_num:
        errors.append(
            f"cases/index.json: next_case_number ({next_num!r}) must be > max(case number) ({max_num})"
        )

    # Also validate historical_baseline_cases paths if present
    for h in index_data.get("historical_baseline_cases", []):
        if isinstance(h, dict):
            hid = h.get("id", "<baseline>")
            for key in ("dir", "primary_preview"):
                val = h.get(key)
                if isinstance(val, str) and val:
                    stats["index_paths_checked"] += 1
                    if not (repo_root / val).exists():
                        errors.append(f"[{hid}] historical_baseline_cases `{key}` not found: {val}")

    # (e) Validate cases/README.md table integrity & links
    stats["readme_links_checked"] = _validate_readme(
        readme_path, repo_root, expected_cases, errors
    )

    return errors, stats


def main(argv: List[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Read-only validator for PhotoCraft cases/ library metadata and README."
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="PhotoCraft workspace root directory (default: repo root)",
    )
    args = parser.parse_args(argv)
    errors, stats = validate_cases(args.root.resolve())

    print(
        f"PhotoCraft Case Library Validation ({args.root.resolve()})\n"
        f"  Disk case directories : {stats['disk_dirs']}\n"
        f"  Indexed cases         : {stats['indexed_cases']}\n"
        f"  index.json paths      : {stats['index_paths_checked']} verified\n"
        f"  case_meta.json paths  : {stats['meta_paths_checked']} verified\n"
        f"  svg_skins disk checks : {stats['skin_counts_checked']} verified\n"
        f"  README.md table links : {stats['readme_links_checked']} verified"
    )

    if errors:
        print(f"\nFAILED with {len(errors)} error(s):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print("\nPASS: 0 errors.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
