import { useEffect, useMemo, useState } from 'react';
import { Copy, FolderOpen, FolderSearch, HardDrive, PackageOpen, Recycle } from 'lucide-react';
import { api } from '../services/api';
import { useAction, useApp } from '../lib/app-state';
import { bytes, count, cx, shortPath } from '../lib/format';
import { Empty, PageHeader, Spinner, Tabs } from '../components/ui';
import type { ClutterScan, DiskAnalysisResult, DuplicateScanResult, KnownFolder, ShortcutScan } from '../types';

const PALETTE = ['bg-indigo', 'bg-mint', 'bg-magenta', 'bg-warn', 'bg-ok', 'bg-ink-3', 'bg-bad', 'bg-ink-2'];

export function ClutterView() {
  const [tab, setTab] = useState<'installers' | 'shortcuts' | 'large' | 'dupes'>('installers');
  const [folders, setFolders] = useState<KnownFolder[]>([]);
  const [path, setPath] = useState('');
  useEffect(() => {
    api.knownFolders().then((f) => {
      setFolders(f);
      setPath((p) => p || f.find((x) => x.id === 'downloads')?.path || f[0]?.path || '');
    });
  }, []);

  return (
    <div className="animate-fade-up">
      <PageHeader module="clutter" eyebrow="My Clutter" title="Find what's taking your space" description="Read-only scans. Nothing in your personal folders is removed unless you tick it, and it goes to the Recycle Bin.">
        <Tabs value={tab} onChange={setTab} items={[{ id: 'installers', label: 'Old installers' }, { id: 'shortcuts', label: 'Broken shortcuts' }, { id: 'large', label: 'Large files' }, { id: 'dupes', label: 'Duplicates' }]} />
      </PageHeader>
      {tab === 'installers' ? <Installers /> : tab === 'shortcuts' ? <Shortcuts /> : <>
      <div className="panel p-3 flex items-center gap-2 mb-5">
        <FolderSearch className="size-4 text-ink-3 ml-1" />
        <input className="field num flex-1" value={path} onChange={(e) => setPath(e.target.value)} aria-label="Folder to scan" placeholder="C:\Users\you\Downloads" />
        <div className="flex gap-1">
          {folders.slice(0, 5).map((f) => (
            <button key={f.id} className={cx('btn-ghost btn-sm', path === f.path && '!text-ink !bg-fg/15')} onClick={() => setPath(f.path)}>
              {f.label}
            </button>
          ))}
        </div>
      </div>
      {tab === 'large' ? <LargeFiles path={path} /> : <Duplicates path={path} />}
      </>}
    </div>
  );
}

function LargeFiles({ path }: { path: string }) {
  const [res, setRes] = useState<DiskAnalysisResult | null>(null);
  const { busy, run } = useAction();
  const scan = async () => {
    const r = await run('scan', () => api.analyze(path));
    if (r) setRes(r);
  };
  const breakdown = useMemo(() => {
    if (!res) return [];
    const e = Object.entries(res.extension_breakdown).sort((a, b) => b[1] - a[1]);
    const top = e.slice(0, 7);
    const rest = e.slice(7).reduce((a, [, v]) => a + v, 0);
    return rest > 0 ? [...top, ['other', rest] as [string, number]] : top;
  }, [res]);
  return (
    <div className="space-y-5">
      <div className="flex justify-end">
        <button className="btn-primary" disabled={!path || busy === 'scan'} onClick={scan}>
          {busy === 'scan' ? <Spinner /> : <HardDrive className="size-4" />} Analyze folder
        </button>
      </div>
      {!res ? (
        <div className="panel"><Empty icon={<HardDrive className="size-5" />} title="Pick a folder to analyze" body="NEXORA lists the biggest files and which file types use the most space." /></div>
      ) : (
        <>
          <section className="panel p-5">
            <div className="flex items-baseline justify-between mb-4">
              <div>
                <div className="num text-2xl">{bytes(res.total_scanned_bytes)}</div>
                <div className="text-xs text-ink-3 mt-1">{count(res.file_count, 'file')} in {shortPath(res.target_path, 70)}</div>
              </div>
            </div>
            <div className="flex h-3 rounded-full overflow-hidden gap-px bg-sunken">
              {breakdown.map(([ext, v], i) => (
                <div key={ext} className={PALETTE[i % PALETTE.length]} style={{ width: `${(v / Math.max(1, res.total_scanned_bytes)) * 100}%` }} title={`${ext}: ${bytes(v)}`} />
              ))}
            </div>
            <ul className="flex flex-wrap gap-x-5 gap-y-1.5 mt-3">
              {breakdown.map(([ext, v], i) => (
                <li key={ext} className="flex items-center gap-1.5 text-xs">
                  <span className={cx('size-2 rounded-sm', PALETTE[i % PALETTE.length])} />
                  <span className="num">.{ext}</span>
                  <span className="num text-ink-3">{bytes(v)}</span>
                </li>
              ))}
            </ul>
          </section>
          <section className="panel">
            <div className="px-4 py-3 border-b hairline eyebrow">Largest files</div>
            <ul>
              {res.largest_files.map((f) => (
                <li key={f.path} className="flex items-center gap-4 px-4 py-2.5 border-t hairline first:border-t-0">
                  <div className="flex-1 min-w-0">
                    <div className="font-medium truncate">{f.name}</div>
                    <div className="num text-2xs text-ink-3 truncate" data-selectable>{f.path}</div>
                  </div>
                  <span className="num">{bytes(f.size)}</span>
                  <button className="btn-ghost btn-sm" onClick={() => api.reveal(f.path).catch(() => undefined)}>
                    <FolderOpen className="size-3.5" /> Show
                  </button>
                </li>
              ))}
            </ul>
          </section>
        </>
      )}
    </div>
  );
}

function Duplicates({ path }: { path: string }) {
  const { toast } = useApp();
  const [res, setRes] = useState<DuplicateScanResult | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const { busy, run } = useAction();
  const scan = async () => {
    const r = await run('scan', () => api.duplicates(path));
    if (r) {
      setRes(r);
      // Pre-select every copy except the first of each group; the first is always kept.
      setPicked(new Set(r.duplicate_groups.flatMap((g) => g.file_paths.slice(1))));
    }
  };
  const pickedBytes = (res?.duplicate_groups ?? []).reduce((a, g) => a + g.file_paths.filter((p) => picked.has(p)).length * g.file_size, 0);
  const recycle = async () => {
    const r = await run('recycle', () => api.recycleDuplicates([...picked]), (x) => `${count(x.recycled, 'copy', 'copies')} moved to the Recycle Bin (${bytes(x.freed_bytes)})`);
    if (r) {
      setRes((cur) =>
        cur
          ? { ...cur, duplicate_groups: cur.duplicate_groups.map((g) => ({ ...g, file_paths: g.file_paths.filter((p) => !picked.has(p) || r.refused.some((x) => x.includes(p))) })).filter((g) => g.file_paths.length > 1) }
          : cur,
      );
      setPicked(new Set());
    }
  };
  // One copy of every file always stays: ticking the last unticked copy in a group isn't allowed.
  const flip = (p: string) => {
    const g = res?.duplicate_groups.find((x) => x.file_paths.includes(p));
    if (g && !picked.has(p) && g.file_paths.filter((x) => !picked.has(x)).length <= 1) {
      toast('One copy always stays, so this one is kept. Untick another copy first if you prefer to keep that one.', 'info');
      return;
    }
    setPicked((s) => {
      const n = new Set(s);
      if (n.has(p)) n.delete(p);
      else n.add(p);
      return n;
    });
  };
  const selectExtras = () => setPicked(new Set((res?.duplicate_groups ?? []).flatMap((g) => g.file_paths.slice(1))));
  return (
    <div className="space-y-5">
      <div className="flex justify-end gap-2">
        {res && res.duplicate_groups.length > 0 && (
          <>
            <button className="btn-ghost btn-sm" onClick={selectExtras}>Select all extra copies</button>
            <button className="btn-ghost btn-sm" onClick={() => setPicked(new Set())}>Clear selection</button>
          </>
        )}
        <button className="btn-primary" disabled={!path || busy === 'scan'} onClick={scan}>
          {busy === 'scan' ? <Spinner /> : <Copy className="size-4" />} Find duplicates
        </button>
      </div>
      {!res ? (
        <div className="panel"><Empty icon={<Copy className="size-5" />} title="Find exact copies" body="Files are compared byte for byte (SHA-256). Similar-looking files that differ are never matched." /></div>
      ) : !res.duplicate_groups.length ? (
        <div className="panel"><Empty icon={<Copy className="size-5" />} title="No duplicates found" body={`Checked ${count(res.total_examined_files, 'file')} over 16 KB.`} /></div>
      ) : (
        <div className="grid grid-cols-[1fr_280px] gap-5 items-start">
          <div className="space-y-3">
            {res.duplicate_groups.map((g) => (
              <section key={g.sha256_hash + g.file_paths[0]} className="panel">
                <div className="flex items-center justify-between px-4 py-2.5 border-b hairline">
                  <span className="num text-xs text-ink-2">{g.file_paths.length} copies · {bytes(g.file_size)} each</span>
                  <span className="num text-2xs text-ink-3">sha256 {g.sha256_hash.slice(0, 10)}</span>
                </div>
                <ul>
                  {g.file_paths.map((p) => (
                    <li key={p} className="flex items-center gap-3 px-4 py-2 border-t hairline first:border-t-0 text-[13px]">
                      <input type="checkbox" checked={picked.has(p)} onChange={() => flip(p)} aria-label={`Remove ${p}`} />
                      <span className="num truncate flex-1 text-ink-2" title={p} data-selectable>{shortPath(p, 96)}</span>
                      {!picked.has(p) && g.file_paths.find((x) => !picked.has(x)) === p && <span className="chip text-ok border-ok/30 bg-ok/10">kept</span>}
                      <button className="text-ink-3 hover:text-ink" onClick={() => api.reveal(p).catch(() => undefined)} aria-label="Show in Explorer">
                        <FolderOpen className="size-3.5" />
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
          <aside className="panel p-5 sticky top-0 space-y-4">
            <div>
              <div className="eyebrow">Selected copies</div>
              <div className="num text-3xl mt-2">{bytes(pickedBytes)}</div>
              <div className="text-xs text-ink-3 mt-1">{count(picked.size, 'file')}</div>
            </div>
            <button className="btn-primary w-full" disabled={!picked.size || busy === 'recycle'} onClick={recycle}>
              {busy === 'recycle' ? <Spinner /> : <Recycle className="size-4" />} Move to Recycle Bin
            </button>
            <p className="text-xs text-ink-3">Only the extra copies go, to the Recycle Bin where you can restore them. One copy of every file always stays, and NEXORA checks each file again byte for byte right before removing anything.</p>
          </aside>
        </div>
      )}
    </div>
  );
}

function Installers() {
  const [res, setRes] = useState<ClutterScan | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const { busy, run } = useAction();
  const load = () => {
    setRes(null);
    api.clutter().then((r) => { setRes(r); setPicked(new Set()); }).catch(() => setRes({ folder: '', items: [], total_bytes: 0 }));
  };
  useEffect(load, []);
  const pickedBytes = (res?.items ?? []).filter((i) => picked.has(i.path)).reduce((a, i) => a + i.size, 0);
  const recycle = async () => {
    const r = await run('recycle', () => api.recycleClutter([...picked]), (x) => `${count(x.recycled, 'file')} moved to the Recycle Bin (${bytes(x.freed_bytes)})`);
    if (r) load();
  };
  const flip = (p: string) => setPicked((s) => { const n = new Set(s); if (n.has(p)) n.delete(p); else n.add(p); return n; });
  if (!res) return <div className="panel p-8 flex justify-center"><Spinner /></div>;
  if (!res.items.length) return <div className="panel"><Empty icon={<PackageOpen className="size-5" />} title="No old installers" body="Setup files and archives over 5 MB that you downloaded more than two weeks ago show up here." /></div>;
  return (
    <div className="grid grid-cols-[1fr_280px] gap-5 items-start">
      <section className="panel">
        <div className="px-4 py-3 border-b hairline flex justify-between">
          <span className="eyebrow">In {shortPath(res.folder, 60)}</span>
          <button className="text-xs text-ink-2 hover:text-ink" onClick={() => setPicked(picked.size === res.items.length ? new Set() : new Set(res.items.map((i) => i.path)))}>
            {picked.size === res.items.length ? 'Clear' : 'Select all'}
          </button>
        </div>
        <ul>
          {res.items.map((f) => (
            <li key={f.path} className="flex items-center gap-3 px-4 py-2.5 border-t hairline first:border-t-0">
              <input type="checkbox" checked={picked.has(f.path)} onChange={() => flip(f.path)} aria-label={`Select ${f.name}`} />
              <div className="flex-1 min-w-0">
                <div className="font-medium truncate">{f.name}</div>
                <div className="text-2xs text-ink-3">{f.kind} · {f.age_days} days old</div>
              </div>
              <span className="num">{bytes(f.size)}</span>
              <button className="text-ink-3 hover:text-ink" onClick={() => api.reveal(f.path).catch(() => undefined)} aria-label="Show in Explorer">
                <FolderOpen className="size-3.5" />
              </button>
            </li>
          ))}
        </ul>
      </section>
      <aside className="panel p-5 sticky top-0 space-y-4">
        <div>
          <div className="eyebrow">Selected</div>
          <div className="num text-3xl mt-2">{bytes(pickedBytes)}</div>
          <div className="text-xs text-ink-3 mt-1">of {bytes(res.total_bytes)} found</div>
        </div>
        <button className="btn-primary w-full" disabled={!picked.size || busy === 'recycle'} onClick={recycle}>
          {busy === 'recycle' ? <Spinner /> : <Recycle className="size-4" />} Move to Recycle Bin
        </button>
        <p className="text-xs text-ink-3">Installers are usually safe to remove once the app is set up. Each file is checked again before it moves, and you can restore it from the Recycle Bin.</p>
      </aside>
    </div>
  );
}

function Shortcuts() {
  const [res, setRes] = useState<ShortcutScan | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const { busy, run } = useAction();
  const load = () => {
    setRes(null);
    api.brokenShortcuts().then((r) => { setRes(r); setPicked(new Set(r.items.map((i) => i.path))); }).catch(() => setRes({ items: [], checked: 0 }));
  };
  useEffect(load, []);
  const recycle = async () => {
    const r = await run('recycle', () => api.recycleShortcuts([...picked]), (x) => `${count(x.recycled, 'shortcut')} moved to the Recycle Bin`);
    if (r) load();
  };
  const flip = (p: string) => setPicked((s) => { const n = new Set(s); if (n.has(p)) n.delete(p); else n.add(p); return n; });
  if (!res) return <div className="panel p-8 flex justify-center"><Spinner /></div>;
  if (!res.items.length) return <div className="panel"><Empty icon={<PackageOpen className="size-5" />} title="No broken shortcuts" body={`All ${count(res.checked, 'shortcut')} on your Desktop and in your Start menu still open something.`} /></div>;
  return (
    <div className="grid grid-cols-[1fr_280px] gap-5 items-start">
      <section className="panel">
        <div className="px-4 py-3 border-b hairline flex justify-between">
          <span className="eyebrow">Their program or file is gone</span>
          <button className="text-xs text-ink-2 hover:text-ink" onClick={() => setPicked(picked.size === res.items.length ? new Set() : new Set(res.items.map((i) => i.path)))}>
            {picked.size === res.items.length ? 'Clear' : 'Select all'}
          </button>
        </div>
        <ul>
          {res.items.map((f) => (
            <li key={f.path} className="flex items-center gap-3 px-4 py-2.5 border-t hairline first:border-t-0">
              <input type="checkbox" checked={picked.has(f.path)} onChange={() => flip(f.path)} aria-label={`Select ${f.name}`} />
              <div className="flex-1 min-w-0">
                <div className="font-medium truncate">{f.name}</div>
                <div className="text-2xs text-ink-3 truncate">{f.place} · pointed to {shortPath(f.target, 70)}</div>
              </div>
              <button className="text-ink-3 hover:text-ink" onClick={() => api.reveal(f.path).catch(() => undefined)} aria-label="Show in Explorer">
                <FolderOpen className="size-3.5" />
              </button>
            </li>
          ))}
        </ul>
      </section>
      <aside className="panel p-5 sticky top-0 space-y-4">
        <div>
          <div className="eyebrow">Selected</div>
          <div className="num text-3xl mt-2">{picked.size}</div>
          <div className="text-xs text-ink-3 mt-1">of {count(res.items.length, 'broken shortcut')}</div>
        </div>
        <button className="btn-primary w-full" disabled={!picked.size || busy === 'recycle'} onClick={recycle}>
          {busy === 'recycle' ? <Spinner /> : <Recycle className="size-4" />} Move to Recycle Bin
        </button>
        <p className="text-xs text-ink-3">Usually left behind by an uninstall. Shortcuts to network drives, USB drives, Store apps and Windows Installer entries are never listed. Each one is checked again before it moves.</p>
      </aside>
    </div>
  );
}
