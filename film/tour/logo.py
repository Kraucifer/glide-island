"""Writes crates/shell/res/logo.svg, the sign of the program, from the outlines the program itself uses: python film/tour/logo.py"""
import struct
B = open('crates/shell/res/signs.bin', 'rb').read()


def strip(name):
    n, p = struct.unpack('<H', B[:2])[0], 2
    for _ in range(n):
        l = B[p]; found = B[p + 1:p + 1 + l].decode(); p += 1 + l
        size = struct.unpack('<I', B[p:p + 4])[0]; p += 4
        if found == name:
            return B[p:p + size]
        p += size


def first(b):
    """The parts of the first key frame: [strength, shape, clip]."""
    parts, at = b[4], [9]

    def u8():
        at[0] += 1; return b[at[0] - 1]

    def number():
        v = by = 0
        while True:
            c = u8(); v |= (c & 127) << by; by += 7
            if c < 128: break
        return -(v // 2) - 1 if v & 1 else v // 2

    def path():
        head = u8(); out = []
        if head == 255: return out
        for _ in range(head & 127):
            n = u8() | u8() << 8; x = y = 0; f = []
            vals = []; step = [0, 0]
            for j in range(n * 2):
                step[j & 1] += number(); vals.append(step[j & 1])
            out.append([(vals[i] / 8, vals[i + 1] / 8) for i in range(0, len(vals), 2)])
        return out
    return [(u8() / 255, path(), path()) for _ in range(parts)]


def thin(f, eps=.12):
    """Leaves out the points that lie on the line between their neighbours."""
    if len(f) < 3: return f
    (ax, ay), (bx, by) = f[0], f[-1]; d = ((bx - ax) ** 2 + (by - ay) ** 2) ** .5
    far = [abs((bx - ax) * (ay - y) - (ax - x) * (by - ay)) / d if d > 1e-6 else ((x - ax) ** 2 + (y - ay) ** 2) ** .5 for x, y in f]
    i = max(range(len(f)), key=far.__getitem__)
    return thin(f[:i + 1], eps)[:-1] + thin(f[i:], eps) if far[i] > eps else [f[0], f[-1]]


SIDE, SHARE = 512, .66
parts = first(strip('H2.rest'))
xs = [p[0] for a, s, c in parts if a > .01 for f in s for p in f]; ys = [p[1] for a, s, c in parts if a > .01 for f in s for p in f]
k = SIDE * SHARE / (max(ys) - min(ys)); ox = SIDE / 2 - k * (min(xs) + max(xs)) / 2; oy = SIDE / 2 - k * (min(ys) + max(ys)) / 2
d = lambda s: ''.join('M' + ' '.join(f'{x * k + ox:.1f},{y * k + oy:.1f}' for x, y in thin(f)) + 'z' for f in s)
clips, shapes = '', ''
for n, (a, s, c) in enumerate(parts):
    if a < .01 or not s: continue
    if c: clips += f'<clipPath id="glide-{n}"><path d="{d(c)}"/></clipPath>'
    fade = '' if a > .99 else f' opacity="{a:.2f}"'
    shapes += f'<path d="{d(s)}"{fade}' + (f' clip-path="url(#glide-{n})"' if c else '') + '/>'
open('crates/shell/res/logo.svg', 'w', newline='').write(
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIDE} {SIDE}"><defs><linearGradient id="glide-tile" x1=".3" y1="0" x2=".7" y2="1"><stop stop-color="#9d84ff"/><stop offset=".55" stop-color="#7748e4"/><stop offset="1" stop-color="#4f28b0"/></linearGradient>'
    f'<linearGradient id="glide-sign" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#d9ceff"/></linearGradient>{clips}</defs>'
    f'<rect width="{SIDE}" height="{SIDE}" rx="{SIDE * .26:.0f}" fill="url(#glide-tile)"/><g fill="url(#glide-sign)">{shapes}</g></svg>\n')
