#!/usr/bin/env python3
"""
Pure-Python TrueType (`glyf`) -> SVG `<path>` vector text outline renderer.

Renders any UTF-8 string directly from `MaoKenZhuYuanTi.ttf` into crisp,
zero-dependency SVG `<path>` elements with optional multi-pass storybook stroke
outlines (描边) and drop shadows. Works identically in `craft-studio.exe`,
already-running `photocraft.exe` (even when Windows fontdb was cached earlier),
and every browser/renderer with zero fallback to YaHei or KaiTi.
"""

from __future__ import annotations

import struct
from pathlib import Path
from typing import Dict, List, Tuple


class TrueTypeSvgFont:
    def __init__(self, ttf_path: Path | str) -> None:
        self.data = Path(ttf_path).read_bytes()
        self.tables: Dict[str, Tuple[int, int]] = {}
        sfnt, ntables = struct.unpack_from(">IH", self.data, 0)
        if sfnt != 0x00010000:
            raise ValueError(f"Unsupported SFNT header {sfnt:#x}; expected TrueType glyf.")
        for i in range(ntables):
            off = 12 + i * 16
            tag = self.data[off : off + 4].decode("latin1")
            _, tbl_off, tbl_len = struct.unpack_from(">III", self.data, off + 4)
            self.tables[tag] = (tbl_off, tbl_len)

        # head
        head_off = self.tables["head"][0]
        self.units_per_em = struct.unpack_from(">H", self.data, head_off + 18)[0]
        self.index_to_loc_fmt = struct.unpack_from(">h", self.data, head_off + 50)[0]

        # hhea
        hhea_off = self.tables["hhea"][0]
        self.ascent, self.descent, self.line_gap = struct.unpack_from(">hhh", self.data, hhea_off + 4)
        self.num_hmetrics = struct.unpack_from(">H", self.data, hhea_off + 34)[0]

        # maxp
        maxp_off = self.tables["maxp"][0]
        self.num_glyphs = struct.unpack_from(">H", self.data, maxp_off + 4)[0]

        # hmtx
        hmtx_off = self.tables["hmtx"][0]
        self.advances: List[int] = []
        last_adv = 0
        for g in range(self.num_glyphs):
            if g < self.num_hmetrics:
                adv = struct.unpack_from(">H", self.data, hmtx_off + g * 4)[0]
                last_adv = adv
            self.advances.append(last_adv)

        # loca
        loca_off = self.tables["loca"][0]
        self.loca: List[int] = []
        if self.index_to_loc_fmt == 0:
            for g in range(self.num_glyphs + 1):
                self.loca.append(struct.unpack_from(">H", self.data, loca_off + g * 2)[0] * 2)
        else:
            for g in range(self.num_glyphs + 1):
                self.loca.append(struct.unpack_from(">I", self.data, loca_off + g * 4)[0])

        self.glyf_off = self.tables["glyf"][0]
        self.cmap: Dict[int, int] = self._parse_cmap()
        self._contour_cache: Dict[int, List[List[Tuple[float, float, bool]]]] = {}

    def _parse_cmap(self) -> Dict[int, int]:
        cmap_off = self.tables["cmap"][0]
        _, nsub = struct.unpack_from(">HH", self.data, cmap_off)
        subtables: List[Tuple[int, int, int]] = []
        for i in range(nsub):
            pid, eid, sub_off = struct.unpack_from(">HHI", self.data, cmap_off + 4 + i * 8)
            subtables.append((pid, eid, cmap_off + sub_off))

        # Prefer format 12 (full Unicode), then format 4 (BMP)
        mapping: Dict[int, int] = {}
        for want_fmt in (4, 12):
            for pid, eid, off in subtables:
                if (pid, eid) not in ((3, 10), (0, 4), (3, 1), (0, 3)):
                    continue
                fmt = struct.unpack_from(">H", self.data, off)[0]
                if fmt != want_fmt:
                    continue
                if fmt == 4:
                    seg_count = struct.unpack_from(">H", self.data, off + 6)[0] // 2
                    end_off = off + 14
                    start_off = end_off + seg_count * 2 + 2
                    delta_off = start_off + seg_count * 2
                    ro_off = delta_off + seg_count * 2
                    for s in range(seg_count):
                        end_c = struct.unpack_from(">H", self.data, end_off + s * 2)[0]
                        start_c = struct.unpack_from(">H", self.data, start_off + s * 2)[0]
                        delta = struct.unpack_from(">h", self.data, delta_off + s * 2)[0]
                        ro = struct.unpack_from(">H", self.data, ro_off + s * 2)[0]
                        if start_c == 0xFFFF:
                            break
                        for cp in range(start_c, end_c + 1):
                            if ro == 0:
                                gid = (cp + delta) & 0xFFFF
                            else:
                                idx_addr = (ro_off + s * 2) + ro + (cp - start_c) * 2
                                gid = struct.unpack_from(">H", self.data, idx_addr)[0]
                                if gid != 0:
                                    gid = (gid + delta) & 0xFFFF
                            if gid != 0:
                                mapping[cp] = gid
                elif fmt == 12:
                    ngroups = struct.unpack_from(">I", self.data, off + 12)[0]
                    for g in range(ngroups):
                        s_cp, e_cp, s_gid = struct.unpack_from(">III", self.data, off + 16 + g * 12)
                        for cp in range(s_cp, e_cp + 1):
                            mapping[cp] = s_gid + (cp - s_cp)
        return mapping

    def has_char(self, ch: str) -> bool:
        return ord(ch) in self.cmap

    def _glyph_contours(self, gid: int) -> List[List[Tuple[float, float, bool]]]:
        if gid in self._contour_cache:
            return self._contour_cache[gid]
        if gid < 0 or gid >= self.num_glyphs:
            return []
        g_start = self.loca[gid]
        g_end = self.loca[gid + 1]
        if g_start == g_end:
            self._contour_cache[gid] = []
            return []

        off = self.glyf_off + g_start
        n_contours = struct.unpack_from(">h", self.data, off)[0]
        contours: List[List[Tuple[float, float, bool]]] = []

        if n_contours >= 0:
            pos = off + 10
            end_pts = [struct.unpack_from(">H", self.data, pos + i * 2)[0] for i in range(n_contours)]
            pos += n_contours * 2
            instr_len = struct.unpack_from(">H", self.data, pos)[0]
            pos += 2 + instr_len
            n_pts = (end_pts[-1] + 1) if end_pts else 0

            flags: List[int] = []
            while len(flags) < n_pts:
                f = self.data[pos]
                pos += 1
                flags.append(f)
                if f & 0x08:
                    rep = self.data[pos]
                    pos += 1
                    flags.extend([f] * rep)

            xs: List[int] = []
            x = 0
            for f in flags:
                if f & 0x02:
                    dx = self.data[pos]
                    pos += 1
                    x += dx if (f & 0x10) else -dx
                elif not (f & 0x10):
                    dx = struct.unpack_from(">h", self.data, pos)[0]
                    pos += 2
                    x += dx
                xs.append(x)

            ys: List[int] = []
            y = 0
            for f in flags:
                if f & 0x04:
                    dy = self.data[pos]
                    pos += 1
                    y += dy if (f & 0x20) else -dy
                elif not (f & 0x20):
                    dy = struct.unpack_from(">h", self.data, pos)[0]
                    pos += 2
                    y += dy
                ys.append(y)

            start = 0
            for ep in end_pts:
                pts = [(float(xs[i]), float(ys[i]), bool(flags[i] & 0x01)) for i in range(start, ep + 1)]
                if pts:
                    contours.append(pts)
                start = ep + 1
        else:
            # Composite glyph
            pos = off + 10
            while True:
                flags, comp_gid = struct.unpack_from(">HH", self.data, pos)
                pos += 4
                if flags & 0x0001:  # ARG_1_AND_2_ARE_WORDS
                    if flags & 0x0002:  # ARGS_ARE_XY_VALUES
                        dx, dy = struct.unpack_from(">hh", self.data, pos)
                    else:
                        dx, dy = 0, 0
                    pos += 4
                else:
                    if flags & 0x0002:
                        dx, dy = struct.unpack_from(">bb", self.data, pos)
                    else:
                        dx, dy = 0, 0
                    pos += 2

                a, b, c, d = 1.0, 0.0, 0.0, 1.0
                if flags & 0x0008:  # WE_HAVE_A_SCALE
                    s = struct.unpack_from(">h", self.data, pos)[0] / 16384.0
                    a, d = s, s
                    pos += 2
                elif flags & 0x0040:  # WE_HAVE_AN_X_AND_Y_SCALE
                    sx, sy = struct.unpack_from(">hh", self.data, pos)
                    a, d = sx / 16384.0, sy / 16384.0
                    pos += 4
                elif flags & 0x0080:  # WE_HAVE_A_TWO_BY_TWO
                    t0, t1, t2, t3 = struct.unpack_from(">hhhh", self.data, pos)
                    a, b, c, d = t0 / 16384.0, t1 / 16384.0, t2 / 16384.0, t3 / 16384.0
                    pos += 8

                for sub in self._glyph_contours(comp_gid):
                    contours.append([
                        (px * a + py * c + dx, px * b + py * d + dy, on)
                        for (px, py, on) in sub
                    ])

                if not (flags & 0x0020):  # MORE_COMPONENTS
                    break

        self._contour_cache[gid] = contours
        return contours

    def _contours_to_svg_d(
        self,
        contours: List[List[Tuple[float, float, bool]]],
        ox: float,
        oy: float,
        scale: float,
    ) -> str:
        cmds: List[str] = []

        def tx(px: float) -> float:
            return ox + px * scale

        def ty(py: float) -> float:
            return oy - py * scale

        for pts in contours:
            n = len(pts)
            if n < 2:
                continue
            # Find first on-curve point; if none, start at midpoint of last and first.
            first_on = next((i for i, p in enumerate(pts) if p[2]), None)
            if first_on is not None:
                ordered = pts[first_on:] + pts[:first_on]
                sx, sy, _ = ordered[0]
                seq = ordered[1:] + [ordered[0]]
            else:
                sx = (pts[-1][0] + pts[0][0]) * 0.5
                sy = (pts[-1][1] + pts[0][1]) * 0.5
                seq = pts + [(sx, sy, True)]

            cmds.append(f"M{tx(sx):.2f},{ty(sy):.2f}")
            i = 0
            while i < len(seq):
                px, py, on = seq[i]
                if on:
                    cmds.append(f"L{tx(px):.2f},{ty(py):.2f}")
                    i += 1
                else:
                    # Off-curve control point
                    if i + 1 < len(seq):
                        nx, ny, non = seq[i + 1]
                        if non:
                            cmds.append(f"Q{tx(px):.2f},{ty(py):.2f} {tx(nx):.2f},{ty(ny):.2f}")
                            i += 2
                        else:
                            mx = (px + nx) * 0.5
                            my = (py + ny) * 0.5
                            cmds.append(f"Q{tx(px):.2f},{ty(py):.2f} {tx(mx):.2f},{ty(my):.2f}")
                            i += 1
                    else:
                        cmds.append(f"Q{tx(px):.2f},{ty(py):.2f} {tx(sx):.2f},{ty(sy):.2f}")
                        i += 1
            cmds.append("Z")
        return " ".join(cmds)

    def build_text_path_d(
        self,
        text: str,
        cx: float,
        cy: float,
        size: float,
        anchor: str = "middle",
        letter_spacing: float = 0.6,
    ) -> Tuple[str, float]:
        scale = size / float(self.units_per_em)
        gids = [self.cmap.get(ord(ch), 0) for ch in text]
        advs = [self.advances[g] * scale for g in gids]
        total_w = sum(advs) + max(0, len(text) - 1) * letter_spacing

        if anchor == "middle":
            x0 = cx - total_w * 0.5
        elif anchor == "end":
            x0 = cx - total_w
        else:
            x0 = cx

        # Visual vertical centering using font ascent + descent midpoint
        baseline_y = cy + (self.ascent + self.descent) * 0.5 * scale

        parts: List[str] = []
        cursor_x = x0
        for g, adv in zip(gids, advs):
            contours = self._glyph_contours(g)
            if contours:
                d = self._contours_to_svg_d(contours, cursor_x, baseline_y, scale)
                if d:
                    parts.append(d)
            cursor_x += adv + letter_spacing
        return (" ".join(parts), total_w)

    def render_svg_text(
        self,
        text: str,
        cx: float,
        cy: float,
        size: float,
        fill: str = "#FFFFFF",
        stroke: str | None = None,
        stroke_width: float = 0.0,
        shadow: str | None = None,
        shadow_dy: float = 1.6,
        shadow_opacity: float = 0.55,
        anchor: str = "middle",
        letter_spacing: float = 0.6,
        checkmark_left: bool = False,
        checkmark_color: str | None = None,
    ) -> str:
        """Render crisp 100% MaoKenZhuYuanTi vector `<path>` text with optional stroke & shadow."""
        # Optional cute rounded vector checkmark icon to the left of text (e.g. `✓ 已完成`)
        chk_svg = ""
        text_cx = cx
        if checkmark_left:
            _, tw = self.build_text_path_d(text, 0.0, 0.0, size, anchor="start", letter_spacing=letter_spacing)
            icon_w = size * 0.92
            gap = size * 0.24
            combined = icon_w + gap + tw
            x_start = cx - combined * 0.5
            ix = x_start + icon_w * 0.5
            iy = cy + 0.3
            r = size * 0.36
            c_col = checkmark_color or fill
            chk_d = f"M {ix - r*0.85:.2f},{iy - r*0.05:.2f} L {ix - r*0.18:.2f},{iy + r*0.68:.2f} L {ix + r*0.92:.2f},{iy - r*0.62:.2f}"
            if stroke and stroke_width > 0:
                chk_svg += (
                    f'  <path d="{chk_d}" fill="none" stroke="{stroke}" '
                    f'stroke-width="{size * 0.20 + stroke_width:.2f}" stroke-linecap="round" stroke-linejoin="round"/>\n'
                )
            chk_svg += (
                f'  <path d="{chk_d}" fill="none" stroke="{c_col}" '
                f'stroke-width="{size * 0.20:.2f}" stroke-linecap="round" stroke-linejoin="round"/>\n'
            )
            text_cx = x_start + icon_w + gap + tw * 0.5

        d, _ = self.build_text_path_d(text, text_cx, cy, size, anchor=anchor, letter_spacing=letter_spacing)
        if not d:
            return chk_svg

        out: List[str] = []
        if chk_svg:
            out.append(chk_svg.rstrip("\n"))
        if shadow:
            if stroke and stroke_width > 0:
                out.append(
                    f'  <path d="{d}" transform="translate(0,{shadow_dy:.2f})" '
                    f'fill="{shadow}" stroke="{shadow}" stroke-width="{stroke_width:.2f}" '
                    f'stroke-linejoin="round" stroke-linecap="round" opacity="{shadow_opacity:.2f}"/>'
                )
            else:
                out.append(
                    f'  <path d="{d}" transform="translate(0,{shadow_dy:.2f})" '
                    f'fill="{shadow}" opacity="{shadow_opacity:.2f}"/>'
                )
        if stroke and stroke_width > 0:
            out.append(
                f'  <path d="{d}" fill="{stroke}" stroke="{stroke}" '
                f'stroke-width="{stroke_width:.2f}" stroke-linejoin="round" stroke-linecap="round"/>'
            )
        out.append(f'  <path d="{d}" fill="{fill}"/>')
        return "\n".join(out)


if __name__ == "__main__":
    f = TrueTypeSvgFont(Path(__file__).parent / "fonts" / "MaoKenZhuYuanTi.ttf")
    samples = [
        "桃花岛 · 晴日手账",
        "桃源委托", "小桃心愿", "生态图鉴", "海岛相册",
        "1,280", "羁绊 Lv.5",
        "2 / 3", "进行中", "可领奖", "已完成", "完成",
        "委托进度  2 / 3  (67%)",
        "手账清单", "完成赠礼",
        "去找小桃", "前往木工台",
    ]
    missing = set()
    for s in samples:
        for ch in s:
            if not ch.isspace() and not f.has_char(ch):
                missing.add(ch)
    print(f"[OK] Loaded MaoKenZhuYuanTi: units_per_em={f.units_per_em}, glyphs={f.num_glyphs}, missing={missing}")
    print("has checkmark ✓:", f.has_char("✓"))
