import React from 'react';
import {
  FileText,
  FileCode,
  FileSpreadsheet,
  Presentation,
  FileJson,
  FileArchive,
  Image as ImageIcon,
  Music,
  Video,
  File as GenericFile,
} from 'lucide-react';
import { describeFileType, FileIconKind } from '../../utils/fileType';

export interface FileTypeMeta {
  label: string;
  color: string;
  tint: string;
  icon: React.ReactNode;
}

function renderIcon(kind: FileIconKind, size: number): React.ReactNode {
  switch (kind) {
    case 'sheet': return <FileSpreadsheet size={size} />;
    case 'slides': return <Presentation size={size} />;
    case 'image': return <ImageIcon size={size} />;
    case 'audio': return <Music size={size} />;
    case 'video': return <Video size={size} />;
    case 'code': return <FileCode size={size} />;
    case 'json': return <FileJson size={size} />;
    case 'archive': return <FileArchive size={size} />;
    case 'pdf':
    case 'doc':
      return <FileText size={size} />;
    default:
      return <GenericFile size={size} />;
  }
}

export function getFileTypeMeta(fileName: string, mimeType = '', size = 15): FileTypeMeta {
  const desc = describeFileType(fileName, mimeType);
  return { label: desc.label, color: desc.color, tint: desc.tint, icon: renderIcon(desc.kind, size) };
}

interface FileTypeBadgeProps {
  fileName: string;
  mimeType?: string;
  showLabel?: boolean;
  iconSize?: number;
}

export const FileTypeBadge: React.FC<FileTypeBadgeProps> = ({
  fileName,
  mimeType = '',
  showLabel = true,
  iconSize = 15,
}) => {
  const meta = getFileTypeMeta(fileName, mimeType, iconSize);
  return (
    <span style={{ display: 'inline-flex', alignItems: 'center', gap: '6px', flexShrink: 0 }}>
      <span
        style={{
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          width: `${iconSize + 9}px`,
          height: `${iconSize + 9}px`,
          borderRadius: '6px',
          background: meta.tint,
          color: meta.color,
          flexShrink: 0,
        }}
      >
        {meta.icon}
      </span>
      {showLabel && (
        <span
          style={{
            fontSize: '11px',
            fontWeight: 600,
            color: meta.color,
            background: meta.tint,
            padding: '1px 7px',
            borderRadius: 'var(--radius-full)',
          }}
        >
          {meta.label}
        </span>
      )}
    </span>
  );
};
