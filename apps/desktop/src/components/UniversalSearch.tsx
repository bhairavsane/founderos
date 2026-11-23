import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Modality, SearchResultItem } from '../types';
import { Search, Sparkles } from './Icons';
import { searchFounderOS, openSourceFile } from '../services/api';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';
import { ResultCard } from './ResultCard';

const MODALITIES = ['all', 'text', 'image', 'audio', 'video'] as const;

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

  const inputRef = useRef<HTMLInputElement>(null);
  const allResults = [...primaryResults, ...relatedResults];

  useEffect(() => {
    if (initialQuery && initialQuery !== query) {
      setQuery(initialQuery);
    }
  }, [initialQuery]);

  const executeSearch = useCallback((q: string, mod: Modality | 'all') => {
    if (!q.trim()) {
      setPrimaryResults([]);
      setRelatedResults([]);
      setSelectedId(null);
      setShowSkeleton(false);
      return;
    }

    const skeletonTimer = setTimeout(() => setShowSkeleton(true), 180);

    searchFounderOS(q, mod)
      .then((res) => {
        clearTimeout(skeletonTimer);
        setShowSkeleton(false);

        const filtered = res.filter((r) => mod === 'all' || r.modality === mod);
        const primary: SearchResultItem[] = [];
        const related: SearchResultItem[] = [];

        filtered.forEach((r) => {
          if (r.matchType === 'vector_semantic') {
            related.push(r);
          } else {
            primary.push(r);
          }
        });

        setPrimaryResults(primary);
        setRelatedResults(related);

        setSelectedId((prev) => {
          if (prev && filtered.some((r) => r.id === prev)) return prev;
          return filtered[0]?.id ?? null;
        });
      })
      .catch((err) => {
        clearTimeout(skeletonTimer);
        setShowSkeleton(false);
        console.error('Search failed:', err);
      });
  }, []);

  useEffect(() => {
    const handler = setTimeout(() => executeSearch(query, activeModality), 80);
    return () => clearTimeout(handler);
  }, [query, activeModality, executeSearch]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const isInput = e.target === inputRef.current;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const idx = allResults.findIndex((r) => r.id === selectedId);
      const nextIdx = e.key === 'ArrowDown'
        ? Math.min(idx + 1, allResults.length - 1)
        : Math.max(idx - 1, 0);
      if (allResults[nextIdx]) setSelectedId(allResults[nextIdx].id);
    } else if (e.key === 'Enter') {
      const item = allResults.find((r) => r.id === selectedId);
      if (item) openSourceFile(item.filePath);
    } else if (e.key === 'Escape') {
      if (previewItem) setPreviewItem(null);
      else setQuery('');
    } else if (e.code === 'Space') {
      if (!isInput) {
        e.preventDefault();
        const item = allResults.find((r) => r.id === selectedId);
        if (item) setPreviewItem(item);
      }
    }
  };

  return (
    <div onKeyDown={handleKeyDown} style={{ padding: '32px 40px', maxWidth: '960px', margin: '0 auto', width: '100%' }}>
      <div style={{ marginBottom: '24px' }}>
        <h1 style={{ fontSize: '24px', fontWeight: 600, color: 'var(--text)' }}>Universal search</h1>
        <p style={{ color: 'var(--muted)', fontSize: '13px', marginTop: '4px' }}>
          Search cross-modal company memory: text, screenshots, slide decks, and audio meetings.
        </p>
      </div>

      <div style={{ display: 'flex', alignItems: 'center', gap: '12px', background: 'var(--card)', border: '1px solid var(--border)', borderRadius: '8px', padding: '12px 16px', boxShadow: '0 4px 12px rgba(0,0,0,0.25)' }}>
        <Search size={20} />
        <input
          ref={inputRef}
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Search your files"
          style={{ flex: 1, background: 'transparent', border: 'none', outline: 'none', color: 'var(--text)', fontSize: '15px' }}
        />
      </div>

      <div style={{ display: 'flex', gap: '8px', marginTop: '16px', marginBottom: '24px' }}>
        {MODALITIES.map((m) => (
          <button
            key={m}
            onClick={() => setActiveModality(m)}
            style={{
              padding: '6px 14px',
              borderRadius: '20px',
              border: 'none',
              background: activeModality === m ? 'var(--color-panel)' : 'transparent',
              color: activeModality === m ? 'var(--color-text)' : 'var(--color-secondary)',
              fontSize: '12px',
              fontWeight: activeModality === m ? 500 : 400,
              cursor: 'pointer',
              textTransform: 'capitalize',
              boxShadow: activeModality === m ? '0 1px 3px rgba(0,0,0,0.3)' : 'none',
            }}
          >
            {m}
          </button>
        ))}
      </div>

      {showSkeleton && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', marginBottom: '16px' }}>
          {[1, 2, 3].map((i) => (
            <div key={i} style={{ height: '64px', borderRadius: '8px', background: 'rgba(255,255,255,0.04)', animation: 'pulse 1.5s infinite' }} />
          ))}
        </div>
      )}

      {allResults.length > 0 && onAskAboutResults && (
        <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: '8px' }}>
          <button
            onClick={() => onAskAboutResults(query)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              background: '#1d4ed8',
              color: '#fff',
              border: 'none',
              borderRadius: '6px',
              padding: '6px 14px',
              fontSize: '12px',
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            <Sparkles size={14} />
            Ask FounderOS about these results
          </button>
        </div>
      )}

      <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
        {allResults.length === 0 && !showSkeleton ? (
          <div style={{ background: 'var(--card)', border: '1px solid var(--border)', borderRadius: '8px', padding: '36px 20px', textAlign: 'center', color: 'var(--muted)', fontSize: '13px' }}>
            {query.trim()
              ? `No matching records found for "${query}". Try indexing more files in Library.`
              : 'Enter a search phrase above to query indexed company files and media.'}
          </div>
        ) : (
          <>
            {primaryResults.map((r) => (
              <ResultCard
                key={r.id}
                item={r}
                selected={r.id === selectedId}
                onSelect={() => setSelectedId(r.id)}
                onPreview={() => setPreviewItem(r)}
              />
            ))}
            {relatedResults.length > 0 && (
              <div style={{ marginTop: '12px' }}>
                <div style={{ fontSize: '12px', fontWeight: 600, color: 'var(--muted)', marginBottom: '8px', textTransform: 'uppercase', letterSpacing: '0.05em' }}>
                  Related Semantic Matches
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
                  {relatedResults.map((r) => (
                    <ResultCard
                      key={r.id}
                      item={r}
                      selected={r.id === selectedId}
                      onSelect={() => setSelectedId(r.id)}
                      onPreview={() => setPreviewItem(r)}
                    />
                  ))}
                </div>
              </div>
            )}
          </>
        )}
      </div>

      <SearchResultPreviewModal
        item={previewItem}
        onClose={() => setPreviewItem(null)}
        onOpenSource={openSourceFile}
      />
    </div>
  );
};
