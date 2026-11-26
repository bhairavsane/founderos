import React, { useState, useRef, useEffect } from 'react';
import { SearchResultItem } from '../types.ts';
import { Search } from './Icons';
import { openSourceFile, hideHud } from '../services/api';
import { HUDPreviewPane } from './HUDPreviewPane';
import { HUDActionDrawer } from './HUDActionDrawer';
import { HUDModeSwitch } from './HUDModeSwitch';
import { HUDAskPanel } from './HUDAskPanel';
import { HUDClipboardPane, parseClipQueryPrefix } from './HUDClipboardPane';
import { useTwoPhaseSearch } from '../hooks/useTwoPhaseSearch';
import { executeHUDAction, getHUDActions, HUDActionId } from '../utils/hudActions';
import { HUDMode, resolveHUDKeyTransition } from '../utils/hudKeyState';

export const SummonHUD: React.FC = () => {
  const [query, setQuery] = useState('');
  const [mode, setMode] = useState<HUDMode>('search');
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [drawerIndex, setDrawerIndex] = useState(0);
  const [pinnedHit, setPinnedHit] = useState<SearchResultItem | null>(null);
  const [askSubmitSeq, setAskSubmitSeq] = useState(0);
  const [statusPill, setStatusPill] = useState<{ ok: boolean; text: string } | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const clipParsed = parseClipQueryPrefix(query);
  const effectiveMode: HUDMode = clipParsed.isClip ? 'clipboard' : mode;
  const searchQuery = effectiveMode === 'search' ? query : '';
  const { results, selectedId, setSelectedId, lockCursor, isSemanticPending, semanticOffline } =
    useTwoPhaseSearch({ query: searchQuery, modality: 'all' });

  const primaryResults = results.filter((r) => r.matchType !== 'vector_semantic');
  const relatedResults = results.filter((r) => r.matchType === 'vector_semantic');
  const selectedItem = results.find((r) => r.id === selectedId) ?? null;
  const actions = getHUDActions(selectedItem);

  useEffect(() => {
    if (!selectedItem && drawerOpen) setDrawerOpen(false);
  }, [selectedItem, drawerOpen]);

  useEffect(() => {
    if (!statusPill) return;
    const timer = setTimeout(() => setStatusPill(null), 2400);
    return () => clearTimeout(timer);
  }, [statusPill]);

  const focusInputSoon = () => {
    inputRef.current?.focus();
    if (typeof requestAnimationFrame === 'function') requestAnimationFrame(() => inputRef.current?.focus());
  };

  const runAction = async (actionId: HUDActionId) => {
    const outcome = await executeHUDAction(actionId, selectedItem, {
      onPinAskContext: (hit) => {
        setPinnedHit(hit);
        setMode('ask');
        setQuery('');
        focusInputSoon();
      },
    });
    if (outcome.closeDrawer) {
      setDrawerOpen(false);
      focusInputSoon();
    }
    if (!outcome.hideHud) setStatusPill({ ok: outcome.ok, text: outcome.message });
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (!drawerOpen && mode === 'ask' && e.key === 'Enter') {
      e.preventDefault();
      setAskSubmitSeq((s) => s + 1);
      return;
    }
    const selectedIndex = results.findIndex((r) => r.id === selectedId);
    const cmd = resolveHUDKeyTransition(
      { mode: effectiveMode, drawerOpen, drawerIndex, actionCount: actions.length, hasSelection: selectedItem !== null, hasPinnedContext: pinnedHit !== null, resultsCount: results.length, selectedIndex },
      e.key
    );
    if (cmd.preventDefault) e.preventDefault();
    if (cmd.type === 'open_drawer') { setDrawerIndex(0); setDrawerOpen(true); }
    else if (cmd.type === 'close_drawer') { setDrawerOpen(false); focusInputSoon(); }
    else if (cmd.type === 'move_drawer_index') setDrawerIndex(cmd.index);
    else if (cmd.type === 'run_drawer_action' && actions[cmd.actionIndex]) void runAction(actions[cmd.actionIndex].id);
    else if (cmd.type === 'move_result' && results[cmd.index]) setSelectedId(results[cmd.index].id, true);
    else if (cmd.type === 'open_selected' && selectedItem) { void openSourceFile(selectedItem.filePath); void hideHud(); }
    else if (cmd.type === 'clear_context_or_mode') { if (clipParsed.isClip) setQuery(''); setPinnedHit(null); setMode('search'); focusInputSoon(); }
    else if (cmd.type === 'hide_hud') void hideHud();
  };

  return (
    <div
      onKeyDown={handleKeyDown}
      style={{ position: 'relative', width: '100vw', height: '100vh', background: 'rgba(10, 13, 20, 0.95)', backdropFilter: 'blur(20px)', display: 'flex', flexDirection: 'column', boxSizing: 'border-box', border: '1px solid #1e293b', borderRadius: '12px', overflow: 'hidden', boxShadow: '0 25px 50px -12px rgba(0, 0, 0, 0.75)' }}
    >
      <HUDModeSwitch mode={effectiveMode} onChangeMode={setMode} pinnedHit={pinnedHit} onClearPin={() => setPinnedHit(null)} />

      <div style={{ display: 'flex', alignItems: 'center', gap: '12px', padding: '14px 18px', borderBottom: '1px solid var(--border)', background: 'rgba(255, 255, 255, 0.02)' }}>
        <Search size={18} />
        <input
          ref={inputRef}
          autoFocus
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={effectiveMode === 'ask' ? 'Ask about pinned context or your company memory...' : effectiveMode === 'clipboard' ? 'Filter clipboard timeline or type #clip query...' : 'Quick summon: search files, quotes, or #clip timeline...'}
          style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: 'var(--text)', fontSize: '15px' }}
        />
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '10px', color: 'var(--muted)', flexShrink: 0 }}>
          {effectiveMode === 'search' && query.trim() && isSemanticPending && <span style={{ color: 'var(--accent, #60a5fa)' }}>Semantic…</span>}
          {effectiveMode === 'search' && query.trim() && !isSemanticPending && semanticOffline && (
            <span style={{ background: '#1e293b', padding: '2px 6px', borderRadius: '4px' }}>Lexical only</span>
          )}
        </div>
      </div>

      {effectiveMode === 'ask' && <HUDAskPanel query={query} pinnedHit={pinnedHit} submitSeq={askSubmitSeq} />}

      {effectiveMode === 'clipboard' && (
        <HUDClipboardPane query={query} onCopyText={(txt) => { void navigator.clipboard?.writeText(txt); setStatusPill({ ok: true, text: 'Copied item' }); }} />
      )}

      {effectiveMode === 'search' && (
        <div style={{ flex: 1, display: 'flex', overflow: 'hidden' }}>
          <div style={{ flex: '0 0 54%', overflowY: 'auto', padding: '12px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
            {results.length === 0 ? (
              <div style={{ textAlign: 'center', color: 'var(--muted)', fontSize: '12px', padding: '48px 16px' }}>
                {query.trim() ? `No results for "${query}"` : 'Type a query to search company memory'}
              </div>
            ) : (
              <>
                {primaryResults.map((r) => (
                  <HUDResultItem key={r.id} item={r} selected={r.id === selectedId} onSelect={() => setSelectedId(r.id, true)} onHover={lockCursor} onOpen={() => { void openSourceFile(r.filePath); void hideHud(); }} />
                ))}
                {relatedResults.length > 0 && (
                  <div style={{ marginTop: '8px' }}>
                    <div style={{ fontSize: '10px', fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase', padding: '4px 8px' }}>
                      Related Semantic
                    </div>
                    {relatedResults.map((r) => (
                      <HUDResultItem key={r.id} item={r} selected={r.id === selectedId} onSelect={() => setSelectedId(r.id, true)} onHover={lockCursor} onOpen={() => { void openSourceFile(r.filePath); void hideHud(); }} />
                    ))}
                  </div>
                )}
              </>
            )}
          </div>
          <HUDPreviewPane item={selectedItem} query={query} />
        </div>
      )}

      {statusPill && (
        <div
          role="status"
          aria-live="polite"
          style={{ position: 'absolute', left: '16px', bottom: '38px', zIndex: 35, padding: '4px 10px', borderRadius: '6px', fontSize: '11px', fontWeight: 500, pointerEvents: 'none', background: statusPill.ok ? 'rgba(22, 101, 52, 0.92)' : 'rgba(127, 29, 29, 0.92)', border: statusPill.ok ? '1px solid rgba(34, 197, 94, 0.45)' : '1px solid rgba(239, 68, 68, 0.45)', color: statusPill.ok ? '#bbf7d0' : '#fecaca' }}
        >
          {statusPill.text}
        </div>
      )}

      <HUDActionDrawer open={drawerOpen} item={selectedItem} activeIndex={drawerIndex} onSelectIndex={setDrawerIndex} onExecute={(id) => void runAction(id)} onClose={() => { setDrawerOpen(false); focusInputSoon(); }} />

      <div style={{ display: 'flex', justifyContent: 'space-between', padding: '6px 16px', borderTop: '1px solid var(--border)', fontSize: '10px', color: 'var(--muted)', background: 'rgba(15, 23, 42, 0.55)' }}>
        <span>↑↓ Navigate · Enter Open · Tab Quick Actions</span>
        <span>Esc {drawerOpen ? 'Close Drawer' : pinnedHit ? 'Clear Context' : 'Dismiss'}</span>
      </div>
    </div>
  );
};

interface HUDResultItemProps {
  item: SearchResultItem;
  selected: boolean;
  onSelect: () => void;
  onHover: () => void;
  onOpen: () => void;
}

const HUDResultItem: React.FC<HUDResultItemProps> = ({ item, selected, onSelect, onHover, onOpen }) => (
  <div onClick={onSelect} onMouseEnter={onHover} onDoubleClick={onOpen} style={{ padding: '8px 12px', borderRadius: '6px', background: selected ? '#1d4ed8' : 'transparent', color: selected ? '#fff' : 'var(--text)', display: 'flex', alignItems: 'center', justifyContent: 'space-between', cursor: 'pointer', fontSize: '13px' }}>
    <div style={{ display: 'flex', alignItems: 'center', gap: '8px', overflow: 'hidden' }}>
      <span style={{ fontWeight: 500, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{item.fileName}</span>
      <span style={{ fontSize: '10px', opacity: 0.75, textTransform: 'uppercase' }}>{item.modality}</span>
    </div>
    <span style={{ fontSize: '11px', opacity: 0.6 }}>{(item.score * 100).toFixed(0)}%</span>
  </div>
);
