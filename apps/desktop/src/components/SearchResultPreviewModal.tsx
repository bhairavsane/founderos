import React from 'react';
import { SearchResultItem } from '../types';

interface SearchResultPreviewModalProps {
  item: SearchResultItem | null;
  onClose: () => void;
  onOpenSource: (filePath: string) => void;
}

export const SearchResultPreviewModal: React.FC<SearchResultPreviewModalProps> = ({
  item,
  onClose,
  onOpenSource,
}) => {
  if (!item) return null;

  return (
    <div
      style={{
        position: 'fixed',
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        background: 'rgba(0,0,0,0.75)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'center',
        zIndex: 1000,
      }}
    >
      <div
        style={{
          background: 'var(--card)',
          border: '1px solid var(--border)',
          borderRadius: '12px',
          padding: '24px',
          width: '480px',
          display: 'flex',
          flexDirection: 'column',
          gap: '16px',
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <strong style={{ fontSize: '15px', color: 'var(--text)' }}>
            Preview: {item.fileName}
          </strong>
          <button
            onClick={onClose}
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--muted)',
              fontSize: '18px',
              cursor: 'pointer',
            }}
          >
            ✕
          </button>
        </div>
        <div
          style={{
            background: '#090a0f',
            borderRadius: '8px',
            padding: '32px 16px',
            textAlign: 'center',
            border: '1px dashed var(--border)',
          }}
        >
          <div style={{ fontSize: '32px', marginBottom: '8px' }}>
            {item.modality === 'video' ? '🎬' : item.modality === 'audio' ? '🎙️' : '📄'}
          </div>
          <div style={{ fontSize: '14px', color: 'var(--text)', fontWeight: 600 }}>
            {item.timestampOrPage
              ? `Segment: ${item.timestampOrPage}`
              : `Type: ${item.modality.toUpperCase()}`}
          </div>
          <div style={{ fontSize: '12px', color: 'var(--muted)', marginTop: '4px' }}>
            "{item.snippet}"
          </div>
        </div>
        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px' }}>
          <button
            onClick={() => onOpenSource(item.filePath)}
            style={{
              padding: '8px 16px',
              background: '#2563eb',
              border: 'none',
              borderRadius: '6px',
              color: '#fff',
              fontSize: '13px',
              cursor: 'pointer',
            }}
          >
            Open in Native App
          </button>
        </div>
      </div>
    </div>
  );
};
