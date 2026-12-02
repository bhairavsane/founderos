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
    <Card variant="surface" style={{ padding: '24px' }}>
      <div style={{ marginBottom: '16px' }}>
        <h3 style={{ fontSize: '18px', fontWeight: 'var(--font-medium)', color: 'var(--color-text)', letterSpacing: '-0.01em' }}>
          Offline models
        </h3>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', marginTop: '2px' }}>
          Stored privately on your computer so search and answers work without internet.
        </p>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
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
