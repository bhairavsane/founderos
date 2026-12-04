import React from 'react';
import { ArrowUpRight } from 'lucide-react';
import { SourceChunk } from '../types';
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
} {
  const ext = chunk.displayName.split('.').pop()?.toLowerCase() || '';
  const isCode = ['rs', 'ts', 'tsx', 'js', 'py', 'go', 'sql', 'sh', 'toml', 'json', 'yaml', 'yml'].includes(ext);

  if (isCode) return { isCode: true, typeLabel: ext.toUpperCase() };
  if (chunk.modality === 'audio') return { isCode: false, typeLabel: 'Audio' };
  if (chunk.modality === 'video') return { isCode: false, typeLabel: 'Video' };
  if (chunk.modality === 'image') return { isCode: false, typeLabel: 'Image' };
  if (ext === 'pdf') return { isCode: false, typeLabel: 'PDF' };
  return { isCode: false, typeLabel: 'Document' };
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
    return `${pad(sMin)}:${pad(sSec)} – ${pad(eMin)}:${pad(eSec)}`;
  }
  return null;
}

export const SourceCard: React.FC<SourceCardProps> = ({ index, chunk, onOpen }) => {
  const { isCode, typeLabel } = getFileTypeInfo(chunk);
  const location = formatLocation(chunk, isCode);
  const shortDir = formatShortParent(chunk.filePath);
  const cleanExcerpt = isCode ? chunk.excerpt : (cleanRowSnippet(chunk.excerpt) || chunk.excerpt);

  return (
    <div
      style={{
        background: 'var(--color-canvas)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-md)',
        padding: '12px 16px',
        display: 'flex',
        flexDirection: 'column',
        gap: '6px',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap', minWidth: 0 }}>
          <span style={{ color: 'var(--color-success)', fontWeight: 600, fontSize: '11px' }}>[{index}]</span>
          <FileTypeBadge fileName={chunk.displayName} showLabel={false} iconSize={13} />
          <span style={{ color: 'var(--color-text)', fontWeight: 500, fontSize: '12.5px' }}>{chunk.displayName}</span>
          {shortDir && <span style={{ color: 'var(--color-secondary)', fontSize: '11px' }}>{shortDir}</span>}
          {location && (
            <span style={{ fontSize: '11px', padding: '1px 8px', borderRadius: 'var(--radius-full)', background: 'var(--color-surface)', color: 'var(--color-secondary)' }}>
              {location}
            </span>
          )}
          <span style={{ fontSize: '10.5px', padding: '1px 8px', borderRadius: 'var(--radius-full)', background: 'var(--color-surface)', color: 'var(--color-secondary)' }}>
            {typeLabel}
          </span>
        </div>
        <button
          onClick={() => onOpen(chunk.filePath)}
          style={{
            background: 'var(--color-surface)',
            border: '1px solid var(--color-hairline)',
            borderRadius: 'var(--radius-full)',
            color: 'var(--color-text)',
            cursor: 'pointer',
            width: '26px',
            height: '26px',
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            flexShrink: 0,
          }}
          title="Open source file"
        >
          <ArrowUpRight size={13} />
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
        }}
      >
        {cleanExcerpt}
      </div>
    </div>
  );
};
