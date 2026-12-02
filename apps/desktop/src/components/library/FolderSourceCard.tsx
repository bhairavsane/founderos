import React, { useState } from 'react';
import { Folder, MoreVertical, RefreshCw, Pause, Trash2 } from 'lucide-react';
import { FolderSourceInfo } from '../../services/libraryApi';
import { Card, Popover } from '../ui';

export interface FolderSourceCardProps {
  source: FolderSourceInfo;
  isSelected?: boolean;
  onSelect?: () => void;
  onReindex?: (path: string) => void;
  onPause?: (path: string) => void;
  onRemove?: (path: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const FolderSourceCard: React.FC<FolderSourceCardProps> = ({
  source,
  isSelected = false,
  onSelect,
  onReindex,
  onPause,
  onRemove,
}) => {
  const [isMenuOpen, setIsMenuOpen] = useState(false);

  return (
    <Card
      onClick={onSelect}
      interactive
      style={{
        flex: '1 1 280px',
        minWidth: '260px',
        cursor: 'pointer',
        background: isSelected ? 'var(--color-panel)' : 'var(--color-surface)',
        border: isSelected ? '1px solid var(--color-hairline-highlight)' : '1px solid transparent',
        boxShadow: isSelected ? '0 1px 4px rgba(0,0,0,0.4)' : undefined,
      }}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
            <Folder size={18} color="var(--color-secondary)" style={{ flexShrink: 0 }} />
            <span
              style={{
                fontSize: 'var(--text-sm)',
                fontWeight: 'var(--font-medium)',
                color: isSelected ? 'var(--color-text)' : 'var(--color-text)',
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
              }}
            >
              {source.name}
            </span>
          </div>

          <div
            onClick={(e) => e.stopPropagation()}
            style={{ position: 'relative' }}
          >
            <Popover
              isOpen={isMenuOpen}
              onClose={() => setIsMenuOpen(false)}
              width={240}
              trigger={
                <button
                  type="button"
                  aria-label="Folder actions"
                  onClick={(e) => {
                    e.stopPropagation();
                    setIsMenuOpen(!isMenuOpen);
                  }}
                  style={{
                    background: 'transparent',
                    border: 'none',
                    color: 'var(--color-secondary)',
                    cursor: 'pointer',
                    padding: '4px',
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    borderRadius: 'var(--radius-sm)',
                  }}
                >
                  <MoreVertical size={14} />
                </button>
              }
            >
              <div style={{ display: 'flex', flexDirection: 'column', gap: '4px' }}>
                <button
                  type="button"
                  onClick={() => { setIsMenuOpen(false); if (onReindex) onReindex(source.path); }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: '8px',
                    padding: '6px 8px',
                    background: 'transparent',
                    border: 'none',
                    color: 'var(--color-text)',
                    fontSize: '12px',
                    cursor: 'pointer',
                    borderRadius: '4px',
                    textAlign: 'left',
                  }}
                >
                  <RefreshCw size={13} />
                  <span>Re-index folder</span>
                </button>
                <button
                  type="button"
                  onClick={() => { setIsMenuOpen(false); if (onPause) onPause(source.path); }}
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: '8px',
                    padding: '6px 8px',
                    background: 'transparent',
                    border: 'none',
                    color: 'var(--color-text)',
                    fontSize: '12px',
                    cursor: 'pointer',
                    borderRadius: '4px',
                    textAlign: 'left',
                  }}
                >
                  <Pause size={13} />
                  <span>Pause indexing</span>
                </button>
                <div style={{ borderTop: '1px solid var(--color-hairline)', margin: '4px 0' }} />
                <button
                  type="button"
                  onClick={() => { setIsMenuOpen(false); if (onRemove) onRemove(source.path); }}
                  style={{
                    display: 'flex',
                    flexDirection: 'column',
                    gap: '2px',
                    padding: '6px 8px',
                    background: 'transparent',
                    border: 'none',
                    color: 'var(--color-danger)',
                    fontSize: '12px',
                    cursor: 'pointer',
                    borderRadius: '4px',
                    textAlign: 'left',
                  }}
                >
                  <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                    <Trash2 size={13} />
                    <span>Remove from index</span>
                  </div>
                  <span style={{ fontSize: '10px', color: 'var(--color-secondary)', paddingLeft: '21px' }}>
                    Files on disk are never changed
                  </span>
                </button>
              </div>
            </Popover>
          </div>
        </div>

        <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', fontFamily: 'var(--font-mono)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          {source.path}
        </div>

        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: '11px', color: 'var(--color-secondary)', marginTop: '4px' }}>
          <span className="tabular">{source.file_count} files · {formatBytes(source.total_size_bytes)}</span>
          <div style={{ display: 'flex', alignItems: 'center', gap: '5px' }}>
            <span style={{ width: '6px', height: '6px', borderRadius: '50%', background: 'var(--color-success)' }} />
            <span>Up to date</span>
          </div>
        </div>
      </div>
    </Card>
  );
};
