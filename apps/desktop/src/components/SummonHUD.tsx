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
import { HUDResultRow } from './HUDResultRow';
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

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onWinKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        if (drawerOpen) {
          setDrawerOpen(false);
          focusInputSoon();
        } else if (pinnedHit) {
          setPinnedHit(null);
          focusInputSoon();
        } else {
          setQuery('');
          setMode('search');
          void hideHud();
        }
      }
    };
    window.addEventListener('keydown', onWinKeyDown);
    let unlisten: (() => void) | undefined;
    if ('__TAURI_INTERNALS__' in window) {
      void import('@tauri-apps/api/event')
        .then(({ listen }) =>
          listen<boolean>('hud-visibility-changed', (ev) => {
            if (ev.payload) {
              focusInputSoon();
            }
          })
        )
        .then((fn) => { unlisten = fn; })
        .catch(() => {});
    }
    return () => {
      window.removeEventListener('keydown', onWinKeyDown);
      if (unlisten) unlisten();
    };
  }, [drawerOpen, pinnedHit]);

  const focusInputSoon = () => {
    inputRef.current?.focus();
    if (typeof requestAnimationFrame === 'function') requestAnimationFrame(() => inputRef.current?.focus());
  };

  const runAction = async (actionId: HUDActionId) => {
    const outcome = await executeHUDAction(actionId, selectedItem, {
      onPinAskContext: (hit) => { setPinnedHit(hit); setMode('ask'); setQuery(''); focusInputSoon(); },
    });
    if (outcome.closeDrawer) { setDrawerOpen(false); focusInputSoon(); }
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

  const isCompact = effectiveMode === 'search' && !query.trim() && !pinnedHit;

  return (
    <HUDGlassShell onKeyDown={handleKeyDown} compact={isCompact}>
      <div style={{ height: '56px', flexShrink: 0, display: 'flex', alignItems: 'center', gap: '10px', padding: '0 14px 0 16px', borderBottom: isCompact ? 'none' : '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(255, 255, 255, 0.03)', position: 'relative', zIndex: 2 }}>
        <Search size={17} />
        <input
          ref={inputRef}
          autoFocus
          type="text"
          spellCheck={false} autoComplete="off" autoCorrect="off" autoCapitalize="off"
          role="combobox"
          aria-label="Quick search and ask"
          aria-autocomplete="list"
          aria-controls="hud-results-listbox"
          aria-expanded={effectiveMode === 'search' && results.length > 0}
          aria-activedescendant={effectiveMode === 'search' && selectedItem ? `hud-opt-${selectedItem.id}` : undefined}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={placeholder}
          style={{ flex: 1, minWidth: 0, background: 'transparent', border: 'none', outline: 'none', color: '#f8fafc', fontSize: '14.5px' }}
        />
        {effectiveMode === 'search' && query.trim() && isSemanticPending && (
          <span style={{ fontSize: '11px', color: '#93c5fd', flexShrink: 0 }}>Refining…</span>
        )}
        {effectiveMode === 'search' && query.trim() && !isSemanticPending && semanticOffline && (
          <span style={{ fontSize: '10.5px', background: 'rgba(255, 255, 255, 0.07)', border: '1px solid rgba(255, 255, 255, 0.12)', padding: '2px 7px', borderRadius: '6px', color: '#cbd5e1', flexShrink: 0 }}>
            AI offline
          </span>
        )}
        <HUDModeSwitch mode={effectiveMode} onChangeMode={setMode} />
      </div>

      {pinnedHit && (
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', padding: '5px 16px', borderBottom: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(37, 99, 235, 0.14)', color: '#dbeafe', fontSize: '11.5px' }}>
          <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            Pinned: {pinnedHit.fileName}{pinnedHit.timestampOrPage ? ` (${pinnedHit.timestampOrPage})` : ''}
          </span>
          <button type="button" aria-label="Clear pinned context" onClick={() => setPinnedHit(null)} style={{ background: 'transparent', border: 'none', color: '#93c5fd', cursor: 'pointer', fontSize: '13px', lineHeight: 1, padding: '0 4px' }}>
            ×
          </button>
        </div>
      )}

      <div className="hud-sr-only" aria-live="polite">{statusAnnouncement}</div>

      {effectiveMode === 'ask' && <HUDAskPanel query={query} pinnedHit={pinnedHit} submitSeq={askSubmitSeq} />}

      {effectiveMode === 'clipboard' && (
        <HUDClipboardPane query={query} onCopyText={(txt) => { void navigator.clipboard?.writeText(txt); setStatusPill({ ok: true, text: 'Copied' }); }} />
      )}

      {effectiveMode === 'search' && (
        <div style={{ flex: 1, display: 'flex', overflow: 'hidden', minHeight: 0 }}>
          <div id="hud-results-listbox" className="hud-results-list" role="listbox" aria-label="Search results">
            {results.length === 0 ? (
              <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', padding: '24px' }}>
                <span style={{ textAlign: 'center', color: '#94a3b8', fontSize: '12.5px', lineHeight: 1.5, maxWidth: '240px' }}>
                  {query.trim() ? `No matches for "${query}"` : 'Type to search files, slides, images, audio & clips'}
                </span>
              </div>
            ) : (
              <>
                {primaryResults.map((r) => (
                  <HUDResultRow key={r.id} item={r} selected={r.id === selectedId} onSelect={() => setSelectedId(r.id, true)} onHover={lockCursor} onOpen={() => { void openSourceFile(r.filePath); void hideHud(); }} />
                ))}
                {relatedResults.length > 0 && (
                  <div style={{ marginTop: '6px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
                    <div style={{ fontSize: '10.5px', fontWeight: 600, color: '#94a3b8', textTransform: 'uppercase', letterSpacing: '0.05em', padding: '4px 8px 2px' }}>
                      Related Matches
                    </div>
                    {relatedResults.map((r) => (
                      <HUDResultRow key={r.id} item={r} selected={r.id === selectedId} onSelect={() => setSelectedId(r.id, true)} onHover={lockCursor} onOpen={() => { void openSourceFile(r.filePath); void hideHud(); }} />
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
        <div role="status" aria-live="polite" style={{ position: 'absolute', left: '16px', bottom: '40px', zIndex: 35, padding: '4px 10px', borderRadius: '8px', fontSize: '11px', fontWeight: 500, pointerEvents: 'none', background: statusPill.ok ? 'rgba(22, 101, 52, 0.92)' : 'rgba(127, 29, 29, 0.92)', border: statusPill.ok ? '1px solid rgba(34, 197, 94, 0.45)' : '1px solid rgba(239, 68, 68, 0.45)', color: statusPill.ok ? '#bbf7d0' : '#fecaca' }}>
          {statusPill.text}
        </div>
      )}

      <HUDActionDrawer open={drawerOpen} item={selectedItem} activeIndex={drawerIndex} onSelectIndex={setDrawerIndex} onExecute={(id) => void runAction(id)} onClose={() => { setDrawerOpen(false); focusInputSoon(); }} />

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '7px 14px', borderTop: '1px solid rgba(255, 255, 255, 0.1)', fontSize: '11px', color: '#cbd5e1', background: 'rgba(0, 0, 0, 0.18)' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px' }}><kbd className="hud-kbd">↑↓</kbd><span>Select</span></span>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px' }}><kbd className="hud-kbd">Enter</kbd><span>Open</span></span>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px' }}><kbd className="hud-kbd">Tab</kbd><span>Actions</span></span>
        </div>
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: '5px' }}>
          <kbd className="hud-kbd">Esc</kbd>
          <span>{drawerOpen ? 'Close Actions' : pinnedHit ? 'Clear Focus' : 'Close'}</span>
        </span>
      </div>
    </HUDGlassShell>
  );
};
