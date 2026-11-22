import React, { useState, useEffect, useRef, useCallback } from 'react';
import { SearchResultItem } from '../types.ts';
import { Search } from './Icons';
import { searchFounderOS, openSourceFile, hideHud } from '../services/api';
import { HUDPreviewPane } from './HUDPreviewPane';

export const SummonHUD: React.FC = () => {
  const [query, setQuery] = useState('');
  const [primaryResults, setPrimaryResults] = useState<SearchResultItem[]>([]);
  const [relatedResults, setRelatedResults] = useState<SearchResultItem[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const inputRef = useRef<HTMLInputElement>(null);
  const allResults = [...primaryResults, ...relatedResults];

  const executeSearch = useCallback((q: string) => {
    if (!q.trim()) {
      setPrimaryResults([]);
      setRelatedResults([]);
      setSelectedId(null);
      return;
    }

    searchFounderOS(q, 'all')
      .then((res) => {
        const primary: SearchResultItem[] = [];
        const related: SearchResultItem[] = [];

        res.forEach((r) => {
          if (r.matchType === 'vector_semantic') {
            related.push(r);
          } else {
            primary.push(r);
          }
        });

        setPrimaryResults(primary);
        setRelatedResults(related);

        setSelectedId((prev) => {
          if (prev && res.some((r) => r.id === prev)) return prev;
          return res[0]?.id ?? null;
        });
      })
      .catch((err) => {
        console.error('HUD Search error:', err);
      });
  }, []);

  useEffect(() => {
    const handler = setTimeout(() => executeSearch(query), 80);
    return () => clearTimeout(handler);
  }, [query, executeSearch]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const idx = allResults.findIndex((r) => r.id === selectedId);
      const nextIdx = e.key === 'ArrowDown'
        ? Math.min(idx + 1, allResults.length - 1)
        : Math.max(idx - 1, 0);
      if (allResults[nextIdx]) setSelectedId(allResults[nextIdx].id);
    } else if (e.key === 'Enter') {
      const item = allResults.find((r) => r.id === selectedId);
      if (item) {
        openSourceFile(item.filePath);
        hideHud();
      }
    } else if (e.key === 'Escape') {
      hideHud();
    }
  };

  const selectedItem = allResults.find((r) => r.id === selectedId) ?? null;

  return (
    <div
      onKeyDown={handleKeyDown}
      style={{
        width: '100vw',
        height: '100vh',
        background: 'rgba(10, 13, 20, 0.95)',
        backdropFilter: 'blur(20px)',
        display: 'flex',
        flexDirection: 'column',
        boxSizing: 'border-box',
        border: '1px solid #1e293b',
        borderRadius: '12px',
        overflow: 'hidden',
        boxShadow: '0 25px 50px -12px rgba(0, 0, 0, 0.75)',
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '12px',
          padding: '16px 20px',
          borderBottom: '1px solid var(--border)',
          background: 'rgba(255, 255, 255, 0.02)',
        }}
      >
        <Search size={18} />
        <input
          ref={inputRef}
          autoFocus
          type="text"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Quick summon: search files, quotes, meetings, or code..."
          style={{
            flex: 1,
            background: 'transparent',
            border: 'none',
            outline: 'none',
            color: 'var(--text)',
            fontSize: '15px',
          }}
        />
        <div style={{ display: 'flex', gap: '8px', fontSize: '10px', color: 'var(--muted)' }}>
          <kbd style={{ background: '#1e293b', padding: '2px 6px', borderRadius: '4px' }}>ESC</kbd> dismiss
        </div>
      </div>

      <div style={{ flex: 1, display: 'flex', overflow: 'hidden' }}>
        <div style={{ flex: '0 0 55%', overflowY: 'auto', padding: '12px', display: 'flex', flexDirection: 'column', gap: '6px' }}>
          {allResults.length === 0 ? (
            <div style={{ textAlign: 'center', color: 'var(--muted)', fontSize: '12px', padding: '48px 16px' }}>
              {query.trim() ? `No results for "${query}"` : 'Type a query to search company memory'}
            </div>
          ) : (
            <>
              {primaryResults.map((r) => (
                <HUDResultItem
                  key={r.id}
                  item={r}
                  selected={r.id === selectedId}
                  onSelect={() => setSelectedId(r.id)}
                  onOpen={() => { openSourceFile(r.filePath); hideHud(); }}
                />
              ))}
              {relatedResults.length > 0 && (
                <div style={{ marginTop: '8px' }}>
                  <div style={{ fontSize: '10px', fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase', padding: '4px 8px' }}>
                    Related Semantic
                  </div>
                  {relatedResults.map((r) => (
                    <HUDResultItem
                      key={r.id}
                      item={r}
                      selected={r.id === selectedId}
                      onSelect={() => setSelectedId(r.id)}
                      onOpen={() => { openSourceFile(r.filePath); hideHud(); }}
                    />
                  ))}
                </div>
              )}
            </>
          )}
        </div>

        <HUDPreviewPane item={selectedItem} />
      </div>
    </div>
  );
};

interface HUDResultItemProps {
  item: SearchResultItem;
  selected: boolean;
  onSelect: () => void;
  onOpen: () => void;
}

const HUDResultItem: React.FC<HUDResultItemProps> = ({ item, selected, onSelect, onOpen }) => (
  <div
    onClick={onSelect}
    onDoubleClick={onOpen}
    style={{
      padding: '8px 12px',
      borderRadius: '6px',
      background: selected ? '#1d4ed8' : 'transparent',
      color: selected ? '#fff' : 'var(--text)',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      cursor: 'pointer',
      fontSize: '13px',
    }}
  >
    <div style={{ display: 'flex', alignItems: 'center', gap: '8px', overflow: 'hidden' }}>
      <span style={{ fontWeight: 500, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' }}>
        {item.fileName}
      </span>
      <span style={{ fontSize: '10px', opacity: 0.75, textTransform: 'uppercase' }}>
        {item.modality}
      </span>
    </div>
    <span style={{ fontSize: '11px', opacity: 0.6 }}>
      {(item.score * 100).toFixed(0)}%
    </span>
  </div>
);
