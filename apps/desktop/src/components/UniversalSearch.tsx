import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Modality, SearchResultItem } from '../types';
import { Search, ExternalLink } from './Icons';
import { searchFounderOS, openSourceFile } from '../services/api';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';

const MODALITIES = ['all', 'text', 'image', 'audio', 'video'] as const;

export const UniversalSearch: React.FC = () => {
  const [query, setQuery] = useState('');
  const [activeModality, setActiveModality] = useState<Modality | 'all'>('all');
  const [primaryResults, setPrimaryResults] = useState<SearchResultItem[]>([]);
  const [relatedResults, setRelatedResults] = useState<SearchResultItem[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [showSkeleton, setShowSkeleton] = useState(false);
  const [previewItem, setPreviewItem] = useState<SearchResultItem | null>(null);

  const inputRef = useRef<HTMLInputElement>(null);
  const allResults = [...primaryResults, ...relatedResults];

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
        <h1 style={{ fontSize: '24px', fontWeight: 600, color: 'var(--text)' }}>Universal Search</h1>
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
          placeholder="Search by keywords, natural language, quote, or acoustic topic..."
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
              border: '1px solid var(--border)',
              background: activeModality === m ? '#1e263d' : 'transparent',
              color: activeModality === m ? '#60a5fa' : 'var(--muted)',
              fontSize: '12px',
              cursor: 'pointer',
              textTransform: 'capitalize',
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

interface ResultCardProps {
  item: SearchResultItem;
  selected: boolean;
  onSelect: () => void;
  onPreview: () => void;
}

const ResultCard: React.FC<ResultCardProps> = ({ item, selected, onSelect, onPreview }) => (
  <div
    onClick={onSelect}
    style={{
      background: selected ? '#131b2e' : 'var(--card)',
      border: selected ? '1px solid #3b82f6' : '1px solid var(--border)',
      borderRadius: '8px',
      padding: '16px 20px',
      display: 'flex',
      flexDirection: 'column',
      gap: '8px',
      cursor: 'pointer',
      boxShadow: selected ? '0 0 0 1px #3b82f6' : 'none',
      transition: 'border-color 0.1s ease',
    }}
  >
    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
        <span style={{ fontWeight: 600, fontSize: '14px', color: 'var(--text)' }}>{item.fileName}</span>
        <span style={{ fontSize: '11px', background: '#1a2238', color: '#60a5fa', padding: '2px 8px', borderRadius: '4px', textTransform: 'uppercase', fontWeight: 600 }}>
          {item.modality}
        </span>
        {item.timestampOrPage && (
          <span style={{ fontSize: '11px', color: 'var(--muted)' }}>({item.timestampOrPage})</span>
        )}
      </div>
      <div style={{ display: 'flex', gap: '8px' }}>
        <button
          onClick={(e) => { e.stopPropagation(); onPreview(); }}
          style={{ background: '#1d4ed8', border: 'none', color: '#fff', fontSize: '12px', padding: '6px 12px', borderRadius: '6px', cursor: 'pointer' }}
        >
          Preview
        </button>
        <button
          onClick={(e) => { e.stopPropagation(); openSourceFile(item.filePath); }}
          style={{ display: 'flex', alignItems: 'center', gap: '6px', background: '#1a2238', border: '1px solid var(--border)', color: 'var(--text)', fontSize: '12px', padding: '6px 12px', borderRadius: '6px', cursor: 'pointer' }}
        >
          <ExternalLink size={12} />
          Open
        </button>
      </div>
    </div>
    <p style={{ fontSize: '13px', color: '#c4cad4', lineHeight: 1.5 }}>{item.snippet}</p>
    <div style={{ display: 'flex', gap: '12px', fontSize: '11px', color: 'var(--muted)' }}>
      <span>Score: {(item.score * 100).toFixed(1)}%</span>
      <span>Match: {item.matchType.replace('_', ' ')}</span>
    </div>
  </div>
);
