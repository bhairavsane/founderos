import React from 'react';
import { SourceChunk } from '../types.ts';
import { ExternalLink } from './Icons';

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

function formatLocation(chunk: SourceChunk): string | null {
  if (chunk.pageNumber) return `Page ${chunk.pageNumber}`;
  if (chunk.timestampStart !== undefined && chunk.timestampEnd !== undefined) {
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
  const location = formatLocation(chunk);

  return (
    <div
      style={{
        background: '#0d111c',
        border: '1px solid var(--border)',
        borderRadius: '6px',
        padding: '10px 14px',
        display: 'flex',
        flexDirection: 'column',
        gap: '6px',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
          <span style={{ color: '#60a5fa', fontWeight: 700, fontSize: '11px' }}>[{index}]</span>
          <span style={{ color: 'var(--text)', fontWeight: 600, fontSize: '12px' }}>{chunk.displayName}</span>
          {location && (
            <span style={{ color: 'var(--muted)', fontSize: '11px' }}>({location})</span>
          )}
          <span
            style={{
              fontSize: '10px',
              padding: '1px 6px',
              borderRadius: '3px',
              background: '#1a2238',
              color: isDerived ? '#f59e0b' : '#38bdf8',
              border: `1px solid ${isDerived ? 'rgba(245, 158, 11, 0.3)' : 'rgba(56, 189, 248, 0.3)'}`,
              fontWeight: 600,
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
            color: '#60a5fa',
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
          color: '#cbd5e1',
          lineHeight: 1.4,
          fontFamily: isCode ? 'monospace' : 'inherit',
          background: isCode ? '#080b12' : 'transparent',
          padding: isCode ? '6px 8px' : '0',
          borderRadius: isCode ? '4px' : '0',
          border: isCode ? '1px solid rgba(255,255,255,0.06)' : 'none',
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-word',
          maxHeight: '60px',
          overflowY: 'hidden',
        }}
      >
        {chunk.excerpt}
      </div>
    </div>
  );
};
