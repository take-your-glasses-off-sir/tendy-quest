#!/usr/bin/env python3
"""Render the 8-bit stairwell intro (rust/src/spiral_intro.rs) to an animated GIF.

Usage (from the repo root):
    python3 -I tools/render_stairwell_gif.py [rust/src/spiral_intro.rs] [assets/readme/stairwell.gif]

The sprites are read straight from spiral_intro.rs, and the walking crew, scrolling wall,
steps, pillar and lantern lighting mirror its `compose()` / `render_frame()`, so the GIF matches the game. If you change
the layout constants or colours there, update the matching values below. Pure standard library:
includes a small GIF89a writer (LZW) that verifies its own output by decoding it again.
"""
import math
import re
import struct
import sys

W, H = 384, 216
PX = 2               # sprites are drawn as PX x PX blocks
STEP_W, RISE, X0, Y0, STEP_COUNT = 40, 10, -80, 100, 14
PILLAR_X = W - 44
PILLAR_R = 44.0
STRIDE_SECS = 0.5
TURN_STEPS = 16
TURN_W, TURN_H = TURN_STEPS * STEP_W, TURN_STEPS * RISE
PILLAR_RISE = 144
STAN_STEP, CREW_SPACING = 9, 44
SCALE = 2            # output pixels per game pixel
FRAME_SECS = 0.05    # 50 ms per frame
FRAMES = round(TURN_STEPS * STRIDE_SECS / FRAME_SECS)  # one full turn (8 s), loops seamlessly

OUTLINE = (0.07, 0.05, 0.07)
SKIN = (0.92, 0.72, 0.57)
LENS = (0.68, 0.86, 1.0)
WHITE = (0.92, 0.93, 0.96)
COMMON = {
    "K": OUTLINE, "S": SKIN, "s": (0.74, 0.52, 0.40), "W": (0.98, 0.98, 0.96),
    "B": (0.06, 0.05, 0.08), "M": (0.55, 0.18, 0.18),
}


def stan_color(c, x, y):
    if c == "P":
        a, b = ((x + 2) // 2) % 2 == 0, ((y + 2) // 2) % 2 == 0
        if a and b:
            return (0.80, 0.09, 0.11)
        if not a and not b:
            return (0.07, 0.05, 0.06)
        return (0.46, 0.05, 0.07)
    return {"H": (0.42, 0.25, 0.13), "Z": (0.22, 0.22, 0.25), "C": (0.09, 0.09, 0.10),
            "D": (0.12, 0.12, 0.14), "O": (0.48, 0.48, 0.50)}.get(c)


PALETTES = {
    "TJ": {"H": (0.20, 0.13, 0.09), "G": (0.08, 0.08, 0.10), "L": LENS, "C": (0.86, 0.90, 0.96),
           "T": (0.20, 0.31, 0.47), "J": (0.15, 0.16, 0.21), "D": (0.28, 0.21, 0.17), "A": WHITE},
    "NATE": {"N": (0.09, 0.16, 0.38), "w": WHITE, "G": (0.08, 0.08, 0.10), "L": LENS,
             "R": (0.30, 0.18, 0.10), "J": (0.15, 0.26, 0.48), "E": (0.18, 0.25, 0.42)},
    "GLENN": {"H": (0.05, 0.05, 0.06), "T": (0.11, 0.11, 0.15), "J": (0.18, 0.20, 0.27),
              "R": (0.92, 0.18, 0.22)},
    "DEREK": {"H": (0.22, 0.15, 0.10), "R": (0.16, 0.11, 0.08), "T": (0.30, 0.31, 0.35),
              "D": (0.18, 0.19, 0.22), "L": (0.80, 0.82, 0.86), "J": (0.14, 0.17, 0.26),
              "X": (0.08, 0.08, 0.09)},
}


def sprite(src, name):
    m = re.search(r"const " + name + r": \[&str; \d+\] = \[(.*?)\];", src, re.S)
    if not m:
        sys.exit(f"sprite {name} not found in spiral_intro.rs")
    return re.findall(r'"([^"]*)"', m.group(1))


def h2(a, b):
    m = 0xFFFFFFFF
    h = ((a * 374761393) & m) ^ ((b * 668265263) & m)
    h = ((h ^ (h >> 13)) * 1274126177) & m
    return h ^ (h >> 16)


def smoothstep(e0, e1, x):
    t = max(0.0, min(1.0, (x - e0) / (e1 - e0)))
    return t * t * (3 - 2 * t)


def leg_start(rows):
    r = len(rows)
    while r > 0 and len(rows[r - 1]) > 8 and rows[r - 1][8] == "K":
        r -= 1
    return r


def compose(src, t):
    """One unlit frame at time t: world scrolls up-left one step per STRIDE_SECS, crew walks in place.
    Returns the pixels, a mask of crew pixels (lit separately), the lantern origin and the light."""
    ox = math.floor(t / STRIDE_SECS * STEP_W + 1e-6)
    oy = ox * RISE // STEP_W
    base = [[(0.10, 0.07, 0.04)] * W for _ in range(H)]
    crew_mask = [[False] * W for _ in range(H)]

    def put(x, y, c):
        if 0 <= x < W and 0 <= y < H:
            base[y][x] = c

    def put_px(x, y, c):
        for dy in range(PX):
            for dx in range(PX):
                if 0 <= x + dx < W and 0 <= y + dy < H:
                    base[y + dy][x + dx] = c
                    crew_mask[y + dy][x + dx] = True

    golds = [(0.80, 0.62, 0.26), (0.72, 0.54, 0.21), (0.86, 0.70, 0.32), (0.66, 0.50, 0.20), (0.76, 0.58, 0.24)]
    mortar = (0.17, 0.11, 0.06)
    moss = [(0.24, 0.44, 0.15), (0.36, 0.56, 0.19), (0.48, 0.62, 0.22)]
    for y in range(H):
        wy = y + oy
        band = wy // TURN_H
        ry = wy - band * TURN_H
        row, rrow = wy // 16, ry // 16
        off = 0 if row % 2 == 0 else 16
        for x in range(W):
            wx = x + ox
            rx = wx - band * TURN_W
            bx, lx, ly = (rx + off) // 32, (wx + off) % 32, wy % 16
            if lx >= 30 or ly >= 14:
                put(x, y, mortar)
                continue
            h = h2(bx, rrow)
            c = golds[h % 5]
            sh = (0.22 if (ly == 0 or lx == 0) else 0.09 if (ly == 1 or lx == 1)
                  else -0.24 if (ly == 13 or lx == 29) else -0.10 if (ly == 12 or lx == 28) else 0)
            c = tuple(min(1, max(0, v + sh * v)) for v in c)
            if h % 100 < 14:
                depth = 4 + 2 * (h2(rx // 4, rrow) % 4)
                if ly < depth:
                    c = moss[0] if ly >= depth - 2 else moss[2] if ly <= 1 else moss[1]
            put(x, y, c)
    for x in range(W):
        wx = x + ox
        for band in range(oy // TURN_H, (oy + H) // TURN_H + 1):
            rx = wx - band * TURN_W
            pair = rx // 2
            if h2(pair, 77) % 9:
                continue
            h = h2(pair, 9001)
            ln = 6 + 2 * (h % 11)
            y0 = band * TURN_H + (h // 16) % (TURN_H - 28) - oy
            lit_side = rx % 2 == 0
            for dy in range(ln):
                put(x, y0 + dy, moss[2] if dy >= ln - 2 else moss[1] if lit_side else moss[0])
    stone_hi, stone_top, stone_lip = (0.80, 0.70, 0.50), (0.70, 0.60, 0.42), (0.56, 0.47, 0.33)
    stone_light, stone, stone_dark = (0.47, 0.39, 0.29), (0.40, 0.33, 0.25), (0.28, 0.22, 0.16)
    first = ox // STEP_W
    for i in range(first, first + STEP_COUNT):
        x0, top = X0 + i * STEP_W - ox, Y0 + i * RISE - oy
        for x in range(x0, x0 + STEP_W):
            lx = x - x0
            for y in range(top, H):
                ly = y - top
                by = (ly - 4) % 12
                jx = (lx + (0 if ((ly - 4) // 12) % 2 == 0 else 12)) % 24
                if ly == 0:
                    c = stone_hi
                elif ly <= 2:
                    c = stone_top
                elif ly == 3:
                    c = stone_lip
                elif lx >= STEP_W - 2 or by == 0 or jx == 0:
                    c = stone_dark
                elif by == 1 or jx == 1:
                    c = stone_light
                else:
                    c = stone
                put(x, y, c)
            put(x, top - 1, OUTLINE)
        if h2(i % TURN_STEPS, 3) % 3 == 0:
            for x in range(x0 + 4, x0 + 12):
                put(x, top - 1, moss[1])
            for x in range(x0 + 6, x0 + 10):
                put(x, top - 2, moss[2])
    turn = ox * 0.5
    arc = [PILLAR_R * math.acos(max(-1.0, min(1.0, 1.0 - lx / PILLAR_R))) for lx in range(W - PILLAR_X)]
    for y in range(H):
        cy = y + oy * PILLAR_RISE // TURN_H
        course = (cy // 12) % 2
        for x in range(PILLAR_X, W):
            lx = x - PILLAR_X
            o = turn + course * 8
            joint = lx > 0 and math.floor((arc[lx] + o) / 16) != math.floor((arc[lx - 1] + o) / 16)
            if lx == 0:
                c = OUTLINE
            elif cy % 12 == 11 or joint:
                c = (0.20, 0.14, 0.08)
            elif lx < 4:
                c = (0.72, 0.56, 0.25)
            elif lx < 12:
                c = (0.62, 0.47, 0.20)
            elif lx < 24:
                c = (0.50, 0.37, 0.16)
            elif lx < 34:
                c = (0.41, 0.30, 0.13)
            else:
                c = (0.32, 0.23, 0.10)
            if lx > 0 and cy % 12 == 0 and not joint:
                c = tuple(min(1.0, v * 1.15) for v in c)
            put(x, y, c)

    def blit_walker(rows, color, left, feet, lift, right_leg):
        top = feet - len(rows) * PX
        legs = leg_start(rows)
        for sy, r in enumerate(rows):
            for sx, ch in enumerate(r):
                if ch == ".":
                    continue
                raised = sy >= legs and (sx > 8 if right_leg else sx < 8)
                c = COMMON.get(ch) or color(ch, sx, sy)
                if c:
                    put_px(left + sx * PX, top + sy * PX - (lift if raised else 0), c)
        return left, top

    pal = lambda name: (lambda c, x, y: PALETTES[name].get(c))
    crew = [("DEREK", pal("DEREK")), ("GLENN", pal("GLENN")), ("NATE", pal("NATE")), ("TJ", pal("TJ")),
            ("STAN", stan_color)]
    for n, (name, color) in enumerate(crew):
        cx = X0 + STAN_STEP * STEP_W + STEP_W // 2 - (len(crew) - 1 - n) * CREW_SPACING
        along = cx - X0 + ox
        k, p = along // STEP_W, (along % STEP_W) / STEP_W
        feet = Y0 + k * RISE - oy - round(RISE * (1 - smoothstep(0.0, 0.3, p)))
        lift = PX * (2 if p >= 0.6 else 1 if p >= 0.5 else 0)
        sl, st = blit_walker(sprite(src, name), color, cx - 8 * PX, feet, lift, k % 2 == 0)
    for dx in range(13, 16):
        put_px(sl + dx * PX, st + 15 * PX, SKIN)
    origin = (sl + 15 * PX, st + 15 * PX)
    light = (origin[0] + 2.5 * PX, origin[1] + 4.0 * PX)
    return base, crew_mask, origin, light


def render_frame(base, crew_mask, origin, light, lantern, t):
    flicker = 1.0 + math.sin(t * 11.0) * 0.05 + math.sin(t * 23.7) * 0.035 + math.sin(t * 5.3) * 0.04
    radius = 236.0 * (0.97 + 0.03 * flicker)
    lx, ly = light
    out = [[(0, 0, 0)] * W for _ in range(H)]
    for y in range(H):
        for x in range(W):
            d = math.hypot(x - lx, (y - ly) * 1.15)
            fall = max(0.0, min(1.0, 1.0 - d / radius)) ** 1.3
            lit = 0.72 + 0.45 * fall * flicker if crew_mask[y][x] else 0.30 + 1.15 * fall * flicker
            glow = fall ** 3 * flicker
            b = base[y][x]
            warm = (1.0, 0.86 + 0.14 * (1 - fall), 0.62 + 0.38 * (1 - fall))
            halo = (0.28, 0.17, 0.05)
            out[y][x] = tuple(int(min(1, max(0, b[c] * lit * warm[c] + halo[c] * glow)) * 255) for c in range(3))
    hot = math.sin(t * 17.0) > 0.0
    for sy, r in enumerate(lantern):
        for sx, ch in enumerate(r):
            c = {"K": (0.10, 0.07, 0.05), "Y": (1.0, 0.80 + 0.06 * flicker, 0.40),
                 "F": (1.0, 0.97, 0.78) if hot else (1.0, 0.70, 0.28)}.get(ch)
            if c:
                for py in range(PX):
                    for px in range(PX):
                        x, y = origin[0] + sx * PX + px, origin[1] + sy * PX + py
                        if 0 <= x < W and 0 <= y < H:
                            out[y][x] = tuple(int(min(1, v) * 255) for v in c)
    return out


# --- GIF89a writer ---

def build_palette(frames):
    """Median-cut down to 256 colours (weighted by pixel count), so rare but important colours
    such as Stan's red plaid get their own palette entries instead of snapping to wall gold."""
    counts = {}
    for f in frames:
        for row in f:
            for c in row:
                counts[c] = counts.get(c, 0) + 1
    colors = list(counts)
    if len(colors) <= 256:
        return colors, {c: i for i, c in enumerate(colors)}
    boxes = [colors]
    while len(boxes) < 256:
        # Split the box with the widest colour range
        def spread(bx):
            return max(max(c[k] for c in bx) - min(c[k] for c in bx) for k in range(3))
        bi = max(range(len(boxes)), key=lambda i: spread(boxes[i]) if len(boxes[i]) > 1 else -1)
        bx = boxes[bi]
        if len(bx) < 2:
            break
        ch = max(range(3), key=lambda k: max(c[k] for c in bx) - min(c[k] for c in bx))
        bx.sort(key=lambda c: c[ch])
        total = sum(counts[c] for c in bx)
        acc, cut = 0, 1
        for i, c in enumerate(bx):
            acc += counts[c]
            if acc >= total / 2:
                cut = min(max(i + 1, 1), len(bx) - 1)
                break
        boxes[bi:bi + 1] = [bx[:cut], bx[cut:]]
    palette, index = [], {}
    for bx in boxes:
        n = sum(counts[c] for c in bx)
        avg = tuple(round(sum(c[k] * counts[c] for c in bx) / n) for k in range(3))
        for c in bx:
            index[c] = len(palette)
        palette.append(avg)
    return palette, index


def lzw(indices, min_size=8):
    clear, eoi = 1 << min_size, (1 << min_size) + 1
    out, acc, nbits = bytearray(), 0, 0
    size = min_size + 1

    def emit(code):
        nonlocal acc, nbits
        acc |= code << nbits
        nbits += size
        while nbits >= 8:
            out.append(acc & 0xFF)
            acc >>= 8
            nbits -= 8

    table = {bytes([i]): i for i in range(clear)}
    nxt = eoi + 1
    emit(clear)
    w = b""
    for k in indices:
        wk = w + bytes([k])
        if wk in table:
            w = wk
            continue
        emit(table[w])
        if nxt < 4096:
            table[wk] = nxt
            nxt += 1
            if nxt > (1 << size) and size < 12:
                size += 1
        else:
            emit(clear)
            table = {bytes([i]): i for i in range(clear)}
            nxt = eoi + 1
            size = min_size + 1
        w = bytes([k])
    if w:
        emit(table[w])
    emit(eoi)
    if nbits:
        out.append(acc & 0xFF)
    return bytes(out)


def unlzw(data, min_size=8):
    """Reference decoder, used to verify the encoder."""
    clear, eoi = 1 << min_size, (1 << min_size) + 1
    pos, acc, nbits, size = 0, 0, 0, min_size + 1
    table = [bytes([i]) for i in range(clear)] + [b"", b""]
    out, prev = bytearray(), None
    while True:
        while nbits < size:
            acc |= data[pos] << nbits
            pos += 1
            nbits += 8
        code = acc & ((1 << size) - 1)
        acc >>= size
        nbits -= size
        if code == clear:
            table = [bytes([i]) for i in range(clear)] + [b"", b""]
            size, prev = min_size + 1, None
            continue
        if code == eoi:
            return bytes(out)
        if code < len(table):
            entry = table[code]
            if prev is not None:
                table.append(prev + entry[:1])
        else:
            entry = prev + prev[:1]
            table.append(entry)
        out += entry
        prev = entry
        if len(table) >= (1 << size) and size < 12:
            size += 1


def write_gif(path, frames, delay_cs):
    palette, index = build_palette(frames)
    h, w = len(frames[0]), len(frames[0][0])
    pal = bytearray()
    for c in palette:
        pal += bytes(c)
    pal += bytes(3 * (256 - len(palette)))
    gif = bytearray(b"GIF89a" + struct.pack("<HHBBB", w * SCALE, h * SCALE, 0xF7, 0, 0) + pal)
    gif += b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00"  # loop forever
    for f in frames:
        idx = bytearray()
        for y in range(h * SCALE):
            row = f[y // SCALE]
            for x in range(w * SCALE):
                idx.append(index[row[x // SCALE]])
        data = lzw(idx)
        assert unlzw(data) == bytes(idx), "LZW round-trip failed"
        gif += b"\x21\xF9\x04\x04" + struct.pack("<H", delay_cs) + b"\x00\x00"
        gif += b"\x2C" + struct.pack("<HHHHB", 0, 0, w * SCALE, h * SCALE, 0) + b"\x08"
        for i in range(0, len(data), 255):
            chunk = data[i:i + 255]
            gif += bytes([len(chunk)]) + chunk
        gif += b"\x00"
    gif += b"\x3B"
    with open(path, "wb") as fh:
        fh.write(gif)
    return len(palette), len(gif)


def main():
    src_path = sys.argv[1] if len(sys.argv) > 1 else "rust/src/spiral_intro.rs"
    out_path = sys.argv[2] if len(sys.argv) > 2 else "assets/readme/stairwell.gif"
    src = open(src_path, encoding="utf-8").read()
    lantern = sprite(src, "LANTERN")
    frames = []
    for i in range(FRAMES):
        t = i * FRAME_SECS
        base, crew_mask, origin, light = compose(src, t)
        frames.append(render_frame(base, crew_mask, origin, light, lantern, t))
    colors, size = write_gif(out_path, frames, round(FRAME_SECS * 100))
    print(f"wrote {out_path}: {W * SCALE}x{H * SCALE}, {FRAMES} frames, {colors} colours, {size // 1024} KB")


if __name__ == "__main__":
    main()
