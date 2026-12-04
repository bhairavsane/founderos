import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Modality, SearchResultItem } from '../types';
import { ArrowUpRight, Command } from 'lucide-react';
import { openSourceFile, toggleHud, isTauri } from '../services/api';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';
import { SearchField } from './ui/SearchField';
import { SearchZeroState } from './search/SearchZeroState';
import { SearchResultList } from './search/SearchResultList';
import { SearchModalityTabs } from './search/SearchModalityTabs';
import { formatShortcut, isMac } from '../utils/platform';
import { useTwoPhaseSearch } from '../hooks/useTwoPhaseSearch';
import { pinMemoryItem } from '../services/memoryApi';
import { Kbd, Toast } from './ui';

const RECENT_KEY = 'nodra:recent-searches';

interface UniversalSearchProps {
  initialQuery?: string;
  onAskAboutResults?: (query: string) => void;
}

export const UniversalSearch: React.FC<UniversalSearchProps> = ({
  initialQuery = '',
  onAskAboutResults,
}) => {
  const [query, setQuery] = useState(initialQuery);
  const [activeModality, setActiveModality] = useState<Modality | 'all'>('all');
  const [previewItem, setPreviewItem] = useState<SearchResultItem | null>(null);
  const [toastMsg, setToastMsg] = useState<{ text: string; variant: 'info' | 'success' | 'warning' } | null>(null);
  const [recents, setRecents] = useState<string[]>(() => {
    try { return JSON.parse(localStorage.getItem(RECENT_KEY) || '[]'); } catch { return []; }
  });

  const inputRef = useRef<HTMLInputElement>(null);
  const shortcutPrefix = isMac() ? 'Cmd' : 'Ctrl';

  const saveRecent = useCallback((term: string) => {
    const trimmed = term.trim();
    if (!trimmed) return;
    setRecents((prev) => {
      const next = [trimmed, ...prev.filter((r) => r.toLowerCase() !== trimmed.toLowerCase())].slice(0, 5);
      try { localStorage.setItem(RECENT_KEY, JSON.stringify(next)); } catch { /* ignore */ }
      return next;
    });
  }, []);

  const clearRecents = useCallback(() => {
    setRecents([]);
    try { localStorage.removeItem(RECENT_KEY); } catch { /* ignore */ }
  }, []);

  const { results, selectedId, setSelectedId, lockCursor, phase, isSemanticPending, semanticOffline } =
    useTwoPhaseSearch({ query, modality: activeModality, onSettledWithResults: saveRecent });

  const primaryResults = results.filter((r) => r.matchType !== 'vector_semantic');
  const relatedResults = results.filter((r) => r.matchType === 'vector_semantic');
  const showSkeleton = query.trim().length > 0 && phase === 'searching' && results.length === 0;

  useEffect(() => {
    inputRef.current?.focus();
    const handleFocusSearch = () => { inputRef.current?.focus(); inputRef.current?.select(); };
    window.addEventListener('nodra:focus-search', handleFocusSearch);
    return () => window.removeEventListener('nodra:focus-search', handleFocusSearch);
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const isInput = e.target === inputRef.current;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const idx = results.findIndex((r) => r.id === selectedId);
      const nextIdx = e.key === 'ArrowDown' ? Math.min(idx + 1, results.length - 1) : Math.max(idx - 1, 0);
      if (results[nextIdx]) setSelectedId(results[nextIdx].id, true);
    } else if (e.key === 'Enter') {
      const item = results.find((r) => r.id === selectedId);
      if (item) openSourceFile(item.filePath);
    } else if (e.key === 'Escape') {
      if (previewItem) setPreviewItem(null);
      else setQuery('');
    } else if (
      (!isInput && e.code === 'Space') ||
      (isInput && ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'y')) ||
      (isInput && e.shiftKey && e.code === 'Space')
    ) {
      e.preventDefault();
      const item = results.find((r) => r.id === selectedId);
      if (item) setPreviewItem(item);
    }
  };

  return (
    <div onKeyDown={handleKeyDown} style={{ padding: '36px 44px', maxWidth: '980px', margin: '0 auto', width: '100%', boxSizing: 'border-box' }}>
      <div style={{ marginBottom: '24px', display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '16px', flexWrap: 'wrap' }}>
        <div>
          <h1 style={{ fontSize: '34px', fontWeight: 400, color: 'var(--color-text)', letterSpacing: '-0.03em', margin: 0, lineHeight: 1.1 }}>
            <span style={{ fontWeight: 300, color: 'var(--color-secondary)' }}>Search</span>{' '}
            <span style={{ fontWeight: 500 }}>your computer</span>
          </h1>
          <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', marginTop: '6px' }}>
            Find moments inside your documents, screenshots, voice notes, and recorded calls.
          </p>
        </div>
        {isTauri() && (
          <button
            type="button"
            onClick={() => void toggleHud()}
            style={{
              display: 'inline-flex', alignItems: 'center', gap: '7px',
              padding: '6px 12px', borderRadius: 'var(--radius-full)',
              background: 'var(--color-surface)', border: '1px solid var(--color-hairline)',
              color: 'var(--color-secondary)', fontSize: '12px', fontWeight: 500,
              cursor: 'pointer', boxShadow: '0 2px 8px rgba(17, 19, 23, 0.03)',
            }}
          >
            <Command size={13} />
            <span>Quick Summon</span>
            <Kbd>{isMac() ? 'Opt+Space' : 'Alt+Space'}</Kbd>
          </button>
        )}
      </div>

      <SearchField
        ref={inputRef}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery('')}
        placeholder="Search files, slides, voice notes, and screenshots..."
        shortcutHint={formatShortcut('K')}
        sizeVariant="large"
      />

      <SearchModalityTabs activeModality={activeModality} onChange={setActiveModality} />

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', minHeight: '30px', marginBottom: '12px' }}>
        <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          {query.trim() && isSemanticPending && <span>Finding deeper matches…</span>}
          {query.trim() && !isSemanticPending && semanticOffline && (
            <span style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-full)', padding: '3px 10px' }}>
              Keyword matches
            </span>
          )}
        </div>
        {results.length > 0 && onAskAboutResults && (
          <button
            type="button"
            className="nodra-btn-luminous"
            onClick={() => onAskAboutResults(query)}
            style={{
              display: 'inline-flex', alignItems: 'center', gap: '8px',
              background: '#111317', border: 'none',
              color: '#FFFFFF', borderRadius: 'var(--radius-full)',
              padding: '6px 8px 6px 14px', fontSize: 'var(--text-xs)', fontWeight: 500, cursor: 'pointer',
              boxShadow: '0 4px 12px rgba(17, 19, 23, 0.1)',
            }}
          >
            <span>Ask about these results</span>
            <span style={{ width: '20px', height: '20px', borderRadius: '50%', background: 'rgba(255, 255, 255, 0.16)', display: 'inline-flex', alignItems: 'center', justifyContent: 'center' }}>
              <ArrowUpRight size={12} />
            </span>
          </button>
        )}
      </div>

      {showSkeleton && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', marginBottom: '16px' }}>
          {[1, 2, 3].map((i) => (
            <div key={i} style={{ height: '78px', borderRadius: 'var(--radius-lg)', background: 'var(--color-surface)', animation: 'pulse 1.5s infinite' }} />
          ))}
        </div>
      )}

      {!query.trim() && (
        <SearchZeroState
          onSelectQuery={setQuery}
          recentSearches={recents}
          onClearRecents={clearRecents}
          shortcutPrefix={shortcutPrefix}
        />
      )}

      {query.trim() && results.length === 0 && !showSkeleton && phase === 'complete' && (
        <div style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-lg)', padding: '40px 24px', textAlign: 'center', color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', boxShadow: 'var(--shadow-raised)' }}>
          No matches found for &ldquo;{query}&rdquo;. Try another phrase or add folders in Library.
        </div>
      )}

      {results.length > 0 && (
        <SearchResultList
          primaryResults={primaryResults}
          relatedResults={relatedResults}
          selectedId={selectedId}
          highlightQuery={query}
          onSelect={(id) => setSelectedId(id, true)}
          onHover={lockCursor}
          onPreview={setPreviewItem}
          onPin={async (item) => {
            const saved = await pinMemoryItem(`${item.fileName}: ${item.snippet}`, item.fileName);
            if (saved) setToastMsg({ text: `Pinned "${item.fileName}".`, variant: 'success' });
          }}
        />
      )}

      <SearchResultPreviewModal item={previewItem} highlightQuery={query} onClose={() => setPreviewItem(null)} onOpenSource={openSourceFile} />
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
