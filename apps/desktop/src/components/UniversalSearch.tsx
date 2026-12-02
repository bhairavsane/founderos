import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Modality, SearchResultItem } from '../types';
import { Sparkles } from './Icons';
import { openSourceFile } from '../services/api';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';
import { SearchField } from './ui/SearchField';
import { SearchZeroState } from './search/SearchZeroState';
import { SearchResultList } from './search/SearchResultList';
import { SearchModalityTabs } from './search/SearchModalityTabs';
import { formatShortcut, isMac } from '../utils/platform';
import { useTwoPhaseSearch } from '../hooks/useTwoPhaseSearch';
import { pinMemoryItem } from '../services/memoryApi';
import { Toast } from './ui';

const RECENT_KEY = 'founderos:recent-searches';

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
    window.addEventListener('founderos:focus-search', handleFocusSearch);
    return () => window.removeEventListener('founderos:focus-search', handleFocusSearch);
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
    <div onKeyDown={handleKeyDown} style={{ padding: '32px 40px', maxWidth: '960px', margin: '0 auto', width: '100%', boxSizing: 'border-box' }}>
      <div style={{ marginBottom: '24px' }}>
        <h1 style={{ fontSize: '28px', fontWeight: 600, color: 'var(--color-text)', letterSpacing: '-0.02em', margin: 0 }}>
          Universal search
        </h1>
        <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', marginTop: '4px' }}>
          Search cross-modal company memory: text documents, screenshots, slide decks, and audio meetings.
        </p>
      </div>

      <SearchField
        ref={inputRef}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery('')}
        placeholder="Search files, notes, code, and documents..."
        shortcutHint={formatShortcut('K')}
        sizeVariant="large"
      />

      <SearchModalityTabs activeModality={activeModality} onChange={setActiveModality} />

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', minHeight: '28px', marginBottom: '12px' }}>
        <div style={{ fontSize: 'var(--text-xs)', color: '#94a3b8' }}>
          {query.trim() && isSemanticPending && <span>Refining semantic matches…</span>}
          {query.trim() && !isSemanticPending && semanticOffline && (
            <span style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-sm)', padding: '2px 8px' }}>
              Lexical only
            </span>
          )}
        </div>
        {results.length > 0 && onAskAboutResults && (
          <button
            onClick={() => onAskAboutResults(query)}
            style={{
              display: 'inline-flex', alignItems: 'center', gap: '6px',
              background: 'var(--color-surface)', border: '1px solid var(--color-hairline)',
              color: 'var(--color-text)', borderRadius: 'var(--radius-md)',
              padding: '6px 14px', fontSize: 'var(--text-xs)', fontWeight: 500, cursor: 'pointer',
            }}
          >
            <Sparkles size={14} />
            Ask FounderOS about these results
          </button>
        )}
      </div>

      {showSkeleton && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', marginBottom: '16px' }}>
          {[1, 2, 3].map((i) => (
            <div key={i} style={{ height: '72px', borderRadius: 'var(--radius-md)', background: 'var(--color-surface)', animation: 'pulse 1.5s infinite' }} />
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
        <div style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-md)', padding: '36px 20px', textAlign: 'center', color: 'var(--color-secondary)', fontSize: 'var(--text-sm)' }}>
          No matching records found for "{query}". Try checking another modality or adding folders in Library.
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
            if (saved) setToastMsg({ text: `Pinned "${item.fileName}" to memory.`, variant: 'success' });
          }}
        />
      )}

      <SearchResultPreviewModal item={previewItem} highlightQuery={query} onClose={() => setPreviewItem(null)} onOpenSource={openSourceFile} />
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
