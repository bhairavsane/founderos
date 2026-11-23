import React from 'react';
import { InstalledModelInfo } from '../../services/api';
import { Card } from '../ui/Card';
import { ModelDownloadRow } from './ModelDownloadRow';

export interface ModelWeightsCardProps {
  models: InstalledModelInfo[];
  downloading: string | null;
  progress: number;
  progressText: string;
  onDownload: (modelName: string) => void;
  onCancel: (modelName: string) => void;
  onImport: (modelName: string) => void;
}

export const ModelWeightsCard: React.FC<ModelWeightsCardProps> = ({
  models,
  downloading,
  progress,
  progressText,
  onDownload,
  onCancel,
  onImport,
}) => {
  return (
    <Card variant="panel" style={{ padding: 'var(--space-5)' }}>
      <div style={{ marginBottom: 'var(--space-3)' }}>
        <h3 style={{ fontSize: 'var(--text-base)', fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
          Model weights
        </h3>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          Downloaded weights are stored locally in the application cache.
        </p>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 'var(--space-2)' }}>
        {models.map((m) => (
          <ModelDownloadRow
            key={m.filename}
            model={m}
            isDownloading={downloading === m.name}
            progress={progress}
            progressText={progressText}
            onDownload={onDownload}
            onCancel={onCancel}
            onImport={onImport}
          />
        ))}
      </div>
    </Card>
  );
};
