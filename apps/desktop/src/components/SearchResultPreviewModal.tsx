import React, { useEffect } from 'react';
import { SearchResultItem } from '../types';
import { Button } from './ui/Button';
import { ExternalLink } from './Icons';
import { FileTypeBadge } from './ui/FileTypeBadge';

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
  useEffect(() => {
    if (!item) return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [item, onClose]);

  if (!item) return null;

  return (
    <div
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0, 0, 0, 0.65)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'center',
        zIndex: 1000,
        padding: '24px',
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="preview-title"
        style={{
          background: 'var(--color-panel)',
          border: '1px solid var(--color-hairline)',
          borderRadius: 'var(--radius-lg)',
          boxShadow: 'var(--shadow-sheet)',
          padding: 'var(--space-6)',
          width: '100%',
          maxWidth: '520px',
          display: 'flex',
          flexDirection: 'column',
          gap: 'var(--space-4)',
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '10px', minWidth: 0 }}>
            <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={18} />
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', minWidth: 0 }}>
              <span
                id="preview-title"
                style={{
                  fontSize: 'var(--text-base)',
                  fontWeight: 'var(--font-semibold)',
                  color: 'var(--color-text)',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                  whiteSpace: 'nowrap',
                }}
              >
                {item.fileName}
              </span>
              <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {item.filePath}
              </span>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label="Close preview"
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--color-secondary)',
              fontSize: '18px',
              cursor: 'pointer',
              padding: '4px',
              borderRadius: 'var(--radius-sm)',
            }}
          >
            ✕
          </button>
        </div>

        <div
          style={{
            background: 'var(--color-surface)',
            borderRadius: 'var(--radius-md)',
            padding: '24px 20px',
            border: '1px solid var(--color-hairline)',
            display: 'flex',
            flexDirection: 'column',
            gap: '12px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <span
              style={{
                fontSize: '11px',
                padding: '2px 8px',
                borderRadius: 'var(--radius-full)',
                background: 'var(--color-hairline)',
                color: 'var(--color-secondary)',
                fontWeight: 'var(--font-medium)',
                textTransform: 'capitalize',
              }}
            >
              {item.modality}
            </span>
            {item.timestampOrPage && (
              <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
                {item.timestampOrPage}
              </span>
            )}
          </div>
          <p
            style={{
              fontSize: 'var(--text-sm)',
              color: 'var(--color-text)',
              lineHeight: 1.6,
              margin: 0,
              whiteSpace: 'pre-wrap',
            }}
          >
            {item.snippet}
          </p>
        </div>

        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px' }}>
          <Button variant="secondary" onClick={onClose}>
            Close
          </Button>
          <Button
            variant="primary"
            onClick={() => {
              onOpenSource(item.filePath);
              onClose();
            }}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: '6px' }}>
              <ExternalLink size={14} />
              Open file
            </span>
          </Button>
        </div>
      </div>
    </div>
  );
};
