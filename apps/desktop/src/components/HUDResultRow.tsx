import React, { useEffect, useRef } from 'react';
import { SearchResultItem } from '../types.ts';
import { FileTypeBadge } from './ui/FileTypeBadge';

const UUID_SEGMENT_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?:[_-].*)?$/i;

export function formatShortParent(filePath: string): string {
  const parts = filePath.replace(/\\/g, '/').split('/').filter(Boolean);
  if (parts.length <= 1) return '';
  const parents = parts.slice(0, -1).filter((seg) => !UUID_SEGMENT_RE.test(seg) && seg.length < 36);
  return parents.slice(-2).join('/');
}

export function formatRowSubtitle(item: SearchResultItem): string {
  const cleaned = item.snippet.replace(/\s+/g, ' ').trim();
  const shortParent = formatShortParent(item.filePath);
  const meaningfulSnippet =
    cleaned.length > 0 && cleaned !== item.fileName && !cleaned.endsWith(': matching segment');
  if (meaningfulSnippet && shortParent) return `${shortParent} · ${cleaned}`;
  if (meaningfulSnippet) return cleaned;
  return shortParent || item.filePath;
}

interface HUDResultRowProps {
  item: SearchResultItem;
  selected: boolean;
  onSelect: () => void;
  onHover: () => void;
  onOpen: () => void;
}

export const HUDResultRow: React.FC<HUDResultRowProps> = ({
  item,
  selected,
  onSelect,
  onHover,
  onOpen,
}) => {
  const rowRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (selected) rowRef.current?.scrollIntoView?.({ block: 'nearest' });
  }, [selected]);

  const isExact = item.matchType !== 'vector_semantic';
  const matchLabel =
    item.matchType === 'hybrid_fused' ? 'Exact + AI' : item.matchType === 'lexical_fts' ? 'Exact' : 'Related';
  const subtitle = formatRowSubtitle(item);

  return (
    <div
      ref={rowRef}
      id={`hud-opt-${item.id}`}
      role="option"
      aria-selected={selected}
      title={item.filePath}
      onClick={onSelect}
      onMouseEnter={onHover}
      onDoubleClick={onOpen}
      style={{
        padding: '8px 10px',
        borderRadius: '10px',
        background: selected ? 'rgba(37, 99, 235, 0.28)' : 'transparent',
        border: selected ? '1px solid rgba(96, 165, 250, 0.45)' : '1px solid transparent',
        boxShadow: selected ? 'inset 2px 0 0 #60a5fa' : 'none',
        color: selected ? '#ffffff' : '#f8fafc',
        display: 'flex',
        flexDirection: 'column',
        gap: '3px',
        cursor: 'pointer',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '7px', minWidth: 0 }}>
        <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={14} />
        <span
          style={{
            flex: 1,
            minWidth: 0,
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
            fontSize: '13px',
            fontWeight: 500,
            color: selected ? '#ffffff' : '#f8fafc',
          }}
        >
          {item.fileName}
        </span>
        <span
          style={{
            flexShrink: 0,
            fontSize: '10px',
            fontWeight: 600,
            padding: '1px 6px',
            borderRadius: '6px',
            background: isExact ? 'rgba(16, 185, 129, 0.16)' : 'rgba(255, 255, 255, 0.08)',
            border: isExact ? '1px solid rgba(16, 185, 129, 0.28)' : '1px solid rgba(255, 255, 255, 0.1)',
            color: isExact ? '#6ee7b7' : '#cbd5e1',
          }}
        >
          {matchLabel}
        </span>
      </div>
      <div
        style={{
          paddingLeft: '30px',
          fontSize: '11.5px',
          color: selected ? '#cbd5e1' : '#94a3b8',
          whiteSpace: 'nowrap',
          overflow: 'hidden',
          textOverflow: 'ellipsis',
        }}
      >
        {subtitle}
      </div>
    </div>
  );
};
