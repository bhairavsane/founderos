import React, { useEffect, useRef, useState } from 'react';
import { ClipboardItem, ClipboardStatusPayload } from '../types.ts';
import {
  clearClipboardHistory,
  deleteClipboardItem,
  getClipboardStatus,
  searchClipboardStream,
  setClipboardPaused,
  setClipboardRetention,
} from '../services/clipboardApi';

export interface HUDClipboardPaneProps {
  query: string;
  statusOverride?: ClipboardStatusPayload;
  itemsOverride?: ClipboardItem[];
  onCopyText?: (text: string) => void;
  onStatusChanged?: (status: ClipboardStatusPayload) => void;
}

export function parseClipQueryPrefix(raw: string): { isClip: boolean; term: string } {
  const m = raw.match(/^\s*#clip(?:\s+(.*))?$/i);
  if (!m) return { isClip: false, term: raw };
  return { isClip: true, term: (m[1] ?? '').trim() };
}

export function mergeClipboardSearchPhase2(phase1: ClipboardItem[], phase2: ClipboardItem[]): ClipboardItem[] {
  const seen = new Set(phase1.map((i) => i.id));
  return [...phase1, ...phase2.filter((i) => !seen.has(i.id))];
}

export function removeClipboardItemFromList(items: ClipboardItem[], id: string): ClipboardItem[] {
  return items.filter((it) => it.id !== id);
}

export function buildOptimisticPausedStatus(prev: ClipboardStatusPayload, nextPaused: boolean): ClipboardStatusPayload {
  return {
    ...prev,
    paused: nextPaused,
    status: prev.status === 'waylandDegraded' ? 'waylandDegraded' : (nextPaused ? 'paused' : 'active'),
  };
}

function formatAge(epochSec: number): string {
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - epochSec);
  if (diff < 60) return 'just now';
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86_400) return `${Math.floor(diff / 3600)}h ago`;
  return `${Math.floor(diff / 86_400)}d ago`;
}

export const HUDClipboardPane: React.FC<HUDClipboardPaneProps> = ({
  query,
  statusOverride,
  itemsOverride,
  onCopyText,
  onStatusChanged,
}) => {
  const [status, setStatus] = useState<ClipboardStatusPayload>(
    statusOverride ?? { status: 'active', paused: false, retentionDays: 7, reason: null }
  );
  const [items, setItems] = useState<ClipboardItem[]>(itemsOverride ?? []);
  const reqIdRef = useRef(0);

  useEffect(() => {
    if (statusOverride) { setStatus(statusOverride); return; }
    void getClipboardStatus().then((s) => setStatus(s));
  }, [statusOverride]);

  useEffect(() => {
    if (itemsOverride) { setItems(itemsOverride); return; }
    const runFetch = () => {
      const reqId = ++reqIdRef.current;
      const { term } = parseClipQueryPrefix(query);
      let p1: ClipboardItem[] = [];
      void searchClipboardStream(term, reqId, (ev) => {
        if (ev.requestId !== reqIdRef.current) return;
        if (ev.type === 'phase1') { p1 = ev.items; setItems(ev.items); }
        else if (ev.type === 'phase2') { setItems(mergeClipboardSearchPhase2(p1, ev.items)); }
      });
    };
    runFetch();
    const timer = setInterval(runFetch, 1800);
    return () => clearInterval(timer);
  }, [query, itemsOverride]);

  const handleTogglePause = async () => {
    const targetPaused = !status.paused;
    setStatus((prev) => buildOptimisticPausedStatus(prev, targetPaused));
    const next = await setClipboardPaused(targetPaused);
    setStatus(next);
    onStatusChanged?.(next);
  };

  const handleCycleRetention = async () => {
    const nextDays = status.retentionDays >= 30 ? 7 : 30;
    const next = await setClipboardRetention(nextDays);
    setStatus(next);
    onStatusChanged?.(next);
  };

  const handleDelete = async (id: string) => {
    await deleteClipboardItem(id);
    setItems((prev) => removeClipboardItemFromList(prev, id));
  };

  const handleClear = async () => {
    await clearClipboardHistory();
    setItems([]);
  };

  const handleCopy = (txt: string) => {
    if (onCopyText) {
      onCopyText(txt);
      return;
    }
    const fallbackCopy = () => {
      if (typeof document === 'undefined') return;
      const ta = document.createElement('textarea');
      ta.value = txt;
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      try { document.execCommand('copy'); } catch { /* ignore */ }
      document.body.removeChild(ta);
    };
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(txt).catch(fallbackCopy);
    } else {
      fallbackCopy();
    }
  };

  return (
    <div style={{ flex: 1, display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '10px 18px', borderBottom: '1px solid rgba(17, 19, 23, 0.06)', background: 'rgba(255, 255, 255, 0.5)', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <button type="button" onClick={() => void handleTogglePause()} style={{ padding: '4px 12px', borderRadius: '999px', border: 'none', background: status.paused ? '#0E5A47' : '#111317', color: '#FFFFFF', fontSize: '11px', fontWeight: 500, cursor: 'pointer' }}>
            {status.paused ? 'Resume Capture' : 'Pause Capture'}
          </button>
          <button type="button" onClick={() => void handleCycleRetention()} title="Toggle 7d / 30d retention" style={{ padding: '4px 10px', borderRadius: '999px', border: '1px solid rgba(17, 19, 23, 0.12)', background: '#FFFFFF', color: '#4B525E', fontSize: '11px', cursor: 'pointer' }}>
            Keep: {status.retentionDays}d
          </button>
        </div>
        <button type="button" disabled={items.length === 0} onClick={() => void handleClear()} style={{ padding: '4px 10px', borderRadius: '999px', border: 'none', background: 'transparent', color: items.length ? '#B91C1C' : '#5B6270', opacity: items.length ? 1 : 0.72, fontSize: '11px', cursor: items.length ? 'pointer' : 'default' }}>
          Clear history
        </button>
      </div>

      {status.status === 'waylandDegraded' && (
        <div role="status" style={{ margin: '10px 16px 0', padding: '8px 14px', borderRadius: '14px', background: '#FEF3C7', border: '1px solid rgba(180, 83, 9, 0.2)', color: '#92400E', fontSize: '11.5px' }}>
          {status.reason || 'Wayland session limits background clipboard monitoring.'}
        </div>
      )}

      <div style={{ flex: 1, overflowY: 'auto', padding: '12px 16px', display: 'flex', flexDirection: 'column', gap: '8px' }}>
        {items.length === 0 ? (
          <div style={{ textAlign: 'center', color: '#4B525E', fontSize: '12px', padding: '44px 16px' }}>
            {query.trim() ? 'No matching clipboard captures found.' : 'No clipboard items captured yet.'}
          </div>
        ) : (
          items.map((item) => (
            <div key={item.id} className="hud-glass-card" style={{ padding: '12px 14px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: '11px', color: '#4B525E' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                  <span style={{ padding: '1px 8px', borderRadius: '999px', background: '#F3F4F2', color: '#111317', fontWeight: 500 }}>{item.kind}</span>
                  {item.sourceApp && <span>{item.sourceApp}</span>}
                  {item.sourceDomain && <span>· {item.sourceDomain}</span>}
                  <span>· {formatAge(item.updatedAt)}</span>
                </div>
                <div style={{ display: 'flex', gap: '10px' }}>
                  <button type="button" onClick={() => handleCopy(item.content)} style={{ background: 'transparent', border: 'none', color: '#111317', fontWeight: 500, cursor: 'pointer', fontSize: '11px', padding: 0 }}>Copy</button>
                  <button type="button" onClick={() => void handleDelete(item.id)} style={{ background: 'transparent', border: 'none', color: '#B91C1C', cursor: 'pointer', fontSize: '11px', padding: 0 }}>Delete</button>
                </div>
              </div>
              <div style={{ fontSize: '12.5px', color: '#111317', whiteSpace: 'pre-wrap', wordBreak: 'break-word', maxHeight: '84px', overflow: 'hidden' }}>
                {item.content}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
