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
    if (onCopyText) onCopyText(txt);
    else if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) void navigator.clipboard.writeText(txt);
  };

  return (
    <div style={{ flex: 1, display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '10px 18px', borderBottom: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(255, 255, 255, 0.025)', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <button type="button" onClick={() => void handleTogglePause()} style={{ padding: '4px 10px', borderRadius: '6px', border: 'none', background: status.paused ? '#15803d' : 'rgba(255, 255, 255, 0.1)', color: '#f8fafc', fontSize: '11px', fontWeight: 600, cursor: 'pointer' }}>
            {status.paused ? 'Resume Capture' : 'Pause Capture'}
          </button>
          <button type="button" onClick={() => void handleCycleRetention()} title="Toggle 7d / 30d retention" style={{ padding: '4px 8px', borderRadius: '6px', border: '1px solid rgba(255, 255, 255, 0.14)', background: 'transparent', color: '#cbd5e1', fontSize: '11px', cursor: 'pointer' }}>
            Keep: {status.retentionDays}d
          </button>
        </div>
        <button type="button" disabled={items.length === 0} onClick={() => void handleClear()} style={{ padding: '4px 9px', borderRadius: '6px', border: 'none', background: 'transparent', color: items.length ? '#fca5a5' : '#94a3b8', opacity: items.length ? 1 : 0.65, fontSize: '11px', cursor: items.length ? 'pointer' : 'default' }}>
          Clear history
        </button>
      </div>

      {status.status === 'waylandDegraded' && (
        <div role="status" style={{ margin: '10px 16px 0', padding: '8px 12px', borderRadius: '8px', background: 'rgba(245, 158, 11, 0.14)', border: '1px solid rgba(245, 158, 11, 0.35)', color: '#fde68a', fontSize: '11.5px' }}>
          {status.reason || 'Wayland session limits background clipboard monitoring.'}
        </div>
      )}

      <div style={{ flex: 1, overflowY: 'auto', padding: '12px 16px', display: 'flex', flexDirection: 'column', gap: '8px' }}>
        {items.length === 0 ? (
          <div style={{ textAlign: 'center', color: '#94a3b8', fontSize: '12px', padding: '44px 16px' }}>
            {query.trim() ? 'No matching clipboard captures found.' : 'No clipboard items captured yet.'}
          </div>
        ) : (
          items.map((item) => (
            <div key={item.id} className="hud-glass-card" style={{ padding: '10px 12px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: '10.5px', color: '#94a3b8' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
                  <span style={{ padding: '1px 6px', borderRadius: '4px', background: '#1e293b', color: '#93c5fd', textTransform: 'uppercase', fontWeight: 600 }}>{item.kind}</span>
                  {item.sourceApp && <span>{item.sourceApp}</span>}
                  {item.sourceDomain && <span>· {item.sourceDomain}</span>}
                  <span>· {formatAge(item.updatedAt)}</span>
                </div>
                <div style={{ display: 'flex', gap: '8px' }}>
                  <button type="button" onClick={() => handleCopy(item.content)} style={{ background: 'transparent', border: 'none', color: '#60a5fa', cursor: 'pointer', fontSize: '11px', padding: 0 }}>Copy</button>
                  <button type="button" onClick={() => void handleDelete(item.id)} style={{ background: 'transparent', border: 'none', color: '#f87171', cursor: 'pointer', fontSize: '11px', padding: 0 }}>Delete</button>
                </div>
              </div>
              <div style={{ fontSize: '12.5px', color: '#e2e8f0', whiteSpace: 'pre-wrap', wordBreak: 'break-word', maxHeight: '84px', overflow: 'hidden' }}>
                {item.content}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
