// Films the tour: `node film/tour/make.mjs <what> <out> [lang] [from] [to] [fps]`.
//   desk out.png          the page the screenshot is taken of
//   still out.jpg en 12.5 one frame
//   film out.mp4 en       the whole of it, or the seconds from…to
//   times - en            when every scene begins
// FILM=short is the short film, FILM=snip the one about screenshots.
// The page is drawn by Edge without the graphics card, several at a time, and ffmpeg puts the frames together.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const [what, out, lang = 'en', from, to, fps = '30'] = process.argv.slice(2);
const layers = join(here, '..', 'layers', `tour-${lang}`);
const kinds = { html: 'text/html', js: 'text/javascript', json: 'application/json', png: 'image/png' };
const server = createServer((q, r) => {
    const p = normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)).replace(/^[\\/]+/, '');
    try {
        const file = p === 'signs.bin' ? join(here, '../../crates/shell/res/signs.bin') : p.startsWith('layers') ? join(layers, p.slice(7)) : join(here, p);
        const body = readFileSync(file); r.writeHead(200, { 'content-type': kinds[p.split('.').pop()] ?? '' }); r.end(body);
    } catch { r.writeHead(404); r.end(); }
}).listen(0, '127.0.0.1');
await new Promise(ok => server.once('listening', ok));
const edge = process.env.EDGE ?? 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const home = mkdtempSync(join(tmpdir(), 'tour-'));
const browser = spawn(edge, ['--headless=new', '--disable-gpu', '--no-first-run', '--remote-debugging-port=0', `--user-data-dir=${home}`, 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const socket = await new Promise(ok => { let s = ''; browser.stderr.on('data', d => { s += d; const m = s.match(/ws:\/\/\S+/); if (m) ok(m[0]); }); });
const ws = new WebSocket(socket); await new Promise(ok => ws.onopen = ok);
let id = 0; const wait = new Map();
ws.onmessage = m => { const d = JSON.parse(m.data), w = wait.get(d.id); if (w) { wait.delete(d.id); d.error ? w[1](new Error(d.error.message)) : w[0](d.result); } };
const send = (method, params = {}, sessionId) => new Promise((ok, no) => { wait.set(++id, [ok, no]); ws.send(JSON.stringify({ id, method, params, sessionId })); });
async function open(query) {
    const { targetId } = await send('Target.createTarget', { url: `http://127.0.0.1:${server.address().port}/tour.html?${query}${process.env.FILM ? `&film=${process.env.FILM}` : ''}`, newWindow: true });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const run = async expression => { const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true }, sessionId); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
    for (let n = 0; !await run('typeof shot === "function"').catch(() => false); n++) {
        if (n > 200) throw new Error('tour.js does not run: node --check film/tour/tour.js');
        await new Promise(ok => setTimeout(ok, 50));
    }
    await run('ready()'); return run;
}
try {
    if (what === 'desk') {
        const run = await open(`lang=${lang}&page`); writeFileSync(out, Buffer.from(await run('desk()'), 'base64'));
    } else if (what === 'still') {
        const run = await open(`lang=${lang}`), many = from.split(',');
        for (const t of many) writeFileSync(many.length > 1 ? out.replace('.', `-${t}.`) : out, Buffer.from(await run(`shot(${t})`), 'base64'));
    } else if (what === 'times') {
        const run = await open(`lang=${lang}`); console.log((await run('SCENES.map(s => `${s[0]} ${s.start.toFixed(2)} ${s[1].toFixed(2)}`)')).join('\n'));
    } else {
        const pages = await Promise.all(Array.from({ length: +(process.env.PAGES ?? 6) }, () => open(`lang=${lang}`)));
        const total = await pages[0]('total'), a = +(from ?? 0), n = Math.round(((to ? +to : total) - a) * fps);
        const ff = spawn('ffmpeg', ['-y', '-v', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', fps, '-i', '-', '-c:v', 'libx264', '-preset', 'medium', '-crf', '17', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', out], { stdio: ['pipe', 'inherit', 'inherit'] });
        const done = new Map(); let next = 0, written = 0;
        const flush = async () => { while (done.has(written)) { const b = done.get(written); done.delete(written++); if (!ff.stdin.write(b)) await new Promise(ok => ff.stdin.once('drain', ok)); } };
        let line = Promise.resolve();
        await Promise.all(pages.map(async run => { while (next < n) { const i = next++; done.set(i, Buffer.from(await run(`shot(${a + i / fps})`), 'base64')); line = line.then(flush); } }));
        await line; ff.stdin.end(); await new Promise(ok => ff.on('close', ok)); console.log(`${n} frames`);
    }
} finally {
    await send('Browser.close').catch(() => { }); server.close(); await new Promise(ok => browser.exitCode === null ? browser.once('exit', ok) : ok());
    try { rmSync(home, { recursive: true, force: true, maxRetries: 5 }); } catch { }
    process.exit();
}
