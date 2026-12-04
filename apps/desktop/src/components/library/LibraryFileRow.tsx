import React from 'react';
import { ArrowUpRight } from 'lucide-react';
import { AssetItem } from '../../types';
import { Chip, Tooltip } from '../ui';
import { FileTypeBadge, getFileTypeMeta } from '../ui/FileTypeBadge';

export interface LibraryFileRowProps {
  asset: AssetItem;
  duplicatesCount?: number;
  onOpen: (path: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function middleTruncatePath(path: string, maxLength = 52): string {
  if (!path || path.length <= maxLength) return path;
  const parts = path.split(/[\\/]/);
  if (parts.length <= 3) {
    const half = Math.floor((maxLength - 3) / 2);
    return `${path.slice(0, half)}...${path.slice(-half)}`;
  }
  const sep = path.includes('\\') ? '\\' : '/';
  return `${parts.slice(0, 2).join(sep)}${sep}...${sep}${parts.slice(-2).join(sep)}`;
}

function getRelativeTime(isoStr?: string): string {
  if (!isoStr) return 'Recently';
  try {
    const normalized = isoStr.includes(' ') && !isoStr.includes('T')
      ? isoStr.replace(' ', 'T')
      : isoStr;
    const diffMs = Date.now() - new Date(normalized).getTime();
    const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
    if (diffHours < 1) return 'Just now';
    if (diffHours < 24) return `${diffHours}h ago`;
    const diffDays = Math.floor(diffHours / 24);
    if (diffDays === 1) return 'Yesterday';
    if (diffDays < 30) return `${diffDays}d ago`;
    return new Date(normalized).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  } catch {
    return 'Recently';
  }
}

export const LibraryFileRow: React.FC<LibraryFileRowProps> = ({
  asset,
  duplicatesCount,
  onOpen,
}) => {
  const { label } = getFileTypeMeta(asset.fileName, asset.mimeType, 15);
  const relativeDate = getRelativeTime(asset.indexedAt);

  return (
    <div
      style={{
        display: 'grid',
        gridTemplateColumns: 'minmax(280px, 3fr) 100px 90px 110px 40px',
        alignItems: 'center',
        gap: '12px',
        height: '56px',
        padding: '0 16px',
        fontSize: 'var(--text-xs)',
        color: 'var(--color-text)',
        borderBottom: '1px solid var(--color-hairline)',
        transition: 'background var(--duration-micro) var(--ease-out)',
      }}
      onMouseEnter={(e) => { e.currentTarget.style.background = 'var(--color-surface-hover)'; }}
      onMouseLeave={(e) => { e.currentTarget.style.background = 'transparent'; }}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <FileTypeBadge fileName={asset.fileName} mimeType={asset.mimeType} showLabel={false} iconSize={14} />
          <span style={{ fontWeight: 'var(--font-medium)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {asset.fileName}
          </span>
          {duplicatesCount !== undefined && duplicatesCount > 1 && (
            <Chip variant="default" style={{ fontSize: '10px', height: '18px', padding: '0 6px' }}>
              {duplicatesCount} copies
            </Chip>
          )}
        </div>
        <div style={{ color: 'var(--color-secondary)', fontSize: '11px', paddingLeft: '31px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          {middleTruncatePath(asset.filePath)}
        </div>
      </div>

      <div>
        <span style={{ color: 'var(--color-secondary)', fontWeight: 500 }}>{label}</span>
      </div>

      <div className="tabular" style={{ color: 'var(--color-secondary)' }}>
        {formatBytes(asset.fileSize)}
      </div>

      <div style={{ color: 'var(--color-secondary)' }}>
        <Tooltip content={asset.indexedAt || 'Recently'}>
          <span style={{ cursor: 'default' }}>{relativeDate}</span>
        </Tooltip>
      </div>

      <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
        <button
          type="button"
          aria-label={`Open ${asset.fileName}`}
          onClick={() => onOpen(asset.filePath)}
          style={{
            width: '28px',
            height: '28px',
            borderRadius: 'var(--radius-full)',
            border: 'none',
            background: 'var(--color-panel)',
            color: 'var(--color-text)',
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            cursor: 'pointer',
          }}
        >
          <ArrowUpRight size={13} />
        </button>
      </div>
    </div>
  );
};
