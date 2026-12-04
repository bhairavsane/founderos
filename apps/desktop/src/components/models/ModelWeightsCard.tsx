import React from 'react';
import { AlertCircle } from 'lucide-react';
import { InstalledModelInfo } from '../../services/api';
import { Card } from '../ui/Card';
import { ModelCategory, ModelDownloadRow, getModelCategory } from './ModelDownloadRow';

export interface ModelWeightsCardProps {
  models: InstalledModelInfo[];
  downloading: string | null;
  progress: number;
  progressText: string;
  downloadError?: string | null;
  onDismissError?: () => void;
  onDownload: (modelName: string) => void;
  onCancel: (modelName: string) => void;
  onImport: (modelName: string) => void;
  onDelete: (modelName: string) => void;
}

const SECTIONS: { key: ModelCategory; title: string; subtitle: string }[] = [
  {
    key: 'indexing',
    title: 'File indexing',
    subtitle: 'Understand text, screenshots, photos, and videos stored on your computer.',
  },
  {
    key: 'chat',
    title: 'Local chat',
    subtitle: 'Answer questions and summarize files completely offline.',
  },
  {
    key: 'transcription',
    title: 'Speech transcription',
    subtitle: 'Moonshine models run fast on CPU; Whisper supports multiple languages; Parakeet shines on GPU & Apple Silicon.',
  },
];

export const ModelWeightsCard: React.FC<ModelWeightsCardProps> = ({
  models,
  downloading,
  progress,
  progressText,
  downloadError,
  onDismissError,
  onDownload,
  onCancel,
  onImport,
  onDelete,
}) => {
  return (
    <Card variant="surface" style={{ padding: '24px', display: 'flex', flexDirection: 'column', gap: '22px' }}>
      <div>
        <h3 style={{ fontSize: '18px', fontWeight: 'var(--font-medium)', color: 'var(--color-text)', letterSpacing: '-0.01em', margin: 0 }}>
          Offline models
        </h3>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', marginTop: '4px', marginBottom: 0 }}>
          Downloaded once to your computer with the built-in AI engine — no terminal or external apps needed. Remove any model at any time to free disk space.
        </p>
      </div>

      {downloadError && (
        <div
          role="alert"
          style={{
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'space-between',
            gap: '12px',
            padding: '12px 16px',
            borderRadius: 'var(--radius-md)',
            background: 'var(--color-danger-subtle)',
            border: '1px solid rgba(185, 28, 28, 0.2)',
            color: 'var(--color-danger)',
            fontSize: 'var(--text-xs)',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
            <AlertCircle size={15} style={{ flexShrink: 0 }} />
            <span>{downloadError}</span>
          </div>
          {onDismissError && (
            <button
              type="button"
              onClick={onDismissError}
              style={{ background: 'transparent', border: 'none', color: 'var(--color-danger)', fontWeight: 500, cursor: 'pointer', fontSize: '11px' }}
            >
              Dismiss
            </button>
          )}
        </div>
      )}

      {SECTIONS.map((sec) => {
        const items = models.filter((m) => getModelCategory(m.name) === sec.key);
        if (items.length === 0) return null;
        return (
          <div key={sec.key} style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
            <div>
              <div style={{ fontSize: 'var(--text-sm)', fontWeight: 600, color: 'var(--color-text)' }}>
                {sec.title}
              </div>
              <div style={{ fontSize: '12px', color: 'var(--color-secondary)', marginTop: '2px' }}>
                {sec.subtitle}
              </div>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
              {items.map((m) => (
                <ModelDownloadRow
                  key={m.name}
                  model={m}
                  isDownloading={downloading === m.name}
                  progress={progress}
                  progressText={progressText}
                  onDownload={onDownload}
                  onCancel={onCancel}
                  onImport={onImport}
                  onDelete={onDelete}
                />
              ))}
            </div>
          </div>
        );
      })}
    </Card>
  );
};
