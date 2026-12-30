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
        const z = o.z ?? 1; c.drawImage(s.pic, x + sx + w * (1 - z) / 2, y + sy + h * (1 - z) + (o.y ?? 0), w * z, h * z);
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
        return { z: Math.max(0, e) * (1 + near * .42), y: -hop - near * 2 };
    });
    return spots;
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

// ---- Words and camera ---------------------------------------------------------------------------
function words(t, from, to, title, sub, where = 'top', ink = [255, 255, 255]) {
    const q = spring(t - from, .7, .04), a = clamp((t - from) * 3) * (1 - smooth((t - to) / .3)); if (a <= 0 || t < from) return;
    g.save(); g.globalAlpha = a; const [cx, cy, big, small, gap] = { top: [OW / 2, 98, 60, 30, 48], middle: [OW / 2, 560, 120, 38, 72], side: [120, 500, 60, 30, 50] }[where], y = cy + (1 - q) * 34;
    g.textAlign = where === 'side' ? 'left' : 'center';
    g.shadowColor = `rgba(0,0,0,${.45 * ink[0] / 255})`; g.shadowBlur = 28; g.fillStyle = `rgb(${ink})`; g.font = `650 ${big}px ${FONT}`; title.split('\n').forEach((l, i, all) => g.fillText(l, cx, y - (all.length - 1 - i) * big * 1.15));
    g.font = `400 ${small}px ${FONT}`; g.fillStyle = `rgba(${ink},.86)`; sub.split('\n').forEach((l, i) => g.fillText(l, cx, y + gap + i * small * 1.35)); g.restore();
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
    let [x, y, z] = camera(t, marks); const vw = W / z / 2, vh = H / z / 2; x = clamp(x, vw, W - vw); y = clamp(y, vh, H - vh);
    const k = z * OW / W; g.save(); g.setTransform(k, 0, 0, k, OW / 2 - x * k, OH / 2 - y * k);
    g.imageSmoothingQuality = 'high'; g.drawImage(walls[look].sharp, 0, 0, W, H); draw(g); g.restore();
}

// ---- The scenes ---------------------------------------------------------------------------------
const at = (key, name, look = 'violet') => { const s = sets[look][key].spots.find(s => s.name === name); return s ? [s.at[0] + s.at[2] / 2, s.at[1] + s.at[3] / 2] : [0, 0]; };
const seat = (key, x) => { const v = sets.violet[key]; return [x ?? (W - v.at[2]) / 2, BAR - 14 - v.at[3]]; };
const SCENES = [
    ['intro', 4.2, t => {
        world(t, [[0, 800, 450, 1.12], [4.2, ...WIDE]], 'violet', c => bar(c, 'violet', t, { from: .5 }));
        words(t, .9, 3.8, 'Glide Island', say('A living bar for Windows 11', 'Живая панель для Windows 11'), 'middle');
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
    }],
    ['looks', 7.6, t => {
        const steps = [['violet', -9], ['coral', 1.9], ['mint', 3.3], ['light', 4.7]]; let i = 3; while (i && t < steps[i][1]) i--;
        const cam = [[0, ...WIDE], [1.7, ...WIDE], [6.2, 800, 500, 1.1], [7.5, ...WIDE]];
        const one = l => c => { const x = 60; panel(c, l, 'quick', x + 30, BAR - 14 - 492, t, .2, 7.2); panel(c, l, 'start', x + 440, BAR - 14 - 562, t, .3, 7.2); panel(c, l, 'calendar', x + 1106, BAR - 14 - 593, t, .4, 7.2); bar(c, l, t, { pill: [['music', -9]] }); };
        if (i) world(t, cam, steps[i - 1][0], one(steps[i - 1][0]));
        const q = i ? smooth((t - steps[i][1]) / 1.0) : 1; g.save();
        if (q < 1) { g.beginPath(); g.arc(OW / 2, OH, q * 1520, 0, 7); g.clip(); } world(t, cam, steps[i][0], one(steps[i][0])); g.restore();
        if (q < 1) { g.save(); g.beginPath(); g.arc(OW / 2, OH, q * 1520, 0, 7); g.lineWidth = 5; g.strokeStyle = `rgba(255,255,255,${.55 * (1 - q)})`; g.stroke(); g.restore(); }
        words(t, .15, 7.1, say('Your colours, your shape', 'Ваш цвет, ваша форма'), say('Glass, shadows, corners, islands: everything can be changed', 'Стекло, тени, закругления, острова: меняется всё'), 'top', [255, 255, 255].map((v, k) => Math.round(mix(v, [30, 24, 60][k], smooth((t - 5.0) / .5)))));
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
        words(t, .15, 1.9, say('Start that understands you', '«Пуск», который понимает'), say('Programs, files, sums, commands', 'Программы, файлы, расчёты, команды'));
    }],
    ['tasks', 7.2, t => {
        const [x, y] = [860, BAR - 14 - 730], find = 'widget-system';
        world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, x + 280, y + 210, 2.1], [3.9, x + 280, y + 210, 2.1], [4.8, x + 280, y + 500, 1.9], [6.1, x + 280, y + 500, 1.9], [7.0, ...WIDE]], 'violet', c => {
            const s = bar(c, 'violet', t); panel(c, 'violet', find, x, y, t, .45, 6.8, { crop: 1 });
            pointer(c, t, [[0, 900, 620], [.4, s['bar/memory'][0] + 70, 858, 1], [2.2, x + 150, y + 150], [3.4, x + 420, y + 160], [4.6, x + 300, y + 440], [5.6, x + 210, y + 470], [6.6, x + 280, y + 520]]);
        });
        words(t, .15, 1.9, say('A task manager\nof its own', 'Свой\nдиспетчер задач'), say('Load, search,\nend a task in two clicks', 'Нагрузка, поиск,\nснятие задачи в два клика'), 'side');
    }],
    ['magnifier', 7.4, t => {
        const p0 = [560, 470], shake = t > 1.9 && t < 2.75, open = inout(t, 2.6, 6.6, .45, .25);
        let x, y; if (t < 1.9) { const q = smooth((t - .6) / 1.2); x = mix(1000, p0[0], q); y = mix(640, p0[1], q); } else { x = p0[0]; y = p0[1]; }
        if (shake) x += Math.sin((t - 1.9) * 37) * 70 * Math.sin((t - 1.9) / .85 * Math.PI);
        if (t > 3.4) { const q = smooth((t - 3.4) / 1.3), r = smooth((t - 5.0) / 1.1), f = DOC[2] / 1920; x = mix(mix(p0[0], DOC[0] + 948 * f, q), DOC[0] + PIN[0] * f, r); y = mix(mix(p0[1], DOC[1] + 34 + 440 * f, q), DOC[1] + 34 + PIN[1] * f, r); }
        const scene = c => { bar(c, 'violet', t); windowed(c, DOC, spring(t - .15, .5, .06), (c, a, b, w) => page(c, a, b, w)); };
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
            c.save(); c.globalAlpha = clamp((t - .5) * 5) * clamp((7.3 - t) * 6); cursor(c, x, y, 1.3); c.restore();
        });
        words(t, .15, 2.2, say('Shake the mouse: a magnifier opens', 'Встряхните мышь: откроется лупа'), say('Or a large pointer, as on a Mac', 'Или большой указатель, как на Mac'));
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
        words(t, .15, 1.6, say('Screenshots with an editor', 'Скриншотер с редактором'), say('Arrows, numbers, blur, search by picture, and text you can select', 'Стрелки, номера, размытие, поиск по картинке и текст, который можно выделить'));
    }],
    ['clean', 6.0, t => {
        const [x, y] = [348, BAR - 14 - 680];
        world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, x + 600, y + 250, 1.9], [4.9, x + 600, y + 250, 1.9], [5.8, ...WIDE]], 'violet', c => {
            bar(c, 'violet', t); panel(c, 'violet', 'settings-clean', x, y, t, .1, 5.6, { crop: 1 });
            pointer(c, t, [[1.4, 900, 700], [2.9, x + 780, y + 330], [3.6, x + 780, y + 400], [4.5, x + CLEAN[0], y + CLEAN[1], 1], [5.2, x + CLEAN[0] - 40, y + CLEAN[1] + 70]]);
        });
        words(t, .15, 1.9, say('Cleaning', 'Очистка'), say('Caches, temporary files, crash reports', 'Кэши, временные файлы, отчёты о сбоях'));
    }],
    ['widgets', 6.8, t => {
        const y = BAR - 14; world(t, [[0, ...WIDE], [1.8, ...WIDE], [2.8, 560, 480, 1.6], [4.0, 560, 480, 1.6], [5.1, 1240, 680, 1.9], [6.0, 1240, 680, 1.9], [6.7, ...WIDE]], 'violet', c => {
            panel(c, 'violet', 'weather-big', 150, y - 640, t, .15, 6.5, { crop: 1 }); panel(c, 'violet', 'widget-charge-color', 1070, y - 280, t, .35, 6.5); bar(c, 'violet', t, { charge: 1 });
        });
        words(t, .15, 1.6, say('Weather, air, charge of devices', 'Погода, воздух, заряд устройств'), 'Logitech, SteelSeries, ASUS ROG, Razer, Corsair, HyperX, Elgato', 'top');
    }],
    ['end', 5.0, t => {
        const list = [['home', 40, 40], ['weather-big', 920, 20], ['widget-system', 1790, 60], ['settings-look', -330, 640], ['clips', 620, 660], ['start', 1470, 820], ['quick', -400, 110], ['calendar', 2380, 160], ['switcher:1', 280, 1270], ['games', 0, 0]].slice(0, 9);
        const z = mix(1.15, .62, smooth(t / 3.2)); g.save(); g.fillStyle = '#000'; g.fillRect(0, 0, OW, OH); g.drawImage(walls.violet.blur, -60, -30, OW + 120, OH + 60);
        g.translate(OW / 2, OH / 2); g.rotate(-.10); g.scale(z, z); g.translate(-1170, -880 - t * 12);
        list.forEach(([k, x, y], i) => { const v = sets.violet[k], e = spring(t - i * .06, .6, .08); if (e <= .01) return; g.save(); g.globalAlpha = clamp(e * 1.5); g.translate(x, y + (1 - e) * 80); const p = sets.violet.palette; g.fillStyle = rgba([...p.bottom.slice(0, 3), .82]); round(g, [0, 0, v.at[2], v.at[3]], 36); g.fill(); g.strokeStyle = rgba(p.rim); g.stroke(); g.clip(); layer(g, v, 0, 0); g.restore(); });
        g.restore(); const d = smooth((t - 1.7) / .8); g.fillStyle = `rgba(12,8,30,${.72 * d})`; g.fillRect(0, 0, OW, OH);
        words(t, 2.0, 9, 'Glide Island', say('Free and open. A modification of Smooth by fursonek', 'Бесплатно и с открытым кодом. Модификация Smooth от fursonek'), 'middle');
        const out = smooth((t - 4.6) / .4); if (out > 0) { g.fillStyle = `rgba(0,0,0,${out})`; g.fillRect(0, 0, OW, OH); }
    }],
];
// ---- Scenes of the short film -------------------------------------------------------------------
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
            const isle = (k, x, y = BAR) => { glass(c, 'violet', [x, y, w(k), 44], 22); layer(c, s[k], x, y); };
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
/** Which part of a scene the short film shows, and how much faster. */
const SHORT = [['intro', 0, 4.2, 1.15], ['island', 0, 9.4, 1.4], ['groups', 0, 6.3, 1], ['looks', 0, 7.6, 1.35], ['notes', 0, 4.4, 1], ['snip', 0, 8.4, 1.4], ['end', 0, 5, 1]];
if (Q.has('short')) {
    const full = Object.fromEntries(SCENES.map(s => [s[0], s[2]]));
    SCENES.splice(0, SCENES.length, ...SHORT.map(([k, a, b, fast]) => [k, (b - a) / fast, t => (EXTRA[k] ?? full[k])(a + t * fast)]));
}
// The button on the page of cleaning.
const CLEAN = [834, 142];
const walls = {};
let total = 0; for (const s of SCENES) { s.start = total; total += s[1]; }
/** Draws the frame at `t`; the scenes flow into each other for a moment. */
function draw(t) {
    let i = SCENES.length - 1; while (i && t < SCENES[i].start) i--;
    g.setTransform(1, 0, 0, 1, 0, 0); g.globalAlpha = 1; SCENES[i][2](t - SCENES[i].start);
    if (t < .5) { g.fillStyle = `rgba(0,0,0,${1 - t * 2})`; g.fillRect(0, 0, OW, OH); }
}
async function ready() {
    for (const k in WALL) walls[k] = wall(WALL[k]);
    if (Q.has('page')) return;
    await Promise.all(['violet', 'coral', 'mint', 'light'].map(set));
    pics.snip = await Promise.all([0, 1, 2, 3, 4, 5, 6, 7].map(i => load(`layers/snip${i}.png`)));
    pics.pick = await Promise.all([0, 1, 2, 3, 4].map(i => load(`layers/pick${i}.png`)));
}
const shot = async (t, type = 'image/jpeg', q = .93) => { draw(t); return cv.toDataURL(type, q).split(',')[1]; };
/** The page as the desktop the screenshot is taken of. */
const desk = () => { const c = document.createElement('canvas'); c.width = 3840; c.height = 2160; const x = c.getContext('2d'); x.fillStyle = '#f7f5f1'; x.fillRect(0, 0, 3840, 2160); page(x, 400, 150, 1920); return c.toDataURL('image/png').split(',')[1]; };
