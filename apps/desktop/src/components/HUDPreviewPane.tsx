import React from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { SearchResultItem } from '../types.ts';
import { FileTypeBadge } from './ui/FileTypeBadge';

function resolveImageSrc(filePath: string): string {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    return convertFileSrc(filePath);
  }
  return `file://${filePath.replace(/\\/g, '/')}`;
}

interface HUDPreviewPaneProps {
  item: SearchResultItem | null;
}

export const HUDPreviewPane: React.FC<HUDPreviewPaneProps> = ({ item }) => {
  if (!item) {
    return (
      <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--muted)', fontSize: '12px', padding: '24px', textAlign: 'center' }}>
        Select a result to preview grounded content
      </div>
    );
  }

  return (
    <div style={{ flex: 1, borderLeft: '1px solid var(--border)', background: '#0a0d14', padding: '20px', display: 'flex', flexDirection: 'column', gap: '14px', overflowY: 'auto' }}>
      <div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <FileTypeBadge fileName={item.fileName} showLabel iconSize={14} />
          <div style={{ fontSize: '14px', fontWeight: 600, color: 'var(--text)', wordBreak: 'break-all' }}>
            {item.fileName}
          </div>
        </div>
        <div style={{ fontSize: '11px', color: 'var(--muted)', marginTop: '4px', wordBreak: 'break-all' }}>
          {item.filePath}
        </div>
      </div>

      <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
        <span style={{ fontSize: '10px', background: '#1a2238', color: '#60a5fa', padding: '2px 8px', borderRadius: '4px', textTransform: 'uppercase', fontWeight: 700 }}>
          {item.modality}
        </span>
        <span style={{ fontSize: '11px', color: 'var(--muted)' }}>
          Match: {item.matchType.replace('_', ' ')} ({(item.score * 100).toFixed(0)}%)
        </span>
      </div>

      {item.modality === 'audio' && (
        <div style={{ background: '#111827', borderRadius: '6px', padding: '16px', border: '1px solid var(--border)' }}>
          <div style={{ fontSize: '12px', color: '#38bdf8', fontWeight: 600, marginBottom: '8px' }}>
            🎙️ Audio Segment: {item.timestampOrPage ?? '00:00'}
          </div>
          <div style={{ fontSize: '11px', color: 'var(--muted)', background: '#030712', padding: '8px 12px', borderRadius: '4px' }}>
            Audio segment indexed in local database
          </div>
        </div>
      )}

      {item.modality === 'video' && (
        <div style={{ background: '#111827', borderRadius: '6px', padding: '16px', border: '1px solid var(--border)' }}>
          <div style={{ fontSize: '12px', color: '#a78bfa', fontWeight: 600, marginBottom: '6px' }}>
            🎬 Video Timestamp: {item.timestampOrPage ?? '0s'}
          </div>
          <div style={{ fontSize: '11px', color: 'var(--muted)', background: '#030712', padding: '8px 12px', borderRadius: '4px' }}>
            Video frame referenced at {item.timestampOrPage ?? '0s'}
          </div>
        </div>
      )}

      {item.modality === 'image' && (
        <div style={{ maxHeight: '160px', overflow: 'hidden', background: '#111827', borderRadius: '6px', display: 'flex', alignItems: 'center', justifyContent: 'center', border: '1px solid var(--border)', padding: '8px' }}>
          <img
            src={resolveImageSrc(item.filePath)}
            alt={item.fileName}
            onError={(e) => {
              (e.target as HTMLElement).style.display = 'none';
            }}
            style={{ maxWidth: '100%', maxHeight: '144px', objectFit: 'contain', borderRadius: '4px' }}
          />
        </div>
      )}

      <div>
        <div style={{ fontSize: '11px', fontWeight: 600, color: 'var(--muted)', textTransform: 'uppercase', marginBottom: '6px' }}>
          Excerpt:
        </div>
        <div className="selectable-text" style={{ fontSize: '12px', color: '#e2e8f0', lineHeight: 1.5, background: 'rgba(255,255,255,0.02)', padding: '10px 12px', borderRadius: '6px', border: '1px solid rgba(255,255,255,0.06)' }}>
          "{item.snippet}"
        </div>
      </div>
    </div>
  );
};
