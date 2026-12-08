// Renders promo.html frame by frame with headless Chrome and encodes it with ffmpeg.
//   node render.mjs proof out/proof 3 18 38 43 47      -> JPEG stills at those seconds
//   node render.mjs full out/video.mp4                 -> every frame at 30 fps (silent)
// Needs: npm i playwright-core, Google Chrome (or set CHROME=/path/to/chrome), ffmpeg.
import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import { mkdirSync, renameSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const [, , mode = 'full', out = 'out/video.mp4', ...rest] = process.argv;
const FPS = 30;
const b = await chromium.launch({ executablePath: process.env.CHROME || undefined, channel: process.env.CHROME ? undefined : 'chrome', args: ['--no-sandbox', '--allow-file-access-from-files'] });
const p = await b.newPage({ viewport: { width: 1920, height: 1080 } });
const errs = [];
p.on('pageerror', (e) => errs.push(String(e)));
await p.goto(pathToFileURL(join(here, 'promo.html')).href);
await p.evaluate(() => document.fonts.ready);
await p.waitForTimeout(800);

if (mode === 'proof') {
  mkdirSync(out, { recursive: true });
  for (const t of rest) {
    await p.evaluate((x) => window.render(x), Number(t));
    await p.screenshot({ path: `${out}/t${t}.jpg`, quality: 80, type: 'jpeg' });
  }
} else {
  mkdirSync(dirname(out), { recursive: true });
  const dur = await p.evaluate(() => window.DURATION);
  const [from = 0, to = Math.round(dur * FPS)] = rest.map(Number);
  const tmp = out.replace(/\.mp4$/, '.part.mp4');
  const ff = spawn('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'mjpeg', '-i', '-', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '17', '-pix_fmt', 'yuv420p', '-r', String(FPS), tmp], { stdio: ['pipe', 'inherit', 'inherit'] });
  for (let f = from; f < to; f++) {
    await p.evaluate((x) => window.render(x), f / FPS);
    const buf = await p.screenshot({ type: 'jpeg', quality: 92 });
    if (!ff.stdin.write(buf)) await new Promise((r) => ff.stdin.once('drain', r));
    if (f % 150 === 0) console.log(`frame ${f}/${to}`);
  }
  ff.stdin.end();
  const code = await new Promise((r) => ff.on('close', r));
  if (code === 0) renameSync(tmp, out);
  else console.log('ffmpeg failed', code);
}
if (errs.length) console.log('page errors', errs);
await b.close();
