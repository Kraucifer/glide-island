// The tour of Glide Island: every frame is a function of time, drawn on one canvas from the layers the program
// paints itself. The world is a desktop of 1600×900 points, the camera looks at a part of it.
const Q = new URLSearchParams(location.search), RU = Q.get('lang') === 'ru';
const say = (en, ru) => RU ? ru : en;
const W = 1600, H = 900, BAR = 836, OW = 1920, OH = 1080;
const cv = document.getElementById('c'), g = cv.getContext('2d');
const FONT = '"Segoe UI Variable Display","Segoe UI",sans-serif';

// ---- Time ---------------------------------------------------------------------------------------
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), mix = (a, b, t) => a + (b - a) * t;
const smooth = x => (x = clamp(x), x * x * x * (x * (x * 6 - 15) + 10));
// A spring that goes a little past its mark.
const spring = (t, len = .55, bounce = .12) => {
    if (t <= 0) return 0;
    const d = 1 - bounce * 2, w = 7.2 / len, f = w * Math.sqrt(1 - d * d);
    return 1 - Math.exp(-d * w * t) * (Math.cos(f * t) + d * w / f * Math.sin(f * t));
};
const inout = (t, a, b, i = .5, o = .35) => Math.min(spring(t - a, i, .1), 1 - smooth((t - b) / o));

// ---- Pictures -----------------------------------------------------------------------------------
const sets = {}, pics = {};
const load = src => new Promise((ok, no) => { const i = new Image; i.onload = () => ok(i); i.onerror = () => no(src); i.src = src; });
async function set(name) {
    const j = await (await fetch(`layers/${name}/layers.json`)).json();
    await Promise.all(Object.entries(j).filter(([k]) => k !== 'palette').map(async ([, v]) => {
        v.pic = await load(`layers/${name}/${v.file}`);
        for (const s of v.sprites) s.pic = await load(`layers/${name}/${s.file}`);
    }));
    sets[name] = j;
}
const rgba = (c, a = 1) => `rgba(${c.slice(0, 3).map(v => Math.round(v * 255))},${(c[3] ?? 1) * a})`;

// ---- Wallpapers: dunes at dusk, one over another ------------------------------------------------
const WALL = {
    violet: [[17, 12, 44], [52, 34, 116], [116, 78, 214], [208, 150, 255], [255, 214, 240]],
    coral: [[36, 10, 30], [104, 28, 58], [206, 72, 78], [255, 146, 104], [255, 224, 184]],
    mint: [[4, 24, 38], [8, 66, 84], [20, 132, 140], [92, 214, 186], [220, 255, 232]],
    light: [[150, 164, 214], [196, 188, 232], [240, 206, 224], [255, 226, 214], [255, 250, 244]],
};
function wall(p) {
    const w = 1920, h = 1080, c = new OffscreenCanvas(w, h), x = c.getContext('2d'), d = x.createImageData(w, h);
    const ramp = v => { v = clamp(v) * 4; const i = Math.min(3, v | 0), f = v - i; return [0, 1, 2].map(k => mix(p[i][k], p[i + 1][k], f)); };
    const wave = (u, i) => .30 + i * .105 + .075 * Math.sin(u * (2.1 + i * .33) + i * 1.9) + .035 * Math.sin(u * 5.3 - i * 2.4);
    for (let i = 0; i < w * h; i++) {
        const u = (i % w) / w * 1.78, v = (i / w | 0) / h;
        let s = .30 - v * .25 + .5 * Math.exp(-((u - 1.25) ** 2 + (v - .2) ** 2) * 5.5);
        for (let k = 0; k < 7; k++) {
            const e = wave(u, k), t = v - e;
            if (t > -.05) {
                const lit = .5 + .5 * Math.sin(u * 2.2 + k * 1.7), a = clamp(t * 620 + .5);
                const dune = .06 + (.86 - k * .07) * Math.exp(-Math.max(t, 0) / (.05 + .12 * lit)) * (.35 + .65 * lit);
                s = mix(s * (1 - .35 * Math.exp(Math.min(t, 0) / .02) * (t < 0)), dune, a);
            }
        }
        const q = ramp(s), n = ((i * 7919 % 97) / 97 - .5) * 2.2;
        d.data.set([q[0] + n, q[1] + n, q[2] + n, 255], i * 4);
    }
    x.putImageData(d, 0, 0);
    const b = new OffscreenCanvas(w, h), y = b.getContext('2d');
    y.filter = 'blur(34px) saturate(1.35)'; y.drawImage(c, -80, -45, w + 160, h + 90);
    return { sharp: c, blur: b };
}

// ---- Painting -----------------------------------------------------------------------------------
const round = (c, r, q) => { c.beginPath(); c.roundRect(r[0], r[1], r[2], r[3], Math.min(q, r[2] / 2, r[3] / 2)); };
function glass(c, look, r, q, a = 1) {
    if (a <= .004 || r[2] < 2 || r[3] < 2) return;
    const p = sets[look].palette, light = look === 'light';
    c.save(); c.globalAlpha *= a;
    c.save();
    // The shadow lies outside of the glass only.
    c.beginPath(); c.rect(r[0] - 200, r[1] - 200, r[2] + 400, r[3] + 400); c.roundRect(r[0], r[1], r[2], r[3], Math.min(q, r[3] / 2, r[2] / 2)); c.clip('evenodd');
    const k = c.getTransform().a;
    c.shadowColor = light ? 'rgba(40,30,80,.30)' : 'rgba(0,0,0,.50)'; c.shadowBlur = 34 * k; c.shadowOffsetY = 12 * k; c.fillStyle = '#000';
    round(c, r, q); c.fill();
    c.restore();
    round(c, r, q); c.save(); c.clip();
    c.drawImage(walls[look].blur, 0, 0, W, H);
    const f = c.createLinearGradient(0, r[1], 0, r[1] + r[3]); f.addColorStop(0, rgba(p.top)); f.addColorStop(1, rgba(p.bottom));
    c.fillStyle = f; c.fillRect(...r); c.restore();
    c.lineWidth = 1; c.strokeStyle = rgba(p.rim, light ? 1 : .8); round(c, [r[0] + .5, r[1] + .5, r[2] - 1, r[3] - 1], q); c.stroke();
    c.restore();
}
/** What the program painted, at `x, y`; `over` changes a sprite before it is drawn. */
function layer(c, v, x, y, a = 1, over) {
    if (a <= .004) return;
    c.save(); c.globalAlpha *= a;
    c.drawImage(v.pic, x, y, v.at[2], v.at[3]);
    for (const s of v.sprites) {
        let [sx, sy, w, h] = s.at; const o = over?.(s) || {};
        const z = o.z ?? 1; if (o.draw) o.draw(c, x + sx, y + sy + (o.y ?? 0), w * z, h * z); else c.drawImage(s.pic, x + sx + w * (1 - z) / 2, y + sy + h * (1 - z) + (o.y ?? 0), w * z, h * z);
    }
    c.restore();
}
function panel(c, look, key, x, y, t, from, to, o = {}) {
    const v = sets[look][key], q = inout(t, from, to); if (q <= .003 || t < from) return;
    const w = v.at[2], h = v.at[3], z = mix(.90, 1, q), a = clamp(q * 1.6);
    c.save(); c.translate(x + w / 2, y + h); c.scale(z, z); c.translate(-w / 2, -h + (1 - q) * 26);
    // The glass takes the wallpaper of where it stands.
    const m = [0, 0, w, h];
    c.save(); c.globalAlpha *= a; shifted(c, look, m, v.radius, x, y); c.restore();
    if (o.crop) { round(c, m, v.radius); c.clip(); }
    layer(c, v, 0, 0, a * clamp((q - .25) / .5), o.over); o.top?.(c); c.restore();
}
function shifted(c, look, r, q, x, y) { c.translate(-x, -y); glass(c, look, [r[0] + x, r[1] + y, r[2], r[3]], q); }

function cursor(c, x, y, z = 1, press = 0) {
    c.save(); c.translate(x, y); z *= 1.15 * (1 - press * .14); c.scale(z, z);
    c.shadowColor = 'rgba(0,0,0,.45)'; c.shadowBlur = 5 * c.getTransform().a; c.shadowOffsetY = 2;
    c.beginPath(); [[0, 0], [0, 18.6], [4.4, 14.6], [7.4, 21.4], [10.4, 20.1], [7.5, 13.4], [13.4, 13]].forEach((p, i) => i ? c.lineTo(...p) : c.moveTo(...p)); c.closePath();
    c.fillStyle = '#111'; c.fill(); c.shadowColor = 'transparent'; c.lineJoin = 'round'; c.lineWidth = 1.5; c.strokeStyle = '#fff'; c.stroke(); c.restore();
}
/** Where the pointer is: marks of [time, x, y], a click where there is a fourth value. */
function pointer(c, t, marks, z = 1) {
    const last = marks[marks.length - 1]; if (t < marks[0][0] || t > last[0]) return;
    let i = 0; while (i < marks.length - 2 && t >= marks[i + 1][0]) i++;
    const [a, b] = [marks[i], marks[i + 1]], q = smooth((t - a[0]) / (b[0] - a[0])), dx = b[1] - a[1], dy = b[2] - a[2], arc = Math.sin(q * Math.PI) * .06;
    const x = mix(a[1], b[1], q) - dy * arc, y = mix(a[2], b[2], q) + dx * arc;
    let press = 0;
    for (const m of marks) if (m[3]) {
        const s = t - m[0]; press = Math.max(press, 1 - Math.abs(s) / .13);
        if (s > 0 && s < .5) { c.save(); c.beginPath(); c.arc(m[1], m[2], 6 + 26 * smooth(s * 2), 0, 7); c.lineWidth = 2; c.strokeStyle = `rgba(255,255,255,${.75 * (1 - s * 2)})`; c.stroke(); c.restore(); }
    }
    c.save(); c.globalAlpha *= clamp((t - marks[0][0]) * 6) * clamp((last[0] - t) * 6); cursor(c, x, y, z, clamp(press)); c.restore();
}

// ---- The signs of Start -------------------------------------------------------------------------
// Read from the file the program has them in, see `crates/shell/src/sign.rs`.
let SIGNS; const strips = {};
function strip(name) {
    if (strips[name]) return strips[name];
    const b = SIGNS, two = p => b[p] | b[p + 1] << 8; let p = 2;
    for (let n = two(0); n--;) {
        const l = b[p], found = String.fromCharCode(...b.subarray(p + 1, p + 1 + l)); p += 1 + l; const size = two(p) + two(p + 2) * 65536; p += 4;
        if (found !== name) { p += size; continue; }
        const ms = two(p), parts = b[p + 4], count = two(p + 5), last = Array.from({ length: parts * 2 }, () => []); p += 7;
        const number = () => { let v = 0, by = 0, c; do { c = b[p++]; v += (c & 127) * 2 ** by; by += 7; } while (c > 127); return v % 2 ? -(v - 1) / 2 - 1 : v / 2; };
        const path = z => {
            const head = b[p++];
            if (head !== 255) {
                if (!(head & 128)) last[z] = Array.from({ length: head & 127 }, () => null);
                last[z] = last[z].map(f => { if (!f) { f = new Array(two(p) * 2).fill(0); p += 2; } const step = [0, 0]; return f.map((v, j) => v + (step[j & 1] += number())); });
            }
            return last[z];
        };
        const keys = Array.from({ length: count }, () => { const t = two(p) / 10; p += 2; return [t, Array.from({ length: parts }, (_, n) => { const a = b[p++] / 255, shape = path(n * 2), clip = path(n * 2 + 1); return { a, shape, clip }; })]; });
        return strips[name] = { ms, keys };
    }
}
/** The shapes of a movement `t` milliseconds after its start. */
function figure(name, t) {
    const { keys } = strip(name); let i = keys.length - 1; while (i && keys[i][0] > t) i--;
    const a = keys[i], b = keys[i + 1]; if (!b) return a[1];
    const k = clamp((t - a[0]) / Math.max(b[0] - a[0], .001)), same = (x, y) => x.length === y.length && x.every((f, n) => f.length === y[n].length);
    if (!a[1].every((q, n) => same(q.shape, b[1][n].shape) && same(q.clip, b[1][n].clip))) return k > .999 ? b[1] : a[1];
    const both = (x, y) => x.map((f, n) => f.map((v, j) => mix(v, y[n][j], k)));
    return a[1].map((q, n) => ({ a: mix(q.a, b[1][n].a, k), shape: both(q.shape, b[1][n].shape), clip: both(q.clip, b[1][n].clip) }));
}
const TONES = { violet: ['#e2dcff', '#9d8cff', '#6f4ee6'], coral: ['#ffdccf', '#ff7d5c', '#cf4426'], mint: ['#b8f4e5', '#2fd0b0', '#0a987f'], light: ['#a38cff', '#7043e0', '#4a1fb0'],
    dusk: ['#a690ff', '#e08ad6', '#ffb795'], ocean: ['#a5edff', '#56a0ff', '#6f62ff'], sunset: ['#ffdc93', '#ff8f62', '#e25aa2'], white: ['#ffffff', '#f1ecff', '#d9ceff'] };
const outline = f => { const p = new Path2D; for (const q of f) { for (let i = 0; i < q.length; i += 2) i ? p.lineTo(q[i] / 8, q[i + 1] / 8) : p.moveTo(q[0] / 8, q[1] / 8); p.closePath(); } return p; };
/** A sign in the middle of `cx, cy`: `name` is its movement, such as `H2.appear`. */
function sign(c, name, t, cx, cy, size, tones, a = 1) {
    if (a <= .004) return;
    c.save(); c.translate(cx, cy); c.scale(size * 1.12 / 700, size * 1.12 / 700); c.translate(-350, -350); const base = c.globalAlpha * a;
    const f = c.createLinearGradient(150, 40, 540, 650); tones.forEach((v, i) => f.addColorStop(i / 2, v)); c.fillStyle = f;
    for (const q of figure(name, t)) { if (q.a < .004 || !q.shape.length) continue; c.save(); c.globalAlpha = base * q.a; if (q.clip.length) c.clip(outline(q.clip)); c.fill(outline(q.shape)); c.restore(); }
    c.restore();
}
/** The sign of the program on its tile: comes up, and moves once more `again` seconds later. */
function logo(c, t, cx, cy, size, again = 1.7) {
    const e = spring(t, .7, .16); if (t <= 0) return; const w = size * mix(.6, 1, e), r = [cx - w / 2, cy - w / 2, w, w];
    c.save(); c.globalAlpha *= clamp(t * 4); c.shadowColor = 'rgba(20,8,60,.55)'; c.shadowBlur = size * .22 * c.getTransform().a; c.shadowOffsetY = size * .07;
    const f = c.createLinearGradient(cx - w * .22, r[1], cx + w * .22, r[1] + w); f.addColorStop(0, '#9d84ff'); f.addColorStop(.55, '#7748e4'); f.addColorStop(1, '#4f28b0'); c.fillStyle = f; round(c, r, w * .26); c.fill();
    c.shadowColor = 'transparent'; c.lineWidth = 1.5; c.strokeStyle = 'rgba(255,255,255,.28)'; round(c, [r[0] + 1, r[1] + 1, w - 2, w - 2], w * .26); c.stroke();
    if (t > .2) t < again ? sign(c, 'H2.appear', (t - .2) * 560, cx, cy, w * .72, TONES.white) : sign(c, 'H2.hover', (t - again) * 460, cx, cy, w * .72, TONES.white); c.restore();
}

// ---- The bar ------------------------------------------------------------------------------------
const PILLS = { code: 'bar/pill', music: 'pill-music', toast: 'pill-toast', timer: 'pill-timer:590' };
/** The islands; `pill` is [what, from when]… and the camera may stand anywhere. */
function bar(c, look, t, o = {}) {
    const s = sets[look], list = o.pill || [['code', -9]];
    let i = list.length - 1; while (i > 0 && t < list[i][1]) i--;
    const [now, at] = list[i], was = i ? list[i - 1][0] : now, q = i ? spring(t - at, .5, .16) : 1;
    const size = n => n === 'none' ? [44, 44] : s[PILLS[n]].at.slice(2);
    const pw = mix(size(was)[0], size(now)[0], q), ph = mix(size(was)[1], size(now)[1], q);
    const left = o.charge ? ['charge-color/charge', 'bar/status', 'bar/clock'] : ['bar/memory', 'bar/status', 'bar/clock'], gap = 12, apps = s['bar/apps'];
    const widths = left.map(k => s[k].at[2]), all = widths.reduce((a, b) => a + b + gap, 0) + pw + gap + apps.at[2];
    let x = (W - all) / 2; const spots = {};
    const isle = (k, w, n) => {
        const e = spring(t - (o.from ?? -9) - n * .09, .7, .14), y = BAR + (1 - e) * 90;
        if (e > .01) { glass(c, look, [x, y, w, 44], 22, clamp(e * 2)); }
        spots[k] = [x, y, w, 44]; x += w + gap; return [spots[k][0], y, clamp(e * 2)];
    };
    left.forEach((k, n) => { const [a, y, f] = isle(k, widths[n], n + 1); layer(c, s[k], a, y, f); });
    {
        const e = spring(t - (o.from ?? -9), .7, .14), y = BAR + 44 - ph + (1 - e) * 90, r = [x, y, pw, ph];
        if (!o.nopill) {
            glass(c, look, r, 22 + Math.max(0, ph - 44) / 2, clamp(e * 2)); round(c, r, 32); c.save(); c.clip();
            const draw = (n, a) => { const v = s[PILLS[n]]; layer(c, v, x + (pw - v.at[2]) / 2, y + (ph - v.at[3]) / 2, a * clamp(e * 2)); if (n === 'music' || n === 'code') waves(c, look, v, x + (pw - v.at[2]) / 2, y + (ph - v.at[3]) / 2, t, a); };
            if (now !== was) draw(was, 1 - clamp(q * 2.5)); draw(now, now === was ? 1 : clamp((q - .35) * 2)); c.restore();
        }
        spots.pill = r; x += pw + gap;
    }
    const [a, y, f] = isle('apps', apps.at[2], 0); let n = 0;
    layer(c, apps, a, y, f, sp => {
        const mine = !sp.key.startsWith('dot:'), k = mine ? n++ : n, e = spring(t - (o.from ?? -9) - .25 - k * .05, .5, .2);
        const near = o.near !== undefined && mine ? Math.exp(-((((sp.at[0] + a + sp.at[2] / 2) - o.near) / 46) ** 2)) * (o.nearness ?? 1) : 0;
        const hop = o.hop && sp.key.includes(o.hop[0]) && mine ? Math.abs(Math.sin(clamp((t - o.hop[1]) / .9) * Math.PI * 2)) * 13 * (1 - clamp((t - o.hop[1]) / .9)) : 0;
        return { z: Math.max(0, e) * (1 + near * .42), y: -hop - near * 2, draw: own(look, sp, o.sign ?? {}, t) };
    });
    return spots;
}
/** Start has the sign of the program, not the picture from the layer; another app may get an icon of its own. */
function own(look, sp, o, t) {
    if (sp.key.startsWith('dot:')) return;
    if (sp.key.includes('start')) return (c, x, y, w, h) => sign(c, o.name ?? 'H2.rest', o.t ?? 0, x + w / 2, y + h / 2, w, TONES[o.tones ?? look]);
    return o.icon?.(sp);
}
function waves(c, look, v, x, y, t, a) {
    if (!v.wave) return;
    // The program rolls a long title along by itself, so it is not in the layer.
    c.save(); c.globalAlpha *= a; c.beginPath(); c.rect(x + 40, y, 88, 44); c.clip(); c.font = '600 12.5px "Segoe UI Variable Text","Segoe UI"'; c.textAlign = 'left'; c.fillStyle = rgba(sets[look].palette.text); c.fillText('Northern Lights', x + 51, y + 19); c.restore();
    const [wx, wy, w, h] = v.wave.at; c.save(); c.globalAlpha *= a; c.fillStyle = rgba(v.wave.colour);
    for (let i = 0; i < 5; i++) { const k = .25 + .75 * Math.abs(Math.sin(t * (5 + i * 1.3) + i * 1.7) * Math.sin(t * 2.3 + i)); round(c, [x + wx + i * w / 5, y + wy + h / 2 * (1 - k), 2.8, h * k], 2); c.fill(); } c.restore();
}

// ---- A made-up window: a page about a weekend ---------------------------------------------------
const PIN = [1622, 306];
function page(c, x, y, w) {
    const k = w / 1920; c.save(); c.translate(x, y); c.scale(k, k); c.beginPath(); c.rect(0, 0, 1920, 972); c.clip();
    c.fillStyle = '#f7f5f1'; c.fillRect(0, 0, 1920, 972);
    const t = (s, x, y, n, col = '#23262d', weight = 400, al = 'left') => { c.font = `${weight} ${n}px ${FONT}`; c.fillStyle = col; c.textAlign = al; c.fillText(s, x, y); };
    t(say('Weekend at the harbour', 'Выходные в порту'), 948, 122, 46, '#15171c', 650, 'center');
    c.save(); round(c, [120, 90, 560, 226], 22); c.clip(); c.drawImage(walls.coral.sharp, 0, 160, 1920, 775, 120, 90, 560, 226); c.restore();
    c.fillStyle = '#fff'; for (const r of [[120, 340, 560, 214], [700, 340, 500, 214], [120, 578, 560, 322], [700, 612, 1100, 288]]) { round(c, r, 22); c.fill(); }
    // A ticket.
    c.fillStyle = '#e4493f'; round(c, [170, 412, 100, 66], 12); c.fill(); c.fillStyle = '#fff'; for (const y of [412, 478]) { c.beginPath(); c.arc(240, y, 9, 0, 7); c.fill(); } c.fillRect(239, 426, 2, 38);
    t(say('Two tickets', 'Два билета'), 345, 426, 38, '#15171c', 650); t(say('Ferry, upper deck', 'Паром, палуба 2'), 345, 470, 28, '#6d7380'); t('48 €', 345, 516, 34, '#0a7f6f', 650);
    t('13:00', 948, 470, 92, '#15171c', 700, 'center'); t(say('North entrance', 'Северный вход'), 948, 512, 26, '#6d7380', 400, 'center');
    t(say('Card', 'Карта'), 164, 646, 30, '#6d7380'); t('0000 1111 2222', 338, 648, 44, '#15171c', 600);
    t(say('Paid', 'Оплачено'), 164, 742, 30, '#0a7f6f', 600); t(say('Receipt sent by e-mail', 'Чек отправлен на почту'), 164, 792, 28, '#6d7380'); t(say('Free cancellation until Friday', 'Бесплатная отмена до пятницы'), 164, 840, 28, '#6d7380');
    // A map, with the place marked.
    c.save(); round(c, [1240, 90, 560, 500], 22); c.clip(); c.fillStyle = '#dfe9dd'; c.fillRect(1240, 90, 560, 500);
    c.fillStyle = '#a9d3e6'; c.beginPath(); c.moveTo(1240, 440); c.bezierCurveTo(1400, 350, 1520, 540, 1800, 420); c.lineTo(1800, 600); c.lineTo(1240, 600); c.fill();
    c.strokeStyle = '#fff'; c.lineWidth = 14; for (const p of [[1240, 200, 1800, 260], [1400, 90, 1470, 420], [1680, 90, 1640, 440], [1240, 340, 1800, 180]]) { c.beginPath(); c.moveTo(p[0], p[1]); c.lineTo(p[2], p[3]); c.stroke(); } c.restore();
    c.fillStyle = '#e4493f'; c.beginPath(); c.arc(PIN[0], PIN[1], 24, 0, 7); c.fill(); c.fillStyle = '#fff'; c.beginPath(); c.arc(PIN[0], PIN[1], 9, 0, 7); c.fill();
    t(say('What to bring', 'Что взять с собой'), 750, 672, 34, '#15171c', 650);
    say([['A jacket', 'Tickets on the phone'], ['The blue folder', 'Sandwiches']], [['Куртку', 'Билеты в телефоне'], ['Синюю папку', 'Бутерброды']]).forEach((r, i) => r.forEach((s, j) => { c.strokeStyle = '#9aa1ad'; c.lineWidth = 3; round(c, [750 + j * 540, 698 + i * 110, 32, 32], 9); c.stroke(); t(s, 800 + j * 540, 724 + i * 110, 28); }));
    c.restore();
}
function windowed(c, r, a, body) {
    if (a <= .01) return; c.save(); c.globalAlpha *= clamp(a * 1.5); const z = mix(.94, 1, a); c.translate(r[0] + r[2] / 2, r[1] + r[3] / 2); c.scale(z, z); c.translate(-r[0] - r[2] / 2, -r[1] - r[3] / 2);
    const k = c.getTransform().a; c.save(); c.shadowColor = 'rgba(0,0,0,.5)'; c.shadowBlur = 46 * k; c.shadowOffsetY = 18 * k; c.fillStyle = '#202227'; round(c, r, 12); c.fill(); c.restore();
    round(c, r, 12); c.clip(); c.fillStyle = '#e9e6e0'; c.fillRect(r[0], r[1], r[2], 34);
    c.strokeStyle = '#555'; c.lineWidth = 1; const x = r[0] + r[2], y = r[1] + 17; c.beginPath(); c.moveTo(x - 100, y); c.lineTo(x - 90, y); c.rect(x - 62, y - 5, 10, 10); c.moveTo(x - 26, y - 5); c.lineTo(x - 16, y + 5); c.moveTo(x - 16, y - 5); c.lineTo(x - 26, y + 5); c.stroke();
    body(c, r[0], r[1] + 34, r[2], r[3] - 34); c.restore();
}
const DOC = [250, 156, 1100, 34 + 1100 * 972 / 1920];

/** The film of a quarter of a minute takes scenes from the others with a camera of its own, and says less. */
let ALT = null;

// ---- Words and camera ---------------------------------------------------------------------------
function words(t, from, to, title, sub, where = 'top', ink = [255, 255, 255]) {
    if (ALT) return;
    const q = spring(t - from, .7, .04), a = clamp((t - from) * 3) * (1 - smooth((t - to) / .3)); if (a <= 0 || t < from) return;
    g.save(); g.globalAlpha = a; const [cx, cy, big, small, gap] = { top: [OW / 2, 98, 60, 30, 48], middle: [OW / 2, 640, 120, 38, 72], centre: [OW / 2, 520, 64, 32, 54], side: [120, 500, 60, 30, 50] }[where], y = cy + (1 - q) * 34;
    g.textAlign = where === 'side' ? 'left' : 'center';
    g.shadowColor = `rgba(0,0,0,${.45 * ink[0] / 255})`; g.shadowBlur = 28; g.fillStyle = `rgb(${ink})`; g.font = `650 ${big}px ${FONT}`; title.split('\n').forEach((l, i, all) => g.fillText(l, cx, y - (all.length - 1 - i) * big * 1.15));
    g.font = `400 ${small}px ${FONT}`; g.fillStyle = `rgba(${ink},.86)`; sub.split('\n').forEach((l, i) => g.fillText(l, cx, y + gap + i * small * 1.35)); g.restore();
}
/** A word about what is on the screen, readable on anything. */
function chip(t, from, to, title, sub = '', y = 92) {
    if (ALT) return;
    const q = spring(t - from, .5, .08), a = clamp((t - from) * 5) * (1 - smooth((t - to) / .25)); if (t < from || a <= 0) return;
    g.save(); g.globalAlpha = a; g.textAlign = 'center'; g.font = `600 38px ${FONT}`; let w = g.measureText(title).width; g.font = `400 26px ${FONT}`; w = Math.max(w, sub ? g.measureText(sub).width : 0) + 84;
    const h = sub ? 118 : 78, r = [OW / 2 - w / 2, y - h / 2 + (1 - q) * 26, w, h]; g.shadowColor = 'rgba(0,0,0,.45)'; g.shadowBlur = 40; g.shadowOffsetY = 12; g.fillStyle = 'rgba(19,14,38,.88)'; round(g, r, 34); g.fill();
    g.shadowColor = 'transparent'; g.lineWidth = 1.5; g.strokeStyle = 'rgba(255,255,255,.16)'; round(g, r, 34); g.stroke();
    g.fillStyle = '#fff'; g.font = `600 38px ${FONT}`; g.fillText(title, OW / 2, r[1] + (sub ? 50 : 52)); if (sub) { g.fillStyle = 'rgba(255,255,255,.8)'; g.font = `400 26px ${FONT}`; g.fillText(sub, OW / 2, r[1] + 91); } g.restore();
}
/** Camera marks: [time, x and y of the middle, how close]. */
function camera(t, marks) {
    let i = 0; while (i < marks.length - 2 && t >= marks[i + 1][0]) i++;
    const a = marks[i], b = marks[i + 1] || a, q = b === a ? 1 : smooth((t - a[0]) / (b[0] - a[0]));
    const z = Math.exp(mix(Math.log(a[3]), Math.log(b[3]), q)), k = b[3] === a[3] ? q : (1 / z - 1 / a[3]) / (1 / b[3] - 1 / a[3]);
    return [mix(a[1], b[1], k), mix(a[2], b[2], k), z];
}
const WIDE = [W / 2, H / 2, 1];
function world(t, marks, look, draw) {
    marks = ALT ?? marks;
    let [x, y, z] = camera(t, marks); const vw = W / z / 2, vh = H / z / 2; x = clamp(x, vw, W - vw); y = clamp(y, vh, H - vh);
    const k = z * OW / W; g.save(); g.setTransform(k, 0, 0, k, OW / 2 - x * k, OH / 2 - y * k);
    g.imageSmoothingQuality = 'high'; g.drawImage(walls[look].sharp, 0, 0, W, H); draw(g); g.restore();
}

// ---- The scenes ---------------------------------------------------------------------------------
const at = (key, name, look = 'violet') => { const s = sets[look][key].spots.find(s => s.name === name); return s ? [s.at[0] + s.at[2] / 2, s.at[1] + s.at[3] / 2] : [0, 0]; };
const seat = (key, x) => { const v = sets.violet[key]; return [x ?? (W - v.at[2]) / 2, BAR - 14 - v.at[3]]; };
const SCENES = [
    ['intro', 4.6, t => {
        world(t, [[0, 800, 450, 1.12], [4.6, ...WIDE]], 'violet', c => bar(c, 'violet', t, { from: .5 }));
        g.save(); g.globalAlpha = 1 - smooth((t - 4.2) / .3); logo(g, t - .4, OW / 2, 372, 250, 2.5); g.restore(); words(t, .9, 4.2, 'Glide Island', say('A living bar for Windows 11', 'Живая панель для Windows 11'), 'middle');
    }],
    ['island', 9.4, t => {
        world(t, [[0, ...WIDE], [1.4, ...WIDE], [2.5, 800, 800, 2.5], [5.5, 800, 800, 2.5], [6.5, ...WIDE]], 'violet', c => {
            const [x, y] = seat('home'), v = sets.violet.home, q = inout(t, 6.3, 9.1, .6, .3);
            const s = bar(c, 'violet', t, { pill: [['code', -9], ['music', 2.3], ['toast', 3.6], ['timer', 5.0]], nopill: q > .02 });
            if (q > .02) {
                const p = s.pill, r = [mix(p[0], x, q), mix(p[1], y, q), mix(p[2], v.at[2], q), mix(p[3], v.at[3], q)];
                glass(c, 'violet', r, mix(22, 36, clamp(q))); c.save(); round(c, r, mix(22, 36, clamp(q))); c.clip(); layer(c, v, r[0] + (r[2] - v.at[2]) / 2, r[1] + r[3] - v.at[3], clamp((q - .4) * 2.2)); c.restore();
            }
            pointer(c, t, [[5.4, 1040, 640], [6.2, s.pill[0] + s.pill[2] / 2, 858, 1], [7.2, 560, 420], [8.6, x + 280, y + 170, 1], [9.3, x + 330, y + 210]]);
        });
        words(t, .15, 1.9, say('One island for everything', 'Один остров на всё'), say('Music, messages, timers and codes', 'Музыка, сообщения, таймеры и коды'));
        chip(t, 2.45, 3.5, say('Music with a live wave', 'Музыка с живой волной')); chip(t, 3.7, 4.9, say('A message comes, its neighbours stay', 'Пришло сообщение, соседи на месте')); chip(t, 5.1, 6.1, say('A timer counts down', 'Таймер идёт прямо на панели'));
        chip(t, 7.0, 9.0, say('A click opens the home panel', 'Щелчок открывает главную панель'), say('Player, timers, clipboard, notifications', 'Плеер, таймеры, скопированное, уведомления'));
    }],
    ['looks', 7.6, t => {
        const steps = [['violet', -9], ['coral', 1.9], ['mint', 3.3], ['light', 4.7]]; let i = 3; while (i && t < steps[i][1]) i--;
        const cam = [[0, ...WIDE], [1.7, ...WIDE], [6.2, 800, 500, 1.1], [7.5, ...WIDE]];
        const one = l => c => { const x = 60; panel(c, l, 'quick', x + 30, BAR - 14 - 492, t, .2, 7.2); panel(c, l, 'start', x + 440, BAR - 14 - 562, t, .3, 7.2); panel(c, l, 'calendar', x + 1106, BAR - 14 - 593, t, .4, 7.2); bar(c, l, t, { pill: [['music', -9]] }); };
        if (i) world(t, cam, steps[i - 1][0], one(steps[i - 1][0]));
        const q = i ? smooth((t - steps[i][1]) / 1.0) : 1; g.save();
        if (q < 1) { g.beginPath(); g.arc(OW / 2, OH, q * 1520, 0, 7); g.clip(); } world(t, cam, steps[i][0], one(steps[i][0])); g.restore();
        if (q < 1) { g.save(); g.beginPath(); g.arc(OW / 2, OH, q * 1520, 0, 7); g.lineWidth = 5; g.strokeStyle = `rgba(255,255,255,${.55 * (1 - q)})`; g.stroke(); g.restore(); }
        words(t, .15, 7.1, say('Your colours, your shape', 'Ваш цвет, ваша форма'), say('Dark, light and any accent', 'Тёмная тема, светлая и любой акцент'), 'top', [255, 255, 255].map((v, k) => Math.round(mix(v, [30, 24, 60][k], smooth((t - 5.0) / .5)))));
    }],
    ['start', 6.4, t => {
        const typed = clamp(Math.floor((t - 2.1) / .13), 0, 8), [x, y] = seat('start'), key = ['start', 'search:t', 'search:ti', 'search:tim', 'search:time', 'search:timer', 'search:timer ', 'search:timer 1', 'search:timer 10'][typed];
        const spot = [x + 300, y + 44];
        world(t, [[0, ...WIDE], [1.9, ...WIDE], [3.0, 800, 470, 1.75], [5.2, 800, 470, 1.75], [6.2, ...WIDE]], 'violet', c => {
            const s = bar(c, 'violet', t, { hop: ['start', .35], pill: [['code', -9], ['timer', 5.0]] });
            if (typed) { const v = sets.violet[key], q = 1 - smooth((t - 5.0) / .3), p = [(W - v.at[2]) / 2, y]; if (q > .01) { c.save(); c.globalAlpha = q; glass(c, 'violet', [...p, v.at[2], v.at[3]], 36); layer(c, v, ...p); c.restore(); } }
            else panel(c, 'violet', 'start', x, y, t, .5, 9);
            pointer(c, t, [[0, 1000, 700], [.4, s.apps[0] + 27, 858, 1], [1.7, ...spot, 1], [2.2, spot[0] + 60, spot[1] + 40]]);
        });
        words(t, .15, 1.9, say('Start that understands you', '«Пуск», который понимает'), say('Programs, files, sums, commands', 'Программы, файлы, расчёты, команды')); chip(t, 3.0, 5.9, say('Type “timer 10”', 'Наберите «timer 10»'), say('Enter, and it is on the island', 'Enter, и таймер уже на острове'));
    }],
    ['tasks', 7.2, t => {
        const [x, y] = [860, BAR - 14 - 730], find = 'widget-system';
        world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, x + 280, y + 210, 2.1], [3.9, x + 280, y + 210, 2.1], [4.8, x + 280, y + 500, 1.9], [6.1, x + 280, y + 500, 1.9], [7.0, ...WIDE]], 'violet', c => {
            const s = bar(c, 'violet', t); panel(c, 'violet', find, x, y, t, .45, 6.8, { crop: 1 });
            pointer(c, t, [[0, 900, 620], [.4, s['bar/memory'][0] + 70, 858, 1], [2.2, x + 150, y + 150], [3.4, x + 420, y + 160], [4.6, x + 300, y + 440], [5.6, x + 210, y + 470], [6.6, x + 280, y + 520]]);
        });
        words(t, .15, 1.9, say('A task manager\nof its own', 'Свой\nдиспетчер задач'), say('Load, search,\nend a task in two clicks', 'Нагрузка, поиск,\nснятие задачи в два клика'), 'side'); chip(t, 2.7, 4.0, say('Processor, memory, disk, network', 'Процессор, память, диск и сеть'), '', 990); chip(t, 4.6, 6.4, say('What loads the computer', 'Видно, что нагружает компьютер'));
    }],
    ['magnifier', 10.8, all => {
        // First the pointer that grows, then the glass.
        const t = all - 3.4, big = inout(all, 1.75, 2.9, .3, .3), wag = all > 1.5 && all < 2.75;
        const p0 = [560, 470], shake = t > 1.9 && t < 2.75, open = inout(t, 2.6, 6.6, .45, .25);
        let x, y; if (t < 1.9) { const q = smooth((all - .3) / 1.1), u = smooth((t - .3) / 1.2); x = mix(mix(1150, 760, q), p0[0], u); y = mix(mix(690, 560, q), p0[1], u); if (wag) x += Math.sin((all - 1.5) * 34) * 80 * Math.sin((all - 1.5) / 1.25 * Math.PI); } else { x = p0[0]; y = p0[1]; }
        if (shake) x += Math.sin((t - 1.9) * 37) * 70 * Math.sin((t - 1.9) / .85 * Math.PI);
        if (t > 3.4) { const q = smooth((t - 3.4) / 1.3), r = smooth((t - 5.0) / 1.1), f = DOC[2] / 1920; x = mix(mix(p0[0], DOC[0] + 948 * f, q), DOC[0] + PIN[0] * f, r); y = mix(mix(p0[1], DOC[1] + 34 + 440 * f, q), DOC[1] + 34 + PIN[1] * f, r); }
        const scene = c => { bar(c, 'violet', t); windowed(c, DOC, spring(all - .15, .5, .06), (c, a, b, w) => page(c, a, b, w)); };
        const cam = [[0, ...WIDE], [2.8, ...WIDE], [3.6, 800, 470, 1.35], [6.2, 800, 470, 1.35], [7.2, ...WIDE]];
        world(t, cam, 'violet', c => {
            scene(c);
            if (open > .02) {
                const R = 128 * open, z = mix(1, 2.6, clamp(open)); c.save(); const k = c.getTransform().a;
                c.save(); c.shadowColor = 'rgba(0,0,0,.55)'; c.shadowBlur = 40 * k; c.shadowOffsetY = 14 * k; c.beginPath(); c.arc(x, y, R, 0, 7); c.fillStyle = '#222'; c.fill(); c.restore();
                c.beginPath(); c.arc(x, y, R, 0, 7); c.clip(); c.translate(x, y); c.scale(z, z); c.translate(-x, -y); c.drawImage(walls.violet.sharp, 0, 0, W, H); scene(c); c.restore();
                const f = c.createLinearGradient(x - R, y - R, x + R, y + R); f.addColorStop(0, 'rgba(255,255,255,.95)'); f.addColorStop(.5, 'rgba(255,255,255,.35)'); f.addColorStop(1, 'rgba(255,255,255,.8)');
                c.beginPath(); c.arc(x, y, R - 1.5, 0, 7); c.lineWidth = 3; c.strokeStyle = f; c.stroke();
            }
            c.save(); c.globalAlpha = clamp((all - .2) * 5) * clamp((7.3 - t) * 6); cursor(c, x, y, 1.3 * (1 + 2 * big)); c.restore();
        });
        words(all, .15, 1.5, say('Lost the pointer?', 'Потеряли курсор?'), say('Shake the mouse', 'Встряхните мышь')); chip(all, 1.7, 3.6, say('1. The pointer grows', '1. Курсор становится большим'), say('As on a Mac', 'Как на Mac')); chip(all, 4.9, 6.7, say('2. Or a magnifier opens', '2. Или открывается лупа'), say('Which of them, you choose in the settings', 'Вариант выбирается в настройках')); chip(t, 3.5, 6.2, say('Anything small, up close', 'Мелкое становится крупным'), say('It closes when the mouse rests', 'Закроется сама, когда мышь остановится'));
    }],
    ['snip', 13.2, t => {
        const inner = [DOC[0], DOC[1] + 34, DOC[2], DOC[3] - 34], sel = [inner[0] + 40, inner[1] + 14, inner[2] - 80, inner[3] - 30];
        const q = smooth((t - 1.7) / 1.1), step = [3.6, 4.3, 5.0, 5.7, 6.4, 7.1, 7.8].filter(s => t >= s).length, shot = spring(t - 3.0, .6, .08);
        world(t, [[0, ...WIDE], [3.3, ...WIDE], [4.2, 800, 380, 1.35], [6.4, 800, 380, 1.35], [7.6, 800, 610, 1.5], [8.5, 800, 610, 1.5], [9.3, 650, 640, 1.85], [12.0, 650, 640, 1.85], [13.1, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); if (t < 3.5) windowed(c, DOC, spring(t - .1, .5, .05), (c, a, b, w) => page(c, a, b, w));
            const r = [sel[0], sel[1], sel[2] * q, sel[3] * q];
            if (t > 1.3 && t < 3.0) {
                const a = clamp((t - 1.3) * 5); c.save(); c.beginPath(); c.rect(0, 0, W, H); if (q > 0) c.roundRect(...r, 6); c.fillStyle = `rgba(0,0,0,${.48 * a})`; c.fill('evenodd');
                if (q > 0) { c.strokeStyle = '#fff'; c.lineWidth = 2; round(c, r, 6); c.stroke(); } c.restore();
            }
            if (shot > .01) {
                const chosen = [9.1, 9.6, 9.85, 10.1, 10.3].filter(s => t >= s).length, im = chosen ? pics.pick[chosen - 1] : pics.snip[step], h = 700, w = h * im.width / im.height, a = 1 - smooth((t - 12.6) / .35), z = mix(.86, 1, shot);
                c.save(); c.globalAlpha = clamp(shot * 1.6) * a; c.translate(800, 445); c.scale(z, z); const k = c.getTransform().a;
                c.save(); c.shadowColor = 'rgba(0,0,0,.6)'; c.shadowBlur = 60 * k; c.shadowOffsetY = 20 * k; c.fillStyle = '#15161a'; round(c, [-w / 2, -h / 2, w, h], 12); c.fill(); c.restore();
                round(c, [-w / 2, -h / 2, w, h], 12); c.clip(); c.drawImage(im, -w / 2, -h / 2, w, h); c.restore();
            }
            const f = 1 - clamp((t - 3.0) / .35); if (t > 3.0 && f > 0) { c.fillStyle = `rgba(255,255,255,${.5 * f})`; c.fillRect(0, 0, W, H); }
            pointer(c, t, [[.9, 980, 700], [1.7, sel[0], sel[1], 1], [2.8, sel[0] + sel[2], sel[1] + sel[3], 1], [3.6, 940, 420]]);
            // Words are chosen right in the picture, and copied.
            pointer(c, t, [[8.4, 700, 660], [9.4, 414, 561, 1], [9.95, 500, 561], [10.5, 588, 562], [11.3, 801, 762, 1], [12.3, 830, 700]]);
        });
        words(t, .15, 1.6, say('Screenshots with an editor', 'Скриншотер с редактором'), say('Arrows, numbers, blur, search by picture, and text you can select', 'Стрелки, номера, размытие, поиск по картинке и текст, который можно выделить')); chip(t, 4.0, 7.9, say('Arrows, boxes, numbers, blur', 'Стрелки, рамки, номера, размытие'), '', 990); chip(t, 9.1, 12.2, say('Text in the picture can be copied', 'Текст на снимке можно скопировать'));
    }],
    ['clean', 6.0, t => {
        const [x, y] = [348, BAR - 14 - 680];
        world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, x + 600, y + 250, 1.9], [4.9, x + 600, y + 250, 1.9], [5.8, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); panel(c, 'violet', 'settings-clean', x, y, t, .1, 5.6, { crop: 1 });
            pointer(c, t, [[1.4, 900, 700], [2.9, x + 780, y + 330], [3.6, x + 780, y + 400], [4.5, x + CLEAN[0], y + CLEAN[1], 1], [5.2, x + CLEAN[0] - 40, y + CLEAN[1] + 70]]);
        });
        words(t, .15, 1.9, say('Cleaning', 'Очистка'), say('Caches, temporary files, crash reports', 'Кэши, временные файлы, отчёты о сбоях')); chip(t, 2.8, 5.2, say('First it shows how much can be freed', 'Сначала видно, сколько освободится'), '', 990);
    }],
    ['widgets', 6.8, t => {
        const y = BAR - 14; world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, 560, 480, 1.6], [4.0, 560, 480, 1.6], [5.1, 1240, 680, 1.9], [6.0, 1240, 680, 1.9], [6.7, ...WIDE]], 'violet', c => {
            panel(c, 'violet', 'weather-big', 150, y - 640, t, .15, 6.5, { crop: 1 }); panel(c, 'violet', 'widget-charge-color', 1070, y - 280, t, .35, 6.5); bar(c, 'violet', t, { charge: 1 });
        });
        words(t, .15, 1.6, say('Weather, air, charge of devices', 'Погода, воздух, заряд устройств'), 'Logitech, SteelSeries, ASUS ROG, Razer, Corsair, HyperX, Elgato', 'top'); chip(t, 2.7, 4.0, say('Forecast, wind, quality of the air', 'Прогноз, ветер, качество воздуха'), '', 990); chip(t, 4.9, 6.2, say('Headset, mouse, gamepad', 'Наушники, мышь, геймпад'), say('Green, yellow, red', 'Зелёный, жёлтый, красный'));
    }],
    ['end', 5.0, t => {
        const list = [['home', 40, 40], ['weather-big', 920, 20], ['widget-system', 1790, 60], ['settings-look', -330, 640], ['clips', 620, 660], ['start', 1470, 820], ['quick', -400, 110], ['calendar', 2380, 160], ['switcher:1', 280, 1270]];
        const z = mix(1.15, .62, smooth(t / 3.2)); g.save(); g.fillStyle = '#000'; g.fillRect(0, 0, OW, OH); g.drawImage(walls.violet.blur, -60, -30, OW + 120, OH + 60);
        g.translate(OW / 2, OH / 2); g.rotate(-.10); g.scale(z, z); g.translate(-1170, -880 - t * 12);
        list.forEach(([k, x, y], i) => { const v = sets.violet[k], e = spring(t - i * .06, .6, .08); if (e <= .01) return; g.save(); g.globalAlpha = clamp(e * 1.5); g.translate(x, y + (1 - e) * 80); const p = sets.violet.palette; g.fillStyle = rgba([...p.bottom.slice(0, 3), .82]); round(g, [0, 0, v.at[2], v.at[3]], 36); g.fill(); g.strokeStyle = rgba(p.rim); g.stroke(); g.clip(); layer(g, v, 0, 0); g.restore(); });
        g.restore(); const d = smooth((t - 1.7) / .8); g.fillStyle = `rgba(12,8,30,${.72 * d})`; g.fillRect(0, 0, OW, OH);
        logo(g, t - 1.9, OW / 2, 372, 230, 1.6); words(t, 2.0, 9, 'Glide Island', say('Free and open. A modification of Smooth by fursonek', 'Бесплатно и с открытым кодом. Модификация Smooth от fursonek'), 'middle');
        const out = smooth((t - 4.6) / .4); if (out > 0) { g.fillStyle = `rgba(0,0,0,${out})`; g.fillRect(0, 0, OW, OH); }
    }],
];
// ---- More scenes -------------------------------------------------------------------
/** The six dots by which islands put together are moved. */
function dots(c, x, on, a) {
    c.save(); c.globalAlpha *= a; c.fillStyle = rgba(sets.violet.palette[on ? 'accent' : 'dim']);
    for (let k = 0; k < 6; k++) { c.beginPath(); c.arc(x + (k % 2) * 4.5 - 2.25, BAR + 22 + (k >> 1) * 4.5 - 4.5, on ? 1.8 : 1.3, 0, 7); c.fill(); } c.restore();
}
const EXTRA = {
    groups: t => {
        const s = sets.violet, w = k => s[k].at[2], net = w('bar/status'), clock = w('bar/clock'), cpu = w('bar/cpu'), pill = w('bar/pill'), apps = w('bar/apps');
        const all = net + clock + 6, x0 = (W - (all + cpu + pill + apps + 36)) / 2, mid = BAR + 22;
        // One is dropped onto the other; then both are taken by the dots, over their neighbours, and let go.
        const TAKE = 1.1, DROP = 2.1, HOLD = 3.0, LET = 5.0, one = spring(t - DROP, .45, .1), after = spring(t - LET, .5, .08);
        const go = smooth((t - TAKE) / .75), far = smooth((t - HOLD - .1) / 1.5);
        const gx = mix(x0 + 554 * far, x0 + cpu + pill + 24, after), gy = BAR - 26 * far * (1 - after);
        world(t, [[0, ...WIDE], [.9, 800, 740, 1.28], [5.3, 800, 740, 1.28], [6.2, ...WIDE]], 'violet', c => {
            const isle = (k, x, y = BAR) => { glass(c, 'violet', [x, y, w(k), 44], 22); layer(c, s[k], x, y, 1, sp => ({ draw: own('violet', sp, {}, t) })); };
            isle('bar/cpu', mix(x0 + all + 12, x0, after)); isle('bar/pill', mix(x0 + all + cpu + 24, x0 + cpu + 12, after)); waves(c, 'violet', s['bar/pill'], mix(x0 + all + cpu + 24, x0 + cpu + 12, after), BAR, t, 1); isle('bar/apps', x0 + all + cpu + pill + 36);
            const centre = gx + all / 2, line = t > HOLD && t < LET ? (centre > x0 + all + cpu + 24 + pill / 2 ? x0 + all + cpu + pill + 30 : centre > x0 + all + 12 + cpu / 2 ? x0 + all + cpu + 18 : 0) : 0;
            glass(c, 'violet', [gx, gy, mix(net, all, one), 44], 22);
            layer(c, s['bar/status'], gx + 6 * one, gy);
            const cx = mix(x0 + net + 12, x0 + net / 2 - clock / 2 + 20, go), cy = BAR - 18 * Math.sin(go * Math.PI / 2);
            if (one < .02) {
                if (go > .75) { c.lineWidth = 2; c.strokeStyle = rgba(s.palette.accent); round(c, [x0 - 1, BAR - 1, net + 2, 46], 23); c.stroke(); }
                isle('bar/clock', cx, cy);
            } else {
                layer(c, s['bar/clock'], gx + 6 + net, gy, clamp(one * 1.5)); c.fillStyle = rgba(s.palette.text, .18 * clamp(one)); c.fillRect(gx + 6 + net, gy + 14, 1, 16);
                c.save(); c.translate(0, gy - BAR); dots(c, gx + 9.5, t > HOLD && t < LET, clamp((t - HOLD + .45) * 5) * (1 - clamp((t - LET - .5) * 4))); c.restore();
            }
            if (line) { c.fillStyle = rgba(s.palette.accent); round(c, [line - 1.5, BAR + 4, 3, 36], 1.5); c.fill(); }
            const hold = [x0 + 11, mid + 5];
            if (t < DROP + .1) pointer(c, t, [[.3, 760, 640], [TAKE, x0 + net + 12 + clock / 2, mid, 1], [TAKE + .75, x0 + net / 2 + 20, mid - 18], [DROP, x0 + net / 2 + 20, mid - 18, 1], [DROP + .4, x0 + net / 2, mid - 30]]);
            else if (t < HOLD + .1) pointer(c, t, [[DROP - .3, x0 + net / 2 + 20, mid - 18], [HOLD, ...hold, 1], [HOLD + .4, ...hold]]);
            else if (t < LET) { c.save(); cursor(c, gx + 11, gy + 27, 1, .6); c.restore(); }
            else pointer(c, t, [[LET - .4, x0 + 563, mid - 26], [LET, x0 + 563, mid - 26, 1], [LET + 1.1, x0 + 700, mid - 150]]);
        });
        words(t, .15, 2.3, say('Islands go together', 'Острова соединяются'), say('Drop one onto another', 'Перетащите один на другой'));
        words(t, 2.75, 5.9, say('Move the whole group by its dots', 'Вся группа едет за точки'), say('A line shows its place, the others wait', 'Черта показывает место, соседи ждут'));
    },
    notes: t => {
        world(t, [[0, ...WIDE], [1.4, ...WIDE], [4.4, 800, 500, 1.18]], 'violet', c => {
            bar(c, 'violet', t); const [x, y] = seat('planner-reminders');
            panel(c, 'violet', 'planner-reminders', x - 200, y - 40, t, .15, 9); panel(c, 'violet', 'planner-note', x + 230, y + 10, t, .7, 9);
        });
        words(t, .15, 4.2, say('Notes and reminders', 'Заметки и напоминания'), say('A reminder can even shut the computer down', 'Напоминание может даже выключить компьютер'));
    },
};
/** One island taken out of its group again. */
EXTRA.apart = t => {
    const s = sets.violet, w = k => s[k].at[2], net = w('bar/status'), clock = w('bar/clock'), cpu = w('bar/cpu'), pill = w('bar/pill'), apps = w('bar/apps'), all = net + clock + 6, mid = BAR + 22;
    const a0 = (W - (all + cpu + pill + apps + 36)) / 2, b0 = (W - (net + clock + cpu + pill + apps + 48)) / 2, TAKE = 1.0, DROP = 2.7;
    const go = smooth((t - TAKE) / 1.4), q = spring(t - DROP, .5, .08), off = spring(t - TAKE - .15, .4, .08);
    const cx = mix(mix(a0 + cpu + pill + 24 + 6 + net, a0 - clock * .35, go), b0, q), cy = BAR - 30 * smooth((t - TAKE) / .4) * (1 - q);
    world(t, [[0, ...WIDE], [.8, 700, 740, 1.28], [3.0, 700, 740, 1.28], [3.8, ...WIDE]], 'violet', c => {
        const isle = (k, x) => { glass(c, 'violet', [x, BAR, w(k), 44], 22); layer(c, s[k], x, BAR, 1, sp => ({ draw: own('violet', sp, {}, t) })); };
        const x1 = mix(a0, b0 + clock + 12, q); isle('bar/cpu', x1); isle('bar/pill', x1 + cpu + 12); waves(c, 'violet', s['bar/pill'], x1 + cpu + 12, BAR, t, 1);
        const g0 = x1 + cpu + pill + 24; glass(c, 'violet', [g0, BAR, mix(all, net, off), 44], 22); layer(c, s['bar/status'], g0 + 6 * (1 - off), BAR); isle('bar/apps', mix(a0 + all + cpu + pill + 36, b0 + clock + cpu + pill + net + 48, q));
        if (t > TAKE + .5 && t < DROP) { c.fillStyle = rgba(s.palette.accent); round(c, [a0 - 8, BAR + 4, 3, 36], 1.5); c.fill(); }
        if (t > TAKE) glass(c, 'violet', [cx, cy, clock, 44], 22, off); layer(c, s['bar/clock'], cx, cy);
        if (t < TAKE + .1) pointer(c, t, [[.2, 700, 660], [TAKE, a0 + cpu + pill + 30 + net + clock / 2, mid, 1], [TAKE + .4, a0 + cpu + pill + 30 + net + clock / 2, mid]]);
        else if (t < DROP) { c.save(); cursor(c, cx + clock / 2, cy + 22, 1, .6); c.restore(); } else pointer(c, t, [[DROP - .4, cx + clock / 2, mid - 8], [DROP, a0 + clock * .15, mid - 8, 1], [DROP + 1, 520, 640]]);
    });
    words(t, .15, 3.6, say('And come apart again', 'И так же разъединяются'), say('Any of them, with the mouse', 'Любой остров, просто мышью'));
};
/** The islands on their way from the foot of the screen to its edges: `go` for each, `hid` for each edge. */
function around(c, t, go, hid) {
    const s = sets.violet, u = k => s[`bar-upright/${k}`], names = ['memory', 'status', 'clock', 'pill', 'apps'], ws = names.map(k => s[`bar/${k}`].at[2]);
    let x = (W - ws.reduce((a, b) => a + b + 12, -12)) / 2; const spots = {};
    const to = { memory: ['system', 8, 60, 'left'], status: ['status', 8, H - 60 - 86 - 8 - 133, 'left'], clock: ['clock', 8, H - 60 - 86, 'left'], pill: ['pill', (W - s['bar/pill'].at[2]) / 2, 8, 'top'], apps: ['apps', W - 52, (H - 434) / 2, 'right'] };
    const boxes = names.map((k, i) => { const [n, tx, ty, rim] = to[k], v = u(n), q = smooth(go(k)), h = hid(rim), arc = -Math.sin(q * Math.PI) * 60, b = [mix(x, tx, q) + (rim === 'left' ? -64 : rim === 'right' ? 64 : 0) * h, mix(BAR, ty, q) + arc + (rim === 'top' ? -64 : 0) * h, mix(ws[i], v.at[2], q), mix(44, v.at[3], q)]; x += ws[i] + 12; return [k, v, q, b]; });
    for (const [k, v, q, b] of boxes) {
        const flat = s[`bar/${k}`], over = sp => ({ draw: own('violet', sp, {}, t) }); glass(c, 'violet', b, 22); c.save(); round(c, b, 22); c.clip();
        const put = (l, a) => { layer(c, l, b[0] + (b[2] - l.at[2]) / 2, b[1] + (b[3] - l.at[3]) / 2, a, over); if (l.wave) waves(c, 'violet', l, b[0] + (b[2] - l.at[2]) / 2, b[1] + (b[3] - l.at[3]) / 2, t, a); };
        if (k === 'pill') put(flat, 1); else { put(flat, 1 - clamp(q * 2.4)); put(v, clamp(q * 2.4 - 1.4)); }
        c.restore(); spots[k] = b;
    }
    return spots;
}
EXTRA.edges = t => {
    const T = { apps: 1.0, memory: 2.5, status: 2.75, clock: 2.95, pill: 3.2 };
    world(t, [[0, ...WIDE], [9, ...WIDE]], 'violet', c => {
        const b = around(c, t, k => (t - T[k]) / 1.1, () => 0), a = b.apps;
        if (t < 1.02) pointer(c, t, [[.2, 900, 600], [.95, a[0] + 22, a[1] + 22, 1], [1.4, a[0] + 22, a[1] + 22]]); else if (t < 2.1) { c.save(); cursor(c, a[0] + 22, a[1] + 26, 1, .6); c.restore(); } else pointer(c, t, [[1.8, W - 30, 259], [2.1, W - 30, 259, 1], [3.2, 1250, 520], [4.6, 1000, 560]]);
    });
    words(t, .15, 4.5, say('Put them at any edge', 'Ставьте к любому краю'), say('Of any screen, upright at the sides', 'Любого экрана: по бокам острова встают вертикально'), 'centre');
};
EXTRA.hide = t => {
    const back = { left: [1.9, 3.1], right: [3.9, 5.1], top: [5.9, 7.0] };
    world(t, [[0, ...WIDE], [9, ...WIDE]], 'violet', c => {
        around(c, t, () => 1, rim => { const gone = smooth((t - .55) / .5), [a, b] = back[rim]; return gone * (1 - clamp(spring(t - a, .4, .06)) * (1 - smooth((t - b) / .4))); });
        // The edge that was touched lights up for a moment.
        for (const [rim, [a]] of Object.entries(back)) { const l = clamp((t - a + .15) * 6) * (1 - smooth((t - a - .15) / .4)); if (l > 0) { c.fillStyle = `rgba(190,170,255,${.8 * l})`; rim === 'top' ? c.fillRect(W / 2 - 110, 0, 220, 3) : c.fillRect(rim === 'left' ? 0 : W - 3, H / 2 - 110, 3, 220); } }
        pointer(c, t, [[.3, 800, 640], [1.0, 700, 600], [1.8, 6, 450], [2.8, 30, 470], [3.8, W - 8, 450], [4.8, W - 34, 470], [5.8, 800, 4], [6.7, 810, 30], [7.6, 860, 560]]);
    });
    words(t, .15, 7.4, say('Hide them', 'Спрячьте их'), say('Touch the edge, and they come back', 'Коснитесь края, и острова появятся'), 'centre');
};
EXTRA.signs = t => {
    const picks = [[1.3, 'H1', 1], [2.6, 'H3', 0], [3.9, 'H2', 0]], tints = [[4.9, 'dusk'], [5.6, 'ocean'], [6.3, 'sunset']], cards = ['H1', 'H2', 'H3'], X = i => 800 + (i - 1) * 270, Y = 380;
    const now = picks.filter(p => t >= p[0]).pop() ?? [-9, 'H2', 0], tone = tints.filter(p => t >= p[0]).pop()?.[1] ?? 'violet', move = n => { const p = picks.filter(p => p[1] === n && t >= p[0]).pop(), d = p && (t - p[0]) * 1000; return p && d < 1500 ? [`${n}.open${p[2]}`, d < 900 ? d * .75 : Math.max(0, 1 - (d - 900) / 600) * 675] : [`${n}.appear`, Math.max(0, t - .35 - cards.indexOf(n) * .12) * 800]; };
    const ICON = 7.6, tile = (tones, name) => (c, x, y, w, h) => { const q = spring(t - ICON, .5, .25), k = w * mix(.4, 1, q); const f = c.createLinearGradient(x, y, x + w, y + h); TONES[tones].forEach((v, i) => f.addColorStop(i / 2, v)); c.fillStyle = f; round(c, [x + (w - k) / 2, y + (h - k) / 2, k, k], k * .27); c.fill(); sign(c, name, 0, x + w / 2, y + h / 2, k * .74, TONES.white); };
    world(t, [[0, ...WIDE], [6.9, ...WIDE], [7.5, 960, 800, 2.1], [9.0, 960, 800, 2.1], [9.6, ...WIDE]], 'violet', c => {
        const out = 1 - smooth((t - 6.8) / .35);
        const spots = bar(c, 'violet', t, { pill: [['music', -9]], sign: { name: now[1] === 'H2' && now[0] < 0 ? 'H2.rest' : move(now[1])[0], t: now[0] < 0 ? 0 : move(now[1])[1], tones: tone }, icon: 1 });
        const seatOf = sets.violet['bar/apps'].sprites.filter(sp => !sp.key.startsWith('dot:')), swap = seatOf.find(sp => sp.key.includes('Notes')) ?? seatOf[seatOf.length - 3];
        const at2 = [spots.apps[0] + swap.at[0], spots.apps[1] + swap.at[1], swap.at[2], swap.at[3]];
        if (t > ICON) { c.save(); round(c, [at2[0] - 1, at2[1] - 1, at2[2] + 2, at2[3] + 2], 9); c.clip(); c.drawImage(walls.violet.blur, 0, 0, W, H); const p = sets.violet.palette; c.fillStyle = rgba(p.bottom); c.fillRect(at2[0] - 1, at2[1] - 1, at2[2] + 2, at2[3] + 2); c.restore(); tile('sunset', 'H1.rest')(c, ...at2); }
        if (out > .01) { c.save(); c.globalAlpha = out;
            cards.forEach((n, i) => { const e = spring(t - .15 - i * .1, .55, .12); if (e <= .01) return; const w = 230 * mix(.85, 1, e), r = [X(i) - w / 2, Y - w / 2, w, w]; glass(c, 'violet', r, 40, clamp(e * 1.6)); if (now[1] === n) { c.lineWidth = 2.5; c.strokeStyle = TONES[tone][1]; round(c, r, 40); c.stroke(); } sign(c, ...move(n), X(i), Y, 150, TONES[tone], clamp(e * 1.6)); });
            ['violet', 'dusk', 'ocean', 'sunset', 'mint'].forEach((n, i) => { const e = spring(t - .5 - i * .05, .5, .2), x = 800 + (i - 2) * 58; if (e <= .01) return; const f = c.createLinearGradient(x - 16, 560 - 16, x + 16, 560 + 16); TONES[n].forEach((v, k) => f.addColorStop(k / 2, v)); c.fillStyle = f; c.beginPath(); c.arc(x, 560, 17 * e, 0, 7); c.fill(); if (n === tone) { c.lineWidth = 2; c.strokeStyle = '#fff'; c.beginPath(); c.arc(x, 560, 22, 0, 7); c.stroke(); } }); c.restore(); }
        pointer(c, t, [[.7, 980, 660], [1.3, X(0) + 20, Y + 40, 1], [2.6, X(2) + 10, Y + 40, 1], [3.9, X(1) + 10, Y + 40, 1], [4.9, 744, 562, 1], [5.6, 802, 562, 1], [6.3, 860, 562, 1], [7.55, at2[0] + 14, at2[1] + 16, 1], [9.0, at2[0] + 40, at2[1] - 40]]);
    });
    words(t, .15, 6.7, say('Choose your sign', 'Выберите свой знак'), say('Three signs, their movements and colours', 'Три знака, их движения и цвета')); chip(t, 7.7, 9.3, say('Any app can have an icon of its own', 'Иконку любой программы можно сменить'));
};
EXTRA.clips = t => {
    const [x, y] = seat('clips'), h = sets.violet.clips.at[3];
    world(t, [[0, ...WIDE], [1.7, ...WIDE], [2.7, x + 300, y + 230, 1.7], [4.4, x + 300, y + 230, 1.7], [5.3, ...WIDE]], 'violet', c => { bar(c, 'violet', t); panel(c, 'violet', 'clips', x, y, t, .15, 5.1, { crop: 1 }); pointer(c, t, [[.8, 900, 700], [2.4, x + 240, y + 190], [3.6, x + 250, y + 290], [4.8, x + 300, y + h - 120]]); });
    words(t, .15, 1.6, say('All you have copied', 'Всё, что вы скопировали'), say('Texts, pictures, files', 'Тексты, картинки, файлы')); chip(t, 2.6, 4.9, say('Search, and pin what you need', 'Ищите и закрепляйте нужное'), say('Sign-in codes are not written to the disk', 'Коды входа не пишутся на диск'), 970);
};

/** One picture of a panel after another in the same glass, which grows and shrinks from its foot: [from when, view]. */
function stages(c, x, foot, t, list) {
    let i = list.length - 1; while (i && t < list[i][0]) i--; const now = sets.violet[list[i][1]], was = sets.violet[list[Math.max(0, i - 1)][1]], q = i ? spring(t - list[i][0], .45, .05) : 1, a = i ? clamp((t - list[i][0]) / .14) : 1;
    const r = [x, foot - mix(was.at[3], now.at[3], q), now.at[2], mix(was.at[3], now.at[3], q)]; glass(c, 'violet', r, now.radius); c.save(); c.beginPath(); c.rect(r[0], r[1], r[2], r[3] - 18); c.clip();
    if (a < 1) layer(c, was, r[0], r[1]); layer(c, now, r[0], r[1], a); c.restore(); return r;
}
EXTRA.bento = t => {
    const [x, y] = seat('start'), foot = BAR - 14, word = say('Work', 'Работа'), typed = clamp(Math.floor((t - 3.6) / .13) + 1, 0, word.length), P = 1.7, ADD = 2.6, OK = 4.9, DOT = 5.5, INK = 6.4, LIFT = 7.0, DROP = 7.9, LIFT2 = 8.3, DROP2 = 9.0, DONE = 9.9;
    const list = [[-9, 'start'], [P, 'start-make-edit'], [ADD, `start-make-name-${typed}`], [OK, 'start-make-named'], [INK, 'start-make-tinted'], [LIFT, 'start-make-none-away'], [DROP - .35, 'start-make-none-over'], [DROP, 'start-make-one'], [LIFT2, 'start-make-one-away'], [DROP2 - .35, 'start-make-one-over'], [DROP2, 'start-make-two'], [DONE, 'start-make-done']];
    const from = [x + 70, y + 382], into = [[x + 78, y + 208], [x + 176, y + 208]];
    world(t, [[0, ...WIDE], [.7, ...WIDE], [1.6, 800, y + 262, 1.6], [10.9, 800, y + 262, 1.6], [11.7, ...WIDE]], 'violet', c => {
        bar(c, 'violet', t); if (t < 1.5) panel(c, 'violet', 'start', x, y, t, .3, 99); else stages(c, x, foot, t, list);
        for (const [a, b, k, n] of [[LIFT, DROP, 'none', 0], [LIFT2, DROP2, 'one', 1]]) if (t >= a && t < b + .12) {
            const q = smooth((t - a) / (b - a - .08)), v = sets.tile[`start-make-${k}-tile`], z = v.pic.width / v.at[2]; c.save(); c.globalAlpha *= 1 - clamp((t - b) / .12);
            c.drawImage(v.pic, 514 * z, 383 * z, 92 * z, 92 * z, mix(from[0], into[n][0], q) - 46, mix(from[1], into[n][1], q) - 46 - Math.sin(q * Math.PI) * 14, 92, 92); c.restore();
        }
        const m = sets.violet['menu-make'], e = inout(t, DOT, INK + .1, .3, .16); if (e > .01) { const r = [x + 570 - 250, y + 166, m.at[2], m.at[3]]; c.save(); c.globalAlpha *= clamp(e * 1.5); c.translate(r[0] + 250, r[1]); c.scale(mix(.9, 1, e), mix(.9, 1, e)); c.translate(-r[0] - 250, -r[1]); glass(c, 'violet', r, m.radius); layer(c, m, r[0], r[1]); c.restore(); }
        const hold = [x + 84, y + 396]; pointer(c, t, [[.5, 1080, 640], [P, x + 363, y + 100, 1], [ADD, x + 330, y + 150, 1], [3.5, x + 400, y + 214], [OK, x + 420, y + 214, 1], [DOT, x + 571, y + 147, 1], [INK, x + 320 + 152, y + 166 + 32, 1], [LIFT, ...hold, 1], [DROP - .05, into[0][0] + 14, into[0][1] + 14], [LIFT2, ...hold, 1], [DROP2 - .05, into[1][0] + 14, into[1][1] + 14], [DONE, x + 363, y + 100, 1], [11.4, x + 520, y + 300]]);
    });
    words(t, .15, 1.2, say('Groups in Start', 'Группы в «Пуске»'), say('Your own order for programs', 'Свой порядок для программ')); chip(t, 1.5, 4.8, say('Press the pencil and add a group', 'Нажмите карандаш и добавьте группу'), say('Give it a name', 'Дайте ей название')); chip(t, 5.0, 6.7, say('Choose a colour', 'Выберите цвет')); chip(t, 6.9, 9.6, say('Drag programs into it', 'Перетащите в неё программы')); chip(t, 9.9, 11.5, say('Work, design, rest: all in its place', 'Работа, дизайн, отдых: всё на местах'));
};
EXTRA.tasks = t => {
    const x = 860, foot = BAR - 14, HOLD = 5.5, END = 8.4, v = sets.violet, y0 = foot - v['widget-system-held-0'].at[3], y1 = foot - v['widget-system-held-1'].at[3];
    world(t, [[0, ...WIDE], [1.6, ...WIDE], [2.5, x + 280, y0 + 210, 2.0], [3.6, x + 280, y0 + 210, 2.0], [4.6, x + 280, y0 + 510, 1.8], [5.5, x + 280, y0 + 510, 1.8], [6.4, x + 280, y1 + 470, 1.8], [8.0, x + 280, y1 + 470, 1.8], [8.9, ...WIDE]], 'violet', c => {
        const s = bar(c, 'violet', t); if (t < 1.4) panel(c, 'violet', 'widget-system-held-0', x, y0, t, .4, 99, { crop: 1 }); else stages(c, x, foot, t, [[-9, 'widget-system-held-0'], [HOLD, 'widget-system-held-1']]);
        pointer(c, t, [[0, 900, 620], [.35, s['bar/memory'][0] + 70, 858, 1], [2.0, x + 150, y0 + 150], [3.4, x + 420, y0 + 160], [4.7, x + 210, y0 + 590], [HOLD, x + 180, y0 + 574, 1], [6.8, x + 250, y1 + 440], [END, x + 330, y1 + 470]]);
    });
    words(t, .15, 1.8, say('A task manager\nof its own', 'Свой\nдиспетчер задач'), say('Load, search,\nend a task in two clicks', 'Нагрузка, поиск,\nснятие задачи в два клика'), 'side'); chip(t, 2.4, 3.8, say('Processor, memory, disk, network', 'Процессор, память, диск и сеть'), '', 990); chip(t, 4.3, 5.7, say('Click a program', 'Нажмите на программу')); chip(t, 5.9, 8.3, say('It is pinned on top', 'Она закрепится сверху'), say('And stays in sight while the list moves', 'И останется на виду, пока список меняется'));
};

// ---- Liquid glass -------------------------------------------------------------------------------
// The same sums as in `crates/compose/src/liquid.rs`: three copies of what is behind, each bent a step further, and
// the light on the edge. Here they are done dot by dot, so that every slider can be seen moving.
const LQ = 3; let lqPic;
function liquid(c, r, q, l, behind) {
    const m = 40, w = Math.ceil((r[2] + m * 2) * LQ), h = Math.ceil((r[3] + m * 2) * LQ); lqPic ??= [new OffscreenCanvas(w, h), new OffscreenCanvas(w, h)];
    const [A, B] = lqPic.map(o => o.getContext('2d', { willReadFrequently: true })); A.setTransform(LQ, 0, 0, LQ, (m - r[0]) * LQ, (m - r[1]) * LQ); behind(A); A.setTransform(1, 0, 0, 1, 0, 0);
    const src = A.getImageData(0, 0, w, h), S = src.data, D = new Uint8ClampedArray(S), skin = new ImageData(w, h), K = skin.data;
    const hw = r[2] / 2, hh = r[3] / 2, band = 5 + 19 * l.depth, bend = l.refraction > .001 ? 2 + 16 * l.refraction : 0, a = l.angle * Math.PI / 180, lx = Math.sin(a), ly = -Math.cos(a), spread = .35 * l.dispersion;
    const get = (x, y, n) => { x = clamp(x, m * LQ, w - m * LQ - 2); y = clamp(y, m * LQ, h - m * LQ - 2); const i = x | 0, j = y | 0, u = x - i, v = y - j, o = (j * w + i) * 4 + n; return (S[o] * (1 - u) + S[o + 4] * u) * (1 - v) + (S[o + w * 4] * (1 - u) + S[o + w * 4 + 4] * u) * v; };
    const lens = b => { const d = Math.min(b, Math.min(r[2], r[3]) * .22); return [(r[2] - 2 * d) / r[2], (r[3] - 2 * d) / r[3]]; };
    const steps = [0, 1, 2].map(n => { const b = bend * (n + 1) / 3, v = .4 * l.refraction * (n + 1) / 3; return { red: lens(b * (n === 2 ? 1 + spread : 1)), rest: lens(b * (n === 2 ? 1 - spread : 1)), s: 1 + .7 * v, b: 1 + .12 * v }; });
    const cx = w / 2, cy = h / 2, rim = Math.max(band + 3, q) + 2;
    for (let y = m * LQ; y < h - m * LQ; y++) for (let x = m * LQ; x < w - m * LQ; x++) {
        const px = (x + .5 - cx) / LQ, py = (y + .5 - cy) / LQ; if (Math.abs(px) < hw - rim && Math.abs(py) < hh - rim) { x = Math.floor(cx + (hw - rim) * LQ); continue; }
        const qx = Math.abs(px) - (hw - q), qy = Math.abs(py) - (hh - q), d = Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - q; if (d > .4 || -d > band + 3) continue;
        let nx = 0, ny = 0; if (qx > 0 && qy > 0) { const z = Math.hypot(qx, qy); nx = qx / z * Math.sign(px); ny = qy / z * Math.sign(py); } else if (qx > qy) nx = Math.sign(px); else ny = Math.sign(py);
        const o = (y * w + x) * 4, t = Math.max(0, -d), ring = clamp(1 - t / band) ** 1.5;
        if (bend) steps.forEach((e, n) => {
            const show = clamp(3 * ring - n); if (!show) return; const X = x - cx, Y = y - cy;
            const R = get(cx + X * e.red[0], cy + Y * e.red[1], 0), G = get(cx + X * e.rest[0], cy + Y * e.rest[1], 1), Bl = get(cx + X * e.rest[0], cy + Y * e.rest[1], 2), g0 = (.2126 * R + .7152 * G + .0722 * Bl) * (1 - e.s);
            D[o] = mix(D[o], e.b * (g0 + R * e.s), show); D[o + 1] = mix(D[o + 1], e.b * (g0 + G * e.s), show); D[o + 2] = mix(D[o + 2], e.b * (g0 + Bl * e.s), show);
        });
        const facing = nx * lx + ny * ly, lit = Math.max(facing, 0), far = Math.max(-facing, 0), k = clamp((t - band - 2.5) / (band * .5 - band - 2.5)), inside = k * k * (3 - 2 * k);
        const line = Math.exp(-((t / .9) ** 2)), sheen = Math.exp(-t / (band * .32)) * inside, thick = Math.exp(-t / (band * .22)) * inside;
        const white = l.light * (line * (.9 * lit ** 1.6 + .4 * far ** 1.6) + sheen * (.3 * lit ** 1.4 + .1 * far ** 1.4)) + l.depth * .1 * thick, shade = l.depth * Math.exp(-t / (band * .5)) * inside * far * .24;
        const fringe = Math.exp(-(((t - 2.4) / 1.2) ** 2)) * l.dispersion * .6, warm = fringe * lit, cool = fringe * far, al = Math.min(1, white + shade + warm + cool); if (al < .002) continue;
        K[o] = Math.min(1, (white + warm + cool * .3) / al) * 255; K[o + 1] = Math.min(1, (white + warm * .45 + cool * .55) / al) * 255; K[o + 2] = Math.min(1, (white + warm * .25 + cool) / al) * 255; K[o + 3] = al * 255;
    }
    src.data.set(D); A.putImageData(src, 0, 0); const at = [r[0] - m, r[1] - m, w / LQ, h / LQ], k = c.getTransform().a;
    B.clearRect(0, 0, w, h); B.filter = `blur(${16 * l.frost * LQ}px) saturate(1.55)`; B.drawImage(A.canvas, 0, 0); B.filter = 'none';
    c.save(); c.beginPath(); c.rect(r[0] - 200, r[1] - 200, r[2] + 400, r[3] + 400); c.roundRect(...r, q); c.clip('evenodd'); c.shadowColor = 'rgba(0,0,0,.5)'; c.shadowBlur = 34 * k; c.shadowOffsetY = 12 * k; c.fillStyle = '#000'; round(c, r, q); c.fill(); c.restore();
    c.save(); round(c, r, q); c.clip(); c.drawImage(B.canvas, ...at); const p = sets.violet.palette, f = c.createLinearGradient(0, r[1], 0, r[1] + r[3]); f.addColorStop(0, rgba([...p.top.slice(0, 3), l.tint])); f.addColorStop(1, rgba([...p.bottom.slice(0, 3), Math.min(l.tint + .08, .97)])); c.fillStyle = f; c.fillRect(...r);
    A.putImageData(skin, 0, 0); c.drawImage(A.canvas, ...at); c.restore();
}
/** What stands behind the glass: a picture over the wallpaper. */
function studio(c) {
    c.drawImage(walls.violet.sharp, 0, 0, W, H); const r = [96, 150, 760, 560];
    c.save(); c.shadowColor = 'rgba(0,0,0,.45)'; c.shadowBlur = 40 * c.getTransform().a; c.shadowOffsetY = 14 * c.getTransform().a; c.fillStyle = '#1b1d26'; round(c, r, 14); c.fill(); c.restore();
    c.save(); round(c, r, 14); c.clip(); c.drawImage(walls.coral.sharp, -60, 40, 1280, 720);
    // Ribbons of light with soft edges, across the rim: on them it is seen how the edge bends what is behind.
    c.lineCap = 'round'; for (let n = 0; n < 9; n++) { const y = 190 + n * 66, tone = ['255,214,150', '255,150,120', '255,120,170'][n % 3]; for (let k = 0; k < 7; k++) { c.beginPath(); c.moveTo(60, y + 60); c.bezierCurveTo(300, y - 60, 420, y + 90, 900, y - 40); c.lineWidth = 5 + k * 2; c.strokeStyle = `rgba(${tone},.13)`; c.stroke(); } }
    c.restore();
}
const ROUNDS = Array.from({ length: 17 }, (_, i) => 4 + i * 2);
/** A value that goes through marks of [time, value]. */
const along = (t, m) => { let i = m.length - 1; while (i && t < m[i][0]) i--; return m[i + 1] ? mix(m[i][1], m[i + 1][1], smooth((t - m[i][0]) / (m[i + 1][0] - m[i][0]))) : m[i][1]; };
EXTRA.shape = t => {
    const v = { round: along(t, [[.9, 28], [1.7, 4], [2.9, 36], [3.4, 28]]), tint: along(t, [[3.7, .62], [4.4, .95], [5.6, .3], [6.1, .42]]), refraction: along(t, [[6.5, 0], [8.3, 1]]), dispersion: along(t, [[8.7, 0], [9.6, 1], [10.0, .5]]), frost: along(t, [[10.3, 0], [11.2, .85], [12.0, .08]]), angle: along(t, [[12.3, -45], [14.0, 315]]) };
    const rows = [['round', say('Corners', 'Закругление'), .9, 3.4, (v.round - 4) / 32, `${Math.round(v.round / 2) * 2} px`], ['tint', say('Transparency', 'Прозрачность'), 3.7, 6.1, (.95 - v.tint) / .65, `${Math.round((.95 - v.tint) / .65 * 100)} %`], ['refraction', say('Refraction', 'Преломление'), 6.5, 8.3, v.refraction, `${Math.round(v.refraction * 100)} %`],
        ['dispersion', say('Dispersion', 'Дисперсия'), 8.7, 10.0, v.dispersion, `${Math.round(v.dispersion * 100)} %`], ['frost', say('Frost', 'Матовость'), 10.3, 12.0, v.frost, `${Math.round(v.frost * 100)} %`], ['angle', say('Light angle', 'Угол света'), 12.3, 14.0, (v.angle + 45) / 360, `${Math.round((v.angle + 360) % 360)}°`]];
    const near = ROUNDS.reduce((a, b) => Math.abs(b - v.round) < Math.abs(a - v.round) ? b : a), pic = sets[`round${near}`].quick, r = [300, 196, pic.at[2], pic.at[3]];
    world(t, [[0, 640, 450, 1.25], [6.1, 640, 450, 1.25], [7.0, 420, 560, 3.4], [10.2, 420, 560, 3.4], [11.0, 600, 470, 1.55], [12.2, 600, 470, 1.55], [13.0, 500, 330, 2.0], [14.2, 500, 330, 2.0], [14.8, 640, 450, 1.25]], 'violet', c => {
        studio(c); liquid(c, r, v.round, { ...v, depth: .5, light: .75 }, studio); layer(c, pic, r[0], r[1]);
    });
    // The sliders stay where they are while the camera moves.
    const e = spring(t - .1, .6, .06), X = OW - 640 + (1 - e) * 80, Y = 150, HH = 790; g.save(); g.globalAlpha = clamp(e * 1.5); g.shadowColor = 'rgba(0,0,0,.45)'; g.shadowBlur = 60; g.shadowOffsetY = 18; g.fillStyle = 'rgba(19,14,38,.90)'; round(g, [X, Y, 560, HH], 40); g.fill(); g.shadowColor = 'transparent'; g.lineWidth = 1.5; g.strokeStyle = 'rgba(255,255,255,.16)'; round(g, [X, Y, 560, HH], 40); g.stroke();
    g.textAlign = 'left'; g.fillStyle = '#fff'; g.font = `600 40px ${FONT}`; g.fillText(say('Your shape, your glass', 'Ваша форма, ваше стекло'), X + 44, Y + 78);
    rows.forEach(([, name, from, to, q, text], i) => {
        const y = Y + 160 + i * 106, on = smooth((t - from + .3) / .3) * (1 - smooth((t - to - .05) / .3)), wide = 472; if (on > .01) { g.fillStyle = `rgba(255,255,255,${.08 * on})`; round(g, [X + 22, y - 42, 516, 96], 24); g.fill(); }
        g.fillStyle = `rgba(255,255,255,${.62 + .38 * on})`; g.font = `500 28px ${FONT}`; g.textAlign = 'left'; g.fillText(name, X + 44, y); g.textAlign = 'right'; g.fillText(text, X + 44 + wide, y);
        g.fillStyle = 'rgba(255,255,255,.16)'; round(g, [X + 44, y + 22, wide, 8], 4); g.fill(); const u = clamp(q) * wide; g.fillStyle = '#9d8cff'; g.globalAlpha *= .55 + .45 * on; round(g, [X + 44, y + 22, Math.max(u, 8), 8], 4); g.fill(); g.globalAlpha = clamp(e * 1.5); g.fillStyle = '#fff'; g.beginPath(); g.arc(X + 44 + u, y + 26, 10 + 4 * on, 0, 7); g.fill();
    }); g.restore();
};

// ---- The film about screenshots -----------------------------------------------------------------
const PH = 800, PW = PH * 2400 / 1720, spot = (x, y) => [800 + (x - .5) * PW, 450 + (y - .5) * PH];
function editor(c, im, a = 1, z = 1, bare = false) {
    if (a <= .004) return; c.save(); c.globalAlpha *= clamp(a); c.translate(800, 450); c.scale(z, z); const k = c.getTransform().a;
    if (!bare) { c.save(); c.shadowColor = 'rgba(0,0,0,.6)'; c.shadowBlur = 60 * k; c.shadowOffsetY = 20 * k; c.fillStyle = '#15161a'; round(c, [-PW / 2, -PH / 2, PW, PH], 14); c.fill(); c.restore(); }
    round(c, [-PW / 2, -PH / 2, PW, PH], 14); c.clip(); c.drawImage(im, -PW / 2, -PH / 2, PW, PH); c.restore();
}
/** Pictures one after another: [from when, which]. */
function turns(c, t, list) { let i = list.length - 1; while (i && t < list[i][0]) i--; if (i) editor(c, list[i - 1][1]); editor(c, list[i][1], i ? clamp((t - list[i][0]) / .16) : 1, 1, i > 0); }
const MARKS = [[[.41, .155], [.6, .155], 'Marker', 'Маркер', 'Highlight what matters', 'Выделите главное'], [[.645, .155], [.8, .262], 'Arrow', 'Стрелка', 'Shift keeps it straight', 'Shift выравнивает её'], [[.178, .338], [.35, .462], 'Box', 'Прямоугольник', 'Any colour and width', 'Любой цвет и толщина'], [[.408, .338], [.582, .462], 'Oval', 'Круг', '', ''],
    [[.81, .46], [.812, .462], 'Numbers', 'Номера', 'They count by themselves', 'Считают себя сами'], [[.16, .525], [.36, .525], 'Blur', 'Размытие', 'Paint over what others must not see', 'Закрасьте то, что нельзя показывать'], [[.49, .61], [.655, .61], 'Words', 'Текст', 'Right in the picture', 'Прямо на снимке']];
const SNIP = [
    ['title', 3.8, t => {
        world(t, [[0, 800, 450, 1.1], [3.8, ...WIDE]], 'violet', c => bar(c, 'violet', t, { from: .3 }));
        g.save(); g.globalAlpha = 1 - smooth((t - 3.4) / .3); logo(g, t - .3, OW / 2, 372, 230, 2.2); g.restore(); words(t, .7, 3.4, say('Screenshots', 'Скриншотер'), 'Glide Island · Win + Shift + S', 'middle');
    }],
    ['frame', 4.8, t => {
        const inner = [DOC[0], DOC[1] + 34, DOC[2], DOC[3] - 34], sel = [inner[0] + 40, inner[1] + 14, inner[2] - 80, inner[3] - 30], q = smooth((t - 1.6) / 1.2), shot = spring(t - 3.2, .6, .08), r = [sel[0], sel[1], sel[2] * q, sel[3] * q];
        world(t, [[0, ...WIDE], [9, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); if (t < 3.8) windowed(c, DOC, spring(t - .1, .5, .05), (c, a, b, w) => page(c, a, b, w));
            if (t > 1.1 && t < 3.2) { c.save(); c.beginPath(); c.rect(0, 0, W, H); if (q > 0) c.roundRect(...r, 6); c.fillStyle = `rgba(0,0,0,${.5 * clamp((t - 1.1) * 5)})`; c.fill('evenodd'); if (q > 0) { c.strokeStyle = '#fff'; c.lineWidth = 2; round(c, r, 6); c.stroke(); } c.restore(); }
            if (shot > .01) editor(c, pics.snip[0], shot * 1.6, mix(.84, 1, shot)); const f = 1 - clamp((t - 3.2) / .35); if (t > 3.2 && f > 0) { c.fillStyle = `rgba(255,255,255,${.5 * f})`; c.fillRect(0, 0, W, H); }
            pointer(c, t, [[.7, 980, 700], [1.6, sel[0], sel[1], 1], [2.9, sel[0] + sel[2], sel[1] + sel[3], 1], [4.4, 900, 520]]);
        });
        chip(t, .3, 2.9, say('Choose a part of the screen', 'Выделите часть экрана'), say('It is copied at once', 'Она сразу скопируется'), 100);
    }],
    ['marks', 11.6, t => {
        const step = 1.55, n = Math.min(6, Math.floor(Math.max(0, t - .3) / step)), s = t - .3 - n * step, m = MARKS[n], q = smooth((s - .55) / .6), cam = [[0, ...WIDE]];
        MARKS.forEach(([a, b], i) => { const [x, y] = spot((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + .04), at = .3 + i * step; cam.push([at + .5, x, y, 1.75], [at + step - .1, x, y, 1.75]); }); cam.push([11.5, ...WIDE]);
        world(t, cam, 'violet', c => {
            bar(c, 'violet', t); editor(c, pics.snip[n]); const [x0, y0] = spot(...m[0]), [x1, y1] = spot(...m[1]);
            // The mark comes out from under the pointer.
            if (q > 0) { c.save(); c.beginPath(); if (n === 4 || q >= 1) c.rect(0, 0, W, H); else c.rect(0, 0, mix(x0 - 14, x1 + 16, q), H); c.clip(); editor(c, pics.snip[n + 1], 1, 1, true); c.restore(); }
            c.save(); c.globalAlpha = clamp(t * 4) * clamp((11.2 - t) * 5); const from = n ? spot(...MARKS[n - 1][1]) : [900, 520], go = smooth(s / .5); cursor(c, q > 0 ? mix(x0, x1, q) : mix(from[0], x0, go), q > 0 ? mix(y0, y1, q) : mix(from[1], y0, go), .8, q > 0 && q < 1 ? .6 : 0); c.restore();
        });
        const at = .3 + n * step; chip(t, at + .3, n === 6 ? 11 : at + step - .15, say(m[2], m[3]), say(m[4], m[5]), n < 5 ? 970 : 100);
    }],
    ['tools', 8.2, t => {
        const p = pics.tool, [tx, ty] = spot(.5, .72);
        world(t, [[0, ...WIDE], [.7, tx, ty, 1.7], [7.4, tx, ty, 1.7], [8.1, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); turns(c, t, [[-1, pics.snip[7]], [.95, p.colour], [2.75, pics.snip[7]], [3.05, p.layers], [4.2, p.layer3], [5.4, pics.snip[4]], [5.8, p.hint], [7.5, pics.snip[7]]]);
            pointer(c, t, [[.2, 860, 600], [.9, ...spot(.309, .95), 1], [2.0, ...spot(.45, .79)], [3.0, ...spot(.643, .872), 1], [4.2, ...spot(.55, .697), 1], [5.0, ...spot(.56, .71)], [5.75, ...spot(.291, .872), 1], [7.4, ...spot(.3, .885)]], .85);
        });
        chip(t, .9, 2.7, say('Any colour', 'Любой цвет')); chip(t, 3.1, 5.2, say('Layers', 'Слои'), say('Move or remove any mark later', 'Любую пометку можно сдвинуть или убрать')); chip(t, 5.9, 7.6, say('A right click explains a tool', 'Правый щелчок объясняет инструмент'));
    }],
    ['text', 12.6, t => {
        // The four words lie on one line: each is taken as the pointer goes past its end.
        const line = say('Free cancellation until Friday', 'Бесплатная отмена до пятницы').split(' '), x0 = .105, x1 = say(.283, .283), y = .667, size = line.join(' ').length; let sum = 0; const ends = line.map(w => { sum += w.length; const e = sum / size; sum++; return mix(x0, x1, e); });
        const TAKE = [4.6, 5.5, 6.3, 7.1], COPY = 9.0, [ax, ay] = spot(.2, .655), [bx, by] = spot(.36, .8);
        world(t, [[0, ...WIDE], [2.4, ...WIDE], [3.5, ax, ay, 3.0], [7.6, ax, ay, 3.0], [8.6, bx, by, 1.7], [11.6, bx, by, 1.7], [12.4, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); turns(c, t, [[-1, pics.snip[7]], [.8, pics.tool.read], [3.4, pics.pick[0]], ...TAKE.map((at, i) => [at, pics.pick[i + 1]])]);
            pointer(c, t, [[.1, ...spot(.5, .7)], [.75, ...spot(.695, .872), 1], [2.0, ...spot(.6, .75)], [3.7, ...spot(x0, y)], [4.1, ...spot(x0, y), 1], ...TAKE.map((at, i) => [at + .25, ...spot(ends[i], y), i === 3 ? 1 : 0]), [COPY, ...spot(.501, .953), 1], [11.4, ...spot(.55, .9)]], .8);
        });
        chip(t, .5, 2.6, say('Text in the picture is recognised', 'Текст на снимке распознаётся'), say('On your computer, without the internet', 'На вашем компьютере, без интернета')); chip(t, 3.3, 8.2, say('Drag over the words', 'Проведите мышью по словам'), say('As over any text', 'Как по обычному тексту')); chip(t, COPY + .15, 12.0, say('Copied', 'Скопировано'), say(`“${line.join(' ')}”`, `«${line.join(' ')}»`));
    }],
    ['seek', 3.6, t => {
        const [x, y] = spot(.66, .72); world(t, [[0, ...WIDE], [.8, x, y, 1.7], [2.8, x, y, 1.7], [3.5, ...WIDE]], 'violet', c => { bar(c, 'violet', t); turns(c, t, [[-1, pics.snip[7]], [1.0, pics.tool.seek]]); pointer(c, t, [[.1, 760, 560], [.95, ...spot(.732, .872), 1], [2.0, ...spot(.72, .74)], [3.2, ...spot(.72, .76)]], .85); });
        chip(t, .7, 3.2, say('Search by picture', 'Поиск по картинке'), say('In Google or Yandex', 'В Яндексе или Google'));
    }],
    ['last', 4.2, t => {
        world(t, [[0, ...WIDE], [4.2, 800, 450, 1.08]], 'violet', c => bar(c, 'violet', t)); logo(g, t - .1, OW / 2, 372, 230, 1.5); words(t, .3, 9, 'Glide Island', say('Screenshots are one part of it', 'Скриншотер уже внутри'), 'middle');
        const out = smooth((t - 3.8) / .4); if (out > 0) { g.fillStyle = `rgba(0,0,0,${out})`; g.fillRect(0, 0, OW, OH); }
    }],
];
/** Words large enough for a telephone, for the film of a quarter of a minute. */
function loud(t, to, text, y, size = 118, ink = [255, 255, 255], from = 0) {
    const q = from < 0 ? 1 : spring(t - from, .45, .06), a = (from < 0 ? 1 : clamp((t - from) * 7)) * (1 - smooth((t - to) / .2)); if (a <= 0 || t < from) return;
    g.save(); g.globalAlpha = a; g.textAlign = 'center'; g.shadowColor = `rgba(0,0,0,${.5 * ink[0] / 255})`; g.shadowBlur = 36; g.fillStyle = `rgb(${ink})`; g.font = `700 ${size}px ${FONT}`;
    text.split('\n').forEach((l, i) => g.fillText(l, OW / 2, y + i * size * 1.1 + (1 - q) * 40)); g.restore();
}
/** [seconds, scene, from when in it, how much faster, camera, words over it]. */
const REEL = [
    [3.95, 'island', 2.75, 1.4, [[2.7, 800, 800, 3.1], [5.9, 800, 800, 3.1], [6.9, 800, 600, 1.42], [9, 800, 600, 1.46]], t => loud(t, 1.9, say('Your Windows taskbar,\nbut alive', 'Панель задач Windows,\nтолько живая'), 400, 130, undefined, -1)],
    [2.6, 'groups', .95, 1.75, [[.9, 560, 740, 1.75], [3.1, 560, 740, 1.75], [4.6, 860, 740, 1.75], [6, 860, 740, 1.75]], t => loud(t, 9, say('Snap islands together', 'Соединяйте острова'), 430)],
    [1.95, 'edges', .75, 1.95, [[0, ...WIDE], [9, ...WIDE]], t => loud(t, 9, say('Put them anywhere', 'Ставьте куда угодно'), 520)],
    [2.55, 'looks', .55, 2.25, [[0, ...WIDE], [6, 800, 460, 1.03]], t => loud(t, 9, say('Any colour', 'Любой цвет'), 150, 104, [255, 255, 255].map((v, k) => Math.round(mix(v, [30, 24, 60][k], smooth((t - 1.95) / .3)))))],
    [1.5, 'shape', 6.45, 1.9, [[6, 560, 480, 1.7], [9.5, 520, 500, 2.1]]],
    [2.45, 'final'],
];
EXTRA.final = t => {
    ALT = null; world(t, [[0, ...WIDE], [9, ...WIDE]], 'violet', c => bar(c, 'violet', t + 3, { pill: [['music', -9]] }));
    logo(g, t + .25, OW / 2, 270, 230, 1.5); loud(t, 9, 'Glide Island', 580, 140, undefined, .05); loud(t, 9, say('Free and open source for Windows 11', 'Бесплатно, с открытым кодом, для Windows 11'), 665, 46, undefined, .2);
    loud(t, 9, 'github.com/Kraucifer/glide-island', 750, 46, [205, 190, 255], .35); loud(t, 9, say('An unofficial modification of Smooth by fursonek', 'Неофициальная модификация Smooth от fursonek'), 815, 30, undefined, .5);
};
/** Which scenes a film has: [name, from, to, how much faster]. */
const FILMS = {
    whole: [['intro', 0, 4.6], ['island', 0, 9.4], ['groups', 0, 6.3], ['apart', 0, 3.9], ['edges', 0, 4.8], ['hide', 0, 7.6], ['looks', 0, 7.6], ['shape', 0, 14.9], ['signs', 0, 9.7], ['start', 0, 6.4], ['bento', 0, 11.9], ['notes', 0, 4.4], ['clips', 0, 5.4], ['tasks', 0, 9.0], ['magnifier', 0, 10.8], ['snip', 0, 13.2, 1.15], ['clean', 0, 6.0], ['widgets', 0, 6.8], ['end', 0, 5]],
    short: [['intro', 0, 4.6, 1.2], ['island', 0, 9.4, 1.4], ['groups', 0, 6.3, 1.1], ['edges', 0, 4.8, 1.15], ['hide', 0, 7.6, 1.35], ['looks', 0, 7.6, 1.4], ['shape', 0, 14.9, 1.7], ['signs', 0, 6.8, 1.3], ['bento', 0, 11.9, 1.6], ['snip', 0, 8.4, 1.5], ['end', 0, 5]],
};
{
    const full = Object.fromEntries(SCENES.map(s => [s[0], s[2]])), film = Q.get('film') || 'whole';
    SCENES.splice(0, SCENES.length, ...(film === 'snip' ? SNIP : film === 'reel' ? REEL.map(([long, k, a = 0, fast = 1, cam, over]) => [k, long, t => { ALT = cam; (EXTRA[k] ?? full[k])(a + t * fast); ALT = null; over?.(t); }]) : FILMS[film].map(([k, a, b, fast = 1]) => [k, (b - a) / fast, t => (EXTRA[k] ?? full[k])(a + t * fast)])));
}
// The button on the page of cleaning.
const CLEAN = [834, 142];
const walls = {};
let total = 0; for (const s of SCENES) { s.start = total; total += s[1]; }
/** Draws the frame at `t`; the scenes flow into each other for a moment. */
function draw(t) {
    let i = SCENES.length - 1; while (i && t < SCENES[i].start) i--;
    g.setTransform(1, 0, 0, 1, 0, 0); g.globalAlpha = 1; SCENES[i][2](t - SCENES[i].start);
    if (t < .5 && Q.get('film') !== 'reel') { g.fillStyle = `rgba(0,0,0,${1 - t * 2})`; g.fillRect(0, 0, OW, OH); }
}
async function ready() {
    for (const k in WALL) walls[k] = wall(WALL[k]);
    if (Q.has('page')) return;
    SIGNS = new Uint8Array(await (await fetch('signs.bin')).arrayBuffer());
    await Promise.all(['violet', 'coral', 'mint', 'light', 'tile', ...ROUNDS.map(r => `round${r}`)].map(set));
    pics.snip = await Promise.all([0, 1, 2, 3, 4, 5, 6, 7].map(i => load(`layers/snip${i}.png`)));
    pics.tool = Object.fromEntries(await Promise.all(['colour', 'layers', 'layer3', 'seek', 'read', 'hint'].map(async k => [k, await load(`layers/tool-${k}.png`)])));
    pics.pick = await Promise.all([0, 1, 2, 3, 4].map(i => load(`layers/pick${i}.png`)));
}
const shot = async (t, type = 'image/jpeg', q = .93) => { draw(t); return cv.toDataURL(type, q).split(',')[1]; };
/** The page as the desktop the screenshot is taken of. */
const desk = () => { const c = document.createElement('canvas'); c.width = 3840; c.height = 2160; const x = c.getContext('2d'); x.fillStyle = '#f7f5f1'; x.fillRect(0, 0, 3840, 2160); page(x, 400, 150, 1920); return c.toDataURL('image/png').split(',')[1]; };
