import React, { useState, useRef, useEffect } from 'react';
import { SearchResultItem } from '../types.ts';
import { Search } from './Icons';
import { openSourceFile, hideHud } from '../services/api';
import { HUDGlassShell } from './HUDGlassShell';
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

  const placeholder =
    effectiveMode === 'ask'
      ? 'Ask about this file or search across all folders...'
      : effectiveMode === 'clipboard'
        ? 'Search recent copies...'
        : 'Search files, PDFs, media, or type #clip...';

  const statusAnnouncement =
    effectiveMode === 'search' && query.trim()
      ? isSemanticPending
        ? 'Refining matches'
        : semanticOffline
          ? `Keyword only (AI offline), ${results.length} matches`
          : `${results.length} matches`
      : '';

  return (
    <HUDGlassShell onKeyDown={handleKeyDown}>
      <HUDModeSwitch mode={effectiveMode} onChangeMode={setMode} pinnedHit={pinnedHit} onClearPin={() => setPinnedHit(null)} />

      <div style={{ display: 'flex', alignItems: 'center', gap: '12px', padding: '14px 18px', borderBottom: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(255, 255, 255, 0.03)', position: 'relative', zIndex: 2 }}>
        <Search size={18} />
        <input
          ref={inputRef}
          autoFocus
          type="text"
          role="combobox"
          aria-label="Quick search and ask"
          aria-autocomplete="list"
          aria-controls="hud-results-listbox"
          aria-expanded={effectiveMode === 'search' && results.length > 0}
          aria-activedescendant={effectiveMode === 'search' && selectedItem ? `hud-opt-${selectedItem.id}` : undefined}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={placeholder}
          style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: '#f8fafc', fontSize: '15px' }}
        />
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', fontSize: '11px', color: '#cbd5e1', flexShrink: 0 }}>
          {effectiveMode === 'search' && query.trim() && isSemanticPending && <span style={{ color: '#93c5fd' }}>Refining…</span>}
          {effectiveMode === 'search' && query.trim() && !isSemanticPending && semanticOffline && (
            <span style={{ background: 'rgba(255, 255, 255, 0.08)', border: '1px solid rgba(255, 255, 255, 0.14)', padding: '2px 7px', borderRadius: '6px', color: '#cbd5e1' }}>
              Keyword only (AI offline)
            </span>
          )}
        </div>
      </div>

      <div className="hud-sr-only" aria-live="polite">{statusAnnouncement}</div>

      {effectiveMode === 'ask' && <HUDAskPanel query={query} pinnedHit={pinnedHit} submitSeq={askSubmitSeq} />}

      {effectiveMode === 'clipboard' && (
        <HUDClipboardPane query={query} onCopyText={(txt) => { void navigator.clipboard?.writeText(txt); setStatusPill({ ok: true, text: 'Copied' }); }} />
      )}

      {effectiveMode === 'search' && (
        <div style={{ flex: 1, display: 'flex', overflow: 'hidden', minHeight: 0 }}>
          <div id="hud-results-listbox" role="listbox" aria-label="Search results" style={{ flex: '0 0 46%', overflowY: 'auto', padding: '12px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
            {results.length === 0 ? (
              <div style={{ textAlign: 'center', color: '#94a3b8', fontSize: '12px', padding: '48px 16px' }}>
                {query.trim() ? `No matches for "${query}"` : 'Type to search files, slides, images, audio & clips'}
              </div>
            ) : (
              <>
                {primaryResults.map((r) => (
                  <HUDResultItem key={r.id} item={r} selected={r.id === selectedId} onSelect={() => setSelectedId(r.id, true)} onHover={lockCursor} onOpen={() => { void openSourceFile(r.filePath); void hideHud(); }} />
                ))}
                {relatedResults.length > 0 && (
                  <div style={{ marginTop: '8px' }}>
                    <div style={{ fontSize: '10.5px', fontWeight: 600, color: '#94a3b8', textTransform: 'uppercase', letterSpacing: '0.04em', padding: '4px 8px' }}>
                      Related Matches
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
          style={{ position: 'absolute', left: '16px', bottom: '38px', zIndex: 35, padding: '4px 10px', borderRadius: '8px', fontSize: '11px', fontWeight: 500, pointerEvents: 'none', background: statusPill.ok ? 'rgba(22, 101, 52, 0.92)' : 'rgba(127, 29, 29, 0.92)', border: statusPill.ok ? '1px solid rgba(34, 197, 94, 0.45)' : '1px solid rgba(239, 68, 68, 0.45)', color: statusPill.ok ? '#bbf7d0' : '#fecaca' }}
        >
          {statusPill.text}
        </div>
      )}

      <HUDActionDrawer open={drawerOpen} item={selectedItem} activeIndex={drawerIndex} onSelectIndex={setDrawerIndex} onExecute={(id) => void runAction(id)} onClose={() => { setDrawerOpen(false); focusInputSoon(); }} />

      <div style={{ display: 'flex', justifyContent: 'space-between', padding: '7px 16px', borderTop: '1px solid rgba(255, 255, 255, 0.08)', fontSize: '11px', color: '#94a3b8', background: 'rgba(255, 255, 255, 0.03)' }}>
        <span>↑↓ Select · ↵ Open · ⇥ Actions</span>
        <span>{drawerOpen ? 'Esc Close Actions' : pinnedHit ? 'Esc Clear Focus' : 'Esc Close'}</span>
      </div>
    </HUDGlassShell>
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
  <div
    id={`hud-opt-${item.id}`}
    role="option"
    aria-selected={selected}
    onClick={onSelect}
    onMouseEnter={onHover}
    onDoubleClick={onOpen}
    style={{
      padding: '8px 12px',
      borderRadius: '10px',
      background: selected ? '#1e40af' : 'transparent',
      borderLeft: selected ? '2px solid #60a5fa' : '2px solid transparent',
      color: selected ? '#ffffff' : '#f8fafc',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      cursor: 'pointer',
      fontSize: '13px',
    }}
  >
    <div style={{ display: 'flex', alignItems: 'center', gap: '8px', overflow: 'hidden' }}>
      {selected && <span aria-hidden="true" style={{ fontSize: '11px', fontWeight: 700, color: '#93c5fd' }}>▸</span>}
      <span style={{ fontWeight: 500, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>{item.fileName}</span>
      <span style={{ fontSize: '10px', color: selected ? '#dbeafe' : '#94a3b8', textTransform: 'uppercase' }}>{item.modality}</span>
    </div>
    <span style={{ fontSize: '11px', color: selected ? '#dbeafe' : '#94a3b8' }}>{(item.score * 100).toFixed(0)}%</span>
  </div>
);
