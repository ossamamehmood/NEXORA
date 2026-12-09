import { useEffect } from 'react';
import { ArrowDownToLine, ExternalLink, ShieldCheck, X } from 'lucide-react';
import { openExternal } from '../services/api';
import { closeUpdate, installUpdate, useUpdates } from '../lib/updates';
import { bytes } from '../lib/format';
import { Meter } from './ui';

/** Release notes as plain text: headings bold, "- " lines as bullets. Never rendered as HTML. */
function Notes({ text }: { text: string }) {
  const lines = text
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter(Boolean)
    .slice(0, 40);
  return (
    <div className="text-[13px] text-ink-2 space-y-1.5 max-h-[240px] overflow-y-auto pr-2">
      {lines.map((l, i) =>
        /^#{1,6}\s/.test(l) ? (
          <div key={i} className="text-ink font-medium pt-1">
            {l.replace(/^#+\s*/, '')}
          </div>
        ) : /^[-*]\s/.test(l) ? (
          <div key={i} className="flex gap-2">
            <span className="text-ink-3">•</span>
            <span>{l.replace(/^[-*]\s*/, '').replace(/\*\*/g, '')}</span>
          </div>
        ) : (
          <p key={i}>{l.replace(/\*\*/g, '')}</p>
        ),
      )}
    </div>
  );
}

export function UpdateDialog() {
  const u = useUpdates();
  useEffect(() => {
    if (!u.open) return;
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && closeUpdate();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [u.open]);
  if (!u.open || !u.info) return null;
  const busy = u.phase === 'downloading' || u.phase === 'starting';
  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-shade/50" onClick={closeUpdate} role="dialog" aria-modal="true" aria-labelledby="update-title">
      <div className="panel dialog !rounded-3xl w-[520px] p-7 relative" onClick={(e) => e.stopPropagation()}>
        {!busy && (
          <button className="absolute right-4 top-4 text-ink-3 hover:text-ink" onClick={closeUpdate} aria-label="Close">
            <X className="size-4" />
          </button>
        )}
        <div className="eyebrow">Update available</div>
        <h2 id="update-title" className="font-display text-[28px] font-semibold tracking-[-0.02em] mt-2">
          NEXORA {u.info.version}
        </h2>
        <p className="text-ink-3 text-[13px] mt-1">
          You have {u.info.current}. Download size {bytes(u.info.installer_size)}.
        </p>
        <div className="mt-5">{u.info.notes ? <Notes text={u.info.notes} /> : <p className="text-[13px] text-ink-2">See what's new on GitHub.</p>}</div>

        <div className="mt-6 rounded-2xl bg-shade/20 border border-fg/10 p-4 text-[13px] text-ink-2 flex gap-3">
          <ShieldCheck className="size-4 mt-0.5 shrink-0 text-ok" />
          <span>Downloaded only from NEXORA's GitHub releases and checked against the release's SHA-256 checksum before anything runs. Your settings, history and quarantine stay as they are.</span>
        </div>

        {u.phase === 'downloading' && (
          <div className="mt-5">
            <Meter value={u.total ? (u.done / u.total) * 100 : 0} tone="magenta" />
            <div className="num text-xs text-ink-3 mt-2">
              {bytes(u.done)} of {bytes(u.total)}
            </div>
          </div>
        )}
        {u.phase === 'starting' && (
          <p className="mt-5 text-[13px] text-ok">Verified. Installing quietly in the same folder. NEXORA closes for a few seconds and opens again by itself.</p>
        )}
        {u.phase === 'error' && <p className="mt-5 text-[13px] text-warn">{u.error}</p>}

        <div className="mt-6 flex items-center gap-3">
          {u.info.in_place === false ? (
            <button className="btn-primary" onClick={() => openExternal(u.info!.page_url)}>
              <ArrowDownToLine className="size-4" /> Download from GitHub
            </button>
          ) : (
            <button className="btn-primary" onClick={installUpdate} disabled={busy}>
              <ArrowDownToLine className="size-4" /> {u.phase === 'error' ? 'Try again' : busy ? 'Updating…' : 'Update and restart'}
            </button>
          )}
          <button className="btn-ghost" onClick={() => openExternal(u.info!.page_url)} disabled={busy}>
            Release notes <ExternalLink className="size-3.5" />
          </button>
        </div>
        <p className="text-xs text-ink-3 mt-4">
          {u.info.in_place === false
            ? "This is a portable copy, so it can't replace itself. Download the new version and use it in place of this one."
            : 'No setup screens or questions. If Game Mode is on, everything it changed is put back first.'}
        </p>
      </div>
    </div>
  );
}
