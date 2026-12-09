import { useEffect, useMemo, useState } from 'react';
import { ArrowUpCircle, Package, RefreshCw, Search, ShoppingBag } from 'lucide-react';
import { api } from '../services/api';
import { DeepUninstall } from './DeepUninstall';
import { Drivers } from './Drivers';
import { AdminButton } from '../components/AdminNotice';
import { useElevated } from '../lib/admin';
import { useAction } from '../lib/app-state';
import { bytes } from '../lib/format';
import { Empty, PageHeader, SkeletonRows, Spinner, Tabs } from '../components/ui';
import type { AppUpdate, InstalledApp } from '../types';

export function AppsView() {
  const [tab, setTab] = useState<'updates' | 'installed' | 'drivers'>('updates');
  const [updates, setUpdates] = useState<AppUpdate[] | null>(null);
  const [checking, setChecking] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const check = async () => {
    setChecking(true);
    setErr(null);
    try {
      setUpdates(await api.updates());
    } catch (e) {
      setErr((e as Error).message);
      setUpdates([]);
    } finally {
      setChecking(false);
    }
  };
  useEffect(() => {
    check();
  }, []);

  return (
    <div className="animate-fade-up">
      <PageHeader module="apps" eyebrow="Applications" title="Keep apps current, remove what you don't use" description="Desktop apps update through winget, Microsoft's official package manager, and Store apps through the Microsoft Store. Drivers come from Windows Update only. Deep Uninstall runs the app's own uninstaller, then removes only the leftovers that clearly belong to it.">
        <Tabs value={tab} onChange={setTab} items={[{ id: 'updates', label: 'Updates', count: updates?.length }, { id: 'installed', label: 'Installed' }, { id: 'drivers', label: 'Drivers' }]} />
      </PageHeader>
      {tab === 'updates' ? (
        <>
          <Updates updates={updates} checking={checking} err={err} onCheck={check} onDone={(id) => setUpdates((u) => u?.filter((x) => x.id !== id) ?? null)} />
          <StoreApps />
        </>
      ) : tab === 'drivers' ? (
        <Drivers />
      ) : (
        <Installed />
      )}
    </div>
  );
}

function StoreApps() {
  const { busy, run } = useAction();
  const elevated = useElevated();
  return (
    <div className="panel mt-4 px-4 py-3 flex items-center gap-4">
      <ShoppingBag className="size-5 text-ink-2 shrink-0" />
      <div className="flex-1 min-w-0">
        <div className="font-medium">Microsoft Store apps</div>
        <div className="text-xs text-ink-3">Calculator, Photos, Xbox, WhatsApp and every other app from the Store. NEXORA asks the Store to update them all in the background, without opening it.</div>
      </div>
      {elevated ? (
        <button className="btn-ghost btn-sm" disabled={!!busy} onClick={() => run('store', () => api.updateStoreApps(), (m) => m as string)}>
          {busy === 'store' ? <Spinner className="size-3.5" /> : <ArrowUpCircle className="size-3.5" />} Update Store apps
        </button>
      ) : (
        <AdminButton />
      )}
    </div>
  );
}

function Updates({ updates, checking, err, onCheck, onDone }: { updates: AppUpdate[] | null; checking: boolean; err: string | null; onCheck: () => void; onDone: (id: string) => void }) {
  const { busy, run } = useAction();
  const [all, setAll] = useState(false);
  const upgrade = async (u: AppUpdate) => {
    const r = await run(u.id, () => api.upgrade(u.id), `${u.name} updated to ${u.available_version}`);
    if (r !== undefined) onDone(u.id);
  };
  const upgradeAll = async () => {
    setAll(true);
    for (const u of updates ?? []) await upgrade(u);
    setAll(false);
  };
  return (
    <div className="panel">
      <div className="flex items-center justify-between px-4 py-3 border-b hairline">
        <span className="text-[13px] text-ink-2">{checking ? 'Checking with winget…' : err ? err : `${updates?.length ?? 0} updates available`}</span>
        <div className="flex gap-2">
          <button className="btn-ghost btn-sm" onClick={onCheck} disabled={checking || all}>
            {checking ? <Spinner className="size-3.5" /> : <RefreshCw className="size-3.5" />} Check again
          </button>
          {!!updates?.length && (
            <button className="btn-primary btn-sm" onClick={upgradeAll} disabled={all || !!busy}>
              {all ? <Spinner className="size-3.5" /> : <ArrowUpCircle className="size-3.5" />} Update all
            </button>
          )}
        </div>
      </div>
      {checking && !updates ? (
        <div className="p-4"><SkeletonRows rows={3} /></div>
      ) : !updates?.length ? (
        <Empty icon={<ArrowUpCircle className="size-5" />} title={err ? 'Updates unavailable' : 'Everything is up to date'} body={err ? 'Install "App Installer" from the Microsoft Store to enable updates.' : 'winget found no newer versions of your apps.'} />
      ) : (
        <ul>
          {updates.map((u) => (
            <li key={u.id} className="flex items-center gap-4 px-4 py-3 border-t hairline first:border-t-0">
              <div className="flex-1 min-w-0">
                <div className="font-medium truncate">{u.name}</div>
                <div className="num text-2xs text-ink-3">{u.id}</div>
              </div>
              <div className="num text-[13px] text-ink-2">{u.current_version} <span className="text-ink-3">→</span> <span className="text-ok">{u.available_version}</span></div>
              <button className="btn-ghost btn-sm w-24" disabled={busy === u.id || all} onClick={() => upgrade(u)}>
                {busy === u.id ? <Spinner className="size-3.5" /> : 'Update'}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function Installed() {
  const [apps, setApps] = useState<InstalledApp[] | null>(null);
  const [q, setQ] = useState('');
  const [sort, setSort] = useState<'name' | 'size'>('name');
  const [deep, setDeep] = useState<InstalledApp | null>(null);
  const { busy } = useAction();
  const load = () => {
    api.apps().then(setApps).catch(() => setApps([]));
  };
  useEffect(load, []);
  const rows = useMemo(() => {
    const s = q.trim().toLowerCase();
    const v = (apps ?? []).filter((a) => !s || `${a.name} ${a.publisher}`.toLowerCase().includes(s));
    return sort === 'size' ? [...v].sort((a, b) => b.estimated_size_bytes - a.estimated_size_bytes) : v;
  }, [apps, q, sort]);
  return (
    <div className="panel">
      <div className="flex items-center gap-3 p-3 border-b hairline">
        <div className="relative flex-1">
          <Search className="size-4 text-ink-3 absolute left-3 top-1/2 -translate-y-1/2" />
          <input className="field pl-9" placeholder="Search apps or publishers" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search apps" />
        </div>
        <Tabs value={sort} onChange={setSort} items={[{ id: 'name', label: 'Name' }, { id: 'size', label: 'Size' }]} />
      </div>
      {!apps ? (
        <div className="p-4"><SkeletonRows /></div>
      ) : !rows.length ? (
        <Empty icon={<Package className="size-5" />} title="No apps match" body="Try a different search." />
      ) : (
        <ul className="max-h-[calc(100vh-270px)] overflow-y-auto">
          {rows.map((a) => (
            <li key={a.id} className="flex items-center gap-4 px-4 py-2.5 border-t hairline first:border-t-0">
              <div className="flex-1 min-w-0">
                <div className="font-medium truncate">{a.name}</div>
                <div className="text-xs text-ink-3 truncate">{a.publisher}{a.version && <span className="num"> · {a.version}</span>}</div>
              </div>
              <span className="num text-[13px] text-ink-2 w-20 text-right">{a.estimated_size_bytes ? bytes(a.estimated_size_bytes) : '—'}</span>
              {a.can_uninstall ? (
                <button className="btn-ghost btn-sm w-32" disabled={busy === a.id} onClick={() => setDeep(a)}>
                  Uninstall
                </button>
              ) : (
                <span className="text-2xs text-ink-3 w-32 text-right">Use Windows Settings</span>
              )}
            </li>
          ))}
        </ul>
      )}
      {deep && (
        <DeepUninstall
          app={deep}
          onClose={(changed) => {
            setDeep(null);
            if (changed) load();
          }}
        />
      )}
    </div>
  );
}
