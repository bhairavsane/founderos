import React, { useEffect, useRef } from 'react';
import { SearchResultItem } from '../types.ts';
import { FileTypeBadge } from './ui/FileTypeBadge';

const UUID_SEGMENT_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?:[_-].*)?$/i;
const RAW_PDF_SYNTAX_RE = /(?:endobj|endstream|\/flatedecode|\/objstm|startxref|\b\d+\s+\d+\s+obj\b)/i;

export function formatShortParent(filePath: string): string {
  const parts = filePath.replace(/\\/g, '/').split('/').filter(Boolean);
  if (parts.length <= 1) return '';
  const cleaned: string[] = [];
  for (const seg of parts.slice(0, -1)) {
    if (UUID_SEGMENT_RE.test(seg) || seg.length >= 32 && /^[0-9a-f_-]+$/i.test(seg)) continue;
    const prev = cleaned[cleaned.length - 1];
    if (prev && prev.toLowerCase() === seg.toLowerCase()) continue;
    cleaned.push(seg);
  }
  return cleaned.slice(-2).join('/');
}

export function cleanRowSnippet(raw: string): string {
  if (!raw || RAW_PDF_SYNTAX_RE.test(raw)) return '';
  return raw
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/(\*\*|__|~~|`)/g, '')
    .replace(/(^|\s)#{1,6}\s+/g, '$1')
    .replace(/^\s*>\s*/gm, '')
    .replace(/D:\d{8,}[+\-\dZ']*/g, ' ')
    .replace(/\\?\((?:unspecified|opensource)\\?\)?/gi, ' ')
    .replace(/ReportLab PDF Library(?:\s*-\s*)?/gi, ' ')
    .replace(/\\\(/g, '(')
    .replace(/\\\)/g, ')')
    .replace(/\\[()]/g, ' ')
    .replace(/\s+-\s+(?=\s|$)/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export function formatRowSubtitle(item: SearchResultItem): string {
  const cleaned = cleanRowSnippet(item.snippet);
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
        background: selected ? 'rgba(59, 130, 246, 0.22)' : 'transparent',
        border: selected ? '1px solid rgba(147, 197, 253, 0.35)' : '1px solid transparent',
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
        {item.timestampOrPage && (
          <span
            style={{
              fontSize: '10px',
              padding: '1px 6px',
              borderRadius: '4px',
              background: selected ? 'rgba(255,255,255,0.14)' : 'rgba(255,255,255,0.06)',
              color: selected ? '#e2e8f0' : '#94a3b8',
              flexShrink: 0,
            }}
          >
            {item.timestampOrPage}
          </span>
        )}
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
