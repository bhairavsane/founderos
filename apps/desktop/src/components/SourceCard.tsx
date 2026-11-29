import React from 'react';
import { SourceChunk } from '../types';
import { ExternalLink } from './Icons';
import { FileTypeBadge } from './ui/FileTypeBadge';
import { cleanRowSnippet, formatShortParent } from './HUDResultRow';

interface SourceCardProps {
  index: number;
  chunk: SourceChunk;
  onOpen: (filePath: string) => void;
}

function getFileTypeInfo(chunk: SourceChunk): {
  isCode: boolean;
  typeLabel: string;
  isDerived: boolean;
} {
  const ext = chunk.displayName.split('.').pop()?.toLowerCase() || '';
  const isCode = ['rs', 'ts', 'tsx', 'js', 'py', 'go', 'sql', 'sh', 'toml', 'json', 'yaml', 'yml'].includes(ext);

  if (isCode) {
    return { isCode: true, typeLabel: ext.toUpperCase(), isDerived: false };
  }
  if (chunk.modality === 'audio') {
    return { isCode: false, typeLabel: 'Transcript', isDerived: true };
  }
  if (chunk.modality === 'video') {
    return { isCode: false, typeLabel: 'Video Frame', isDerived: true };
  }
  if (chunk.modality === 'image') {
    return { isCode: false, typeLabel: 'Image', isDerived: false };
  }
  if (ext === 'pdf') {
    return { isCode: false, typeLabel: 'PDF', isDerived: false };
  }
  return { isCode: false, typeLabel: 'Text', isDerived: false };
}

function formatLocation(chunk: SourceChunk, isCode: boolean): string | null {
  if (!isCode && typeof chunk.pageNumber === 'number' && chunk.pageNumber > 0) {
    return `Page ${chunk.pageNumber}`;
  }
  const isMedia = chunk.modality === 'audio' || chunk.modality === 'video';
  if (
    isMedia &&
    typeof chunk.timestampStart === 'number' &&
    typeof chunk.timestampEnd === 'number' &&
    chunk.timestampEnd > 0
  ) {
    const sMin = Math.floor(chunk.timestampStart / 60);
    const sSec = Math.floor(chunk.timestampStart % 60);
    const eMin = Math.floor(chunk.timestampEnd / 60);
    const eSec = Math.floor(chunk.timestampEnd % 60);
    const pad = (n: number) => String(n).padStart(2, '0');
    return `${pad(sMin)}:${pad(sSec)} - ${pad(eMin)}:${pad(eSec)}`;
  }
  return null;
}

export const SourceCard: React.FC<SourceCardProps> = ({ index, chunk, onOpen }) => {
  const { isCode, typeLabel, isDerived } = getFileTypeInfo(chunk);
  const location = formatLocation(chunk, isCode);
  const shortDir = formatShortParent(chunk.filePath);
  const cleanExcerpt = isCode ? chunk.excerpt : (cleanRowSnippet(chunk.excerpt) || chunk.excerpt);

  return (
    <div
      style={{
        background: 'var(--color-surface)',
        border: 'none',
        borderRadius: 'var(--radius-sm)',
        padding: '10px 14px',
        display: 'flex',
        flexDirection: 'column',
        gap: '6px',
        boxShadow: 'inset 0 1px 0 0 rgba(255, 255, 255, 0.04)',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap', minWidth: 0 }}>
          <span style={{ color: 'var(--color-text)', fontWeight: 600, fontSize: '11px' }}>[{index}]</span>
          <FileTypeBadge fileName={chunk.displayName} showLabel={false} iconSize={13} />
          <span style={{ color: 'var(--color-text)', fontWeight: 500, fontSize: '12px' }}>{chunk.displayName}</span>
          {shortDir && (
            <span style={{ color: 'var(--color-muted)', fontSize: '11px', fontFamily: 'var(--font-mono)' }}>{shortDir}</span>
          )}
          {location && (
            <span style={{ color: 'var(--color-secondary)', fontSize: '11px' }}>({location})</span>
          )}
          <span
            style={{
              fontSize: '10px',
              padding: '1px 6px',
              borderRadius: '3px',
              background: 'var(--color-hairline)',
              color: isDerived ? 'var(--color-warning)' : 'var(--color-secondary)',
              fontWeight: 500,
            }}
          >
            {typeLabel}{isDerived ? ' · Derived' : ''}
          </span>
        </div>
        <button
          onClick={() => onOpen(chunk.filePath)}
          style={{
            background: 'transparent',
            border: 'none',
            color: 'var(--color-secondary)',
            cursor: 'pointer',
            display: 'flex',
            alignItems: 'center',
            gap: '4px',
            fontSize: '11px',
            padding: '2px 6px',
          }}
          title="Open source file"
        >
          <ExternalLink size={12} />
          <span>Open</span>
        </button>
      </div>

      <div
        style={{
          fontSize: '12px',
          color: 'var(--color-secondary)',
          lineHeight: 1.5,
          fontFamily: isCode ? 'var(--font-mono)' : 'var(--font-sans)',
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-word',
          maxHeight: '120px',
          overflowY: 'auto',
          background: isCode ? 'var(--color-canvas)' : 'transparent',
          padding: isCode ? '6px 8px' : 0,
          borderRadius: '4px',
        }}
      >
        {cleanExcerpt}
      </div>
    </div>
  );
};
