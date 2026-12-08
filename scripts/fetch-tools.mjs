// Downloads the third-party tools NEXORA bundles and checks each one against a
// pinned SHA-256 before it can end up in a build. Run: npm run fetch:tools
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const TOOLS = [
  {
    // Microsoft/Intel PresentMon (MIT). Reads frame times for the FPS meter.
    file: 'tools/bin/PresentMon.exe',
    url: 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.0/PresentMon-2.6.0-x64.exe',
    sha256: 'b2a706bc6ad475749e3b7e3409263aa1e6906d45bdcf993f6dbc0f660188f1af',
  },
];

const sha = (buf) => createHash('sha256').update(buf).digest('hex');

for (const t of TOOLS) {
  const dest = join(root, t.file);
  if (existsSync(dest) && sha(readFileSync(dest)) === t.sha256) {
    console.log(`ok     ${t.file}`);
    continue;
  }
  const res = await fetch(t.url, { redirect: 'follow' });
  if (!res.ok) throw new Error(`Download failed (${res.status}): ${t.url}`);
  const buf = Buffer.from(await res.arrayBuffer());
  const got = sha(buf);
  if (got !== t.sha256) throw new Error(`Checksum mismatch for ${t.file}: got ${got}, expected ${t.sha256}`);
  mkdirSync(dirname(dest), { recursive: true });
  writeFileSync(dest, buf);
  console.log(`fetched ${t.file}`);
}
