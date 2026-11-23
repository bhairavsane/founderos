import React from 'react';
import { FileText, Image, Music, Video, Code, ExternalLink } from 'lucide-react';
import { AssetItem } from '../../types';
import { Chip, IconButton, Tooltip } from '../ui';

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

function middleTruncatePath(path: string, maxLength = 46): string {
  if (!path || path.length <= maxLength) return path;
  const parts = path.split('/');
  if (parts.length <= 3) {
    const half = Math.floor((maxLength - 3) / 2);
    return `${path.slice(0, half)}...${path.slice(-half)}`;
  }
  const first = parts.slice(0, 2).join('/');
  const last = parts.slice(-2).join('/');
  return `${first}/.../${last}`;
}

function getRelativeTime(isoStr?: string): string {
  if (!isoStr) return 'Recently';
  try {
    const diffMs = Date.now() - new Date(isoStr).getTime();
    const diffHours = Math.floor(diffMs / (1000 * 60 * 60));
    if (diffHours < 1) return 'Just now';
    if (diffHours < 24) return `${diffHours}h ago`;
    const diffDays = Math.floor(diffHours / 24);
    if (diffDays === 1) return 'Yesterday';
    if (diffDays < 30) return `${diffDays}d ago`;
    return new Date(isoStr).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  } catch {
    return 'Recently';
  }
}

function getFriendlyType(mime: string, name: string): { label: string; icon: React.ReactNode } {
  const ext = name.split('.').pop()?.toLowerCase() || '';
  if (mime.includes('image') || ['png', 'jpg', 'jpeg', 'webp', 'svg', 'gif'].includes(ext)) {
    return { label: 'Image', icon: <Image size={15} /> };
  }
  if (mime.includes('audio') || ['mp3', 'wav', 'm4a', 'flac'].includes(ext)) {
    return { label: 'Audio', icon: <Music size={15} /> };
  }
  if (mime.includes('video') || ['mp4', 'mov', 'webm'].includes(ext)) {
    return { label: 'Video', icon: <Video size={15} /> };
  }
  if (['rs', 'ts', 'tsx', 'js', 'jsx', 'py', 'json', 'toml'].includes(ext)) {
    return { label: 'Code', icon: <Code size={15} /> };
  }
  return { label: 'Document', icon: <FileText size={15} /> };
}

export const LibraryFileRow: React.FC<LibraryFileRowProps> = ({
  asset,
  duplicatesCount,
  onOpen,
}) => {
  const { label, icon } = getFriendlyType(asset.mimeType, asset.fileName);
  const relativeDate = getRelativeTime(asset.indexedAt);

  return (
    <div
      style={{
        display: 'grid',
        gridTemplateColumns: 'minmax(280px, 3fr) 100px 90px 110px 40px',
        alignItems: 'center',
        gap: '12px',
        height: '52px',
        padding: '0 12px',
        borderRadius: 'var(--radius-sm)',
        fontSize: 'var(--text-xs)',
        color: 'var(--color-text)',
        borderBottom: '1px solid var(--color-hairline)',
        transition: 'background var(--duration-micro) var(--ease-out)',
      }}
      onMouseEnter={(e) => { e.currentTarget.style.background = 'var(--color-surface-hover)'; }}
      onMouseLeave={(e) => { e.currentTarget.style.background = 'transparent'; }}
    >
      <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          <span style={{ color: 'var(--color-secondary)', flexShrink: 0 }}>{icon}</span>
          <span style={{ fontWeight: 'var(--font-medium)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {asset.fileName}
          </span>
          {duplicatesCount !== undefined && duplicatesCount > 1 && (
            <Chip variant="default" style={{ fontSize: '10px', height: '18px', padding: '0 6px' }}>
              {duplicatesCount} copies
            </Chip>
          )}
        </div>
        <div style={{ color: 'var(--color-secondary)', fontFamily: 'var(--font-mono)', fontSize: '11px', paddingLeft: '23px', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          {middleTruncatePath(asset.filePath)}
        </div>
      </div>

      <div style={{ color: 'var(--color-secondary)' }}>
        {label}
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
        <IconButton
          icon={<ExternalLink size={14} />}
          aria-label={`Open ${asset.fileName}`}
          variant="ghost"
          size="sm"
          onClick={() => onOpen(asset.filePath)}
        />
      </div>
    </div>
  );
};
