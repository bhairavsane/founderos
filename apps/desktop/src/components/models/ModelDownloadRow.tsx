import React from 'react';
import { InstalledModelInfo } from '../../services/api';
import { Button } from '../ui/Button';
import { Chip } from '../ui/Chip';
import { Progress } from '../ui/Progress';
import { CheckCircle2, Download } from 'lucide-react';

export interface ModelDownloadRowProps {
  model: InstalledModelInfo;
  isDownloading: boolean;
  progress: number;
  progressText: string;
  onDownload: (modelName: string) => void;
  onCancel: (modelName: string) => void;
  onImport: (modelName: string) => void;
}

export function getFriendlyModelName(name: string): string {
  const lower = name.toLowerCase();
  if (lower.includes('mmproj') || lower.includes('projector')) {
    return 'EmbeddingGemma 2 (Images, Audio & Video)';
  }
  if (lower.includes('embeddinggemma-2-740m') || lower.includes('embeddinggemma-2-q8_0')) {
    return 'EmbeddingGemma 2 (Text)';
  }
  if (lower.includes('llama-3.2')) {
    return 'Llama 3.2 3B (Chat)';
  }
  if (lower.includes('smollm2')) {
    return 'SmolLM2 1.7B (Lite Chat)';
  }
  return name;
}

export const ModelDownloadRow: React.FC<ModelDownloadRowProps> = ({
  model,
  isDownloading,
  progress,
  progressText,
  onDownload,
  onCancel,
  onImport,
}) => {
  const sizeMb = (model.sizeBytes / (1024 * 1024)).toFixed(0);
  const friendlyName = getFriendlyModelName(model.name);

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        padding: 'var(--space-3) var(--space-4)',
        background: 'var(--color-surface)',
        borderRadius: 'var(--radius-sm)',
        border: '1px solid var(--color-hairline)',
        gap: 'var(--space-4)',
      }}
    >
      <div style={{ flex: 1, minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)' }}>
          <span style={{ fontSize: 'var(--text-sm)', fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
            {friendlyName}
          </span>
          <span className="tabular" style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
            {sizeMb} MB
          </span>
        </div>

        {isDownloading && (
          <div style={{ marginTop: 'var(--space-2)', maxWidth: '280px' }}>
            <Progress value={progress} max={100} height={3} />
            <div style={{ fontSize: '11px', color: 'var(--color-secondary)', marginTop: '4px' }}>
              {progressText || `Downloading ${progress.toFixed(0)}%`}
            </div>
          </div>
        )}
      </div>

      <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)', flexShrink: 0 }}>
        {model.installed ? (
          <Chip variant="default">
            <CheckCircle2 size={13} style={{ color: 'var(--color-success)', marginRight: '4px' }} />
            Installed
          </Chip>
        ) : isDownloading ? (
          <Button variant="secondary" size="sm" onClick={() => onCancel(model.name)}>
            Cancel
          </Button>
        ) : (
          <>
            <Button variant="secondary" size="sm" onClick={() => onDownload(model.name)}>
              <Download size={13} style={{ marginRight: '4px' }} />
              Download
            </Button>
            <Button variant="ghost" size="sm" onClick={() => onImport(model.name)}>
              Import
            </Button>
          </>
        )}
      </div>
    </div>
  );
};
