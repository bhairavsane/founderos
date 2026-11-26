import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Modality, SearchResultItem } from '../types';
import { Sparkles } from './Icons';
import { searchFounderOS, openSourceFile } from '../services/api';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';
import { SearchField } from './ui/SearchField';
import { SearchZeroState } from './search/SearchZeroState';
import { SearchResultList } from './search/SearchResultList';
import { SearchModalityTabs } from './search/SearchModalityTabs';
import { formatShortcut, isMac } from '../utils/platform';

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
  const [primaryResults, setPrimaryResults] = useState<SearchResultItem[]>([]);
  const [relatedResults, setRelatedResults] = useState<SearchResultItem[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [showSkeleton, setShowSkeleton] = useState(false);
  const [previewItem, setPreviewItem] = useState<SearchResultItem | null>(null);
  const [recents, setRecents] = useState<string[]>(() => {
    try {
      return JSON.parse(localStorage.getItem(RECENT_KEY) || '[]');
    } catch {
      return [];
    }
  });

  const inputRef = useRef<HTMLInputElement>(null);
  const searchSeqRef = useRef(0);
  const allResults = [...primaryResults, ...relatedResults];
  const shortcutPrefix = isMac() ? 'Cmd' : 'Ctrl';

  const saveRecent = useCallback((term: string) => {
    const trimmed = term.trim();
    if (!trimmed) return;
    setRecents((prev) => {
      const next = [trimmed, ...prev.filter((r) => r.toLowerCase() !== trimmed.toLowerCase())].slice(0, 5);
      try {
        localStorage.setItem(RECENT_KEY, JSON.stringify(next));
      } catch {
        /* storage full */
      }
      return next;
    });
  }, []);

  const clearRecents = useCallback(() => {
    setRecents([]);
    try {
      localStorage.removeItem(RECENT_KEY);
    } catch {
      /* ignore */
    }
  }, []);

  const executeSearch = useCallback((q: string, mod: Modality | 'all') => {
    const reqSeq = ++searchSeqRef.current;
    if (!q.trim()) {
      setPrimaryResults([]);
      setRelatedResults([]);
      setSelectedId(null);
      setShowSkeleton(false);
      return;
    }

    const skeletonTimer = setTimeout(() => {
      if (searchSeqRef.current === reqSeq) setShowSkeleton(true);
    }, 180);

    searchFounderOS(q, mod)
      .then((res) => {
        clearTimeout(skeletonTimer);
        if (searchSeqRef.current !== reqSeq) return;
        setShowSkeleton(false);
        const filtered = res.filter((r) => mod === 'all' || r.modality === mod);
        const primary: SearchResultItem[] = [];
        const related: SearchResultItem[] = [];

        filtered.forEach((r) => {
          if (r.matchType === 'vector_semantic') related.push(r);
          else primary.push(r);
        });

        setPrimaryResults(primary);
        setRelatedResults(related);
        setSelectedId((prev) => (prev && filtered.some((r) => r.id === prev) ? prev : filtered[0]?.id ?? null));
        saveRecent(q);
      })
      .catch(() => {
        clearTimeout(skeletonTimer);
        if (searchSeqRef.current === reqSeq) setShowSkeleton(false);
      });
  }, [saveRecent]);

  useEffect(() => {
    inputRef.current?.focus();
    const handleFocusSearch = () => {
      inputRef.current?.focus();
      inputRef.current?.select();
    };
    window.addEventListener('founderos:focus-search', handleFocusSearch);
    return () => window.removeEventListener('founderos:focus-search', handleFocusSearch);
  }, []);

  useEffect(() => {
    const handler = setTimeout(() => executeSearch(query, activeModality), 150);
    return () => clearTimeout(handler);
  }, [query, activeModality, executeSearch]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const isInput = e.target === inputRef.current;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const idx = allResults.findIndex((r) => r.id === selectedId);
      const nextIdx = e.key === 'ArrowDown' ? Math.min(idx + 1, allResults.length - 1) : Math.max(idx - 1, 0);
      if (allResults[nextIdx]) setSelectedId(allResults[nextIdx].id);
    } else if (e.key === 'Enter') {
      const item = allResults.find((r) => r.id === selectedId);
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
      const item = allResults.find((r) => r.id === selectedId);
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

      {showSkeleton && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', marginBottom: '16px' }}>
          {[1, 2, 3].map((i) => (
            <div key={i} style={{ height: '72px', borderRadius: 'var(--radius-md)', background: 'var(--color-surface)', animation: 'pulse 1.5s infinite' }} />
          ))}
        </div>
      )}

      {allResults.length > 0 && onAskAboutResults && (
        <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: '12px' }}>
          <button
            onClick={() => onAskAboutResults(query)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              background: 'var(--color-surface)',
              border: '1px solid var(--color-hairline)',
              color: 'var(--color-text)',
              borderRadius: 'var(--radius-md)',
              padding: '6px 14px',
              fontSize: 'var(--text-xs)',
              fontWeight: 500,
              cursor: 'pointer',
            }}
          >
            <Sparkles size={14} />
            Ask FounderOS about these results
          </button>
        </div>
      )}

      {!query.trim() && (
        <SearchZeroState
          onSelectQuery={(q) => setQuery(q)}
          recentSearches={recents}
          onClearRecents={clearRecents}
          shortcutPrefix={shortcutPrefix}
        />
      )}

      {query.trim() && allResults.length === 0 && !showSkeleton && (
        <div style={{ background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-md)', padding: '36px 20px', textAlign: 'center', color: 'var(--color-secondary)', fontSize: 'var(--text-sm)' }}>
          No matching records found for "{query}". Try checking another modality or adding folders in Library.
        </div>
      )}

      {allResults.length > 0 && (
        <SearchResultList
          primaryResults={primaryResults}
          relatedResults={relatedResults}
          selectedId={selectedId}
          highlightQuery={query}
          onSelect={setSelectedId}
          onPreview={setPreviewItem}
        />
      )}

      <SearchResultPreviewModal item={previewItem} onClose={() => setPreviewItem(null)} onOpenSource={openSourceFile} />
    </div>
  );
};
