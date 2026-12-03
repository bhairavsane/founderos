import React from 'react';
import { CheckCircle2, Download, Trash2 } from 'lucide-react';
import { InstalledModelInfo } from '../../services/api';
import { Button } from '../ui/Button';
import { Chip } from '../ui/Chip';
import { Progress } from '../ui/Progress';

export type ModelCategory = 'indexing' | 'chat' | 'transcription';

export interface ModelDownloadRowProps {
  model: InstalledModelInfo;
  isDownloading: boolean;
  progress: number;
  progressText: string;
  onDownload: (modelName: string) => void;
  onCancel: (modelName: string) => void;
  onImport?: (modelName: string) => void;
  onDelete?: (modelName: string) => void;
}

export function getFriendlyModelName(name: string): string {
  const lower = name.toLowerCase();
  if (lower.includes('mmproj') || lower.includes('projector')) return 'EmbeddingGemma 2 (Images, Audio & Video)';
  if (lower.includes('embeddinggemma-2-740m') || lower.includes('embeddinggemma-2-q8_0')) return 'EmbeddingGemma 2 (Text)';
  if (lower.includes('llama-3.2')) return 'Llama 3.2 3B (Chat)';
  if (lower.includes('smollm2')) return 'SmolLM2 1.7B (Lite Chat)';
  if (lower.includes('moonshine-tiny')) return 'Moonshine Tiny (English)';
  if (lower.includes('moonshine-base')) return 'Moonshine Base (English)';
  if (lower.includes('whisper-medium')) return 'Whisper Medium (Multilingual)';
  if (lower.includes('whisper-large-v3-turbo')) return 'Whisper Large v3 Turbo';
  if (lower.includes('parakeet')) return 'Parakeet 0.6B';
  return name;
}

export function getModelHint(name: string): string {
  const lower = name.toLowerCase();
  if (lower.includes('mmproj') || lower.includes('projector')) return 'Adds visual and spoken search across screenshots, photos, and videos';
  if (lower.includes('embeddinggemma')) return 'Fast semantic search across documents, PDFs, code, and notes';
  if (lower.includes('llama-3.2')) return 'Balanced accuracy for grounded answers and summaries';
  if (lower.includes('smollm2')) return 'Lightweight chat model for laptops and low-memory systems';
  if (lower.includes('moonshine-tiny')) return 'Best for CPU & battery life — ultra-fast English transcription';
  if (lower.includes('moonshine-base')) return 'Best for everyday CPU — balanced speed and English accuracy';
  if (lower.includes('whisper-medium')) return 'Best for CPU multilingual transcription across languages';
  if (lower.includes('whisper-large')) return 'High-accuracy multilingual transcription (heavier on CPU)';
  if (lower.includes('parakeet')) return 'Best for GPU systems & Apple Silicon — flagship speed and accuracy';
  return '';
}

export function getModelCategory(name: string): ModelCategory {
  const lower = name.toLowerCase();
  if (lower.includes('embedding') || lower.includes('mmproj') || lower.includes('projector')) return 'indexing';
  if (lower.includes('moonshine') || lower.includes('whisper') || lower.includes('parakeet')) return 'transcription';
  return 'chat';
}

export const ModelDownloadRow: React.FC<ModelDownloadRowProps> = ({
  model,
  isDownloading,
  progress,
  progressText,
  onDownload,
  onCancel,
  onImport,
  onDelete,
}) => {
  const sizeMb = (model.sizeBytes / (1024 * 1024)).toFixed(0);
  const friendlyName = getFriendlyModelName(model.name);
  const hint = getModelHint(model.name);
  const canImportFile = getModelCategory(model.name) !== 'transcription';

  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        padding: '14px 18px',
        background: 'var(--color-canvas)',
        borderRadius: 'var(--radius-md)',
        border: '1px solid var(--color-hairline)',
        gap: '16px',
        flexWrap: 'wrap',
      }}
    >
      <div style={{ flex: '1 1 260px', minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px', flexWrap: 'wrap' }}>
          <span style={{ fontSize: 'var(--text-sm)', fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
            {friendlyName}
          </span>
          <span className="tabular" style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
            {sizeMb} MB
          </span>
        </div>

        {hint && !isDownloading && (
          <div style={{ fontSize: '12px', color: 'var(--color-secondary)', marginTop: '3px', lineHeight: 1.4 }}>
            {hint}
          </div>
        )}

        {isDownloading && (
          <div style={{ marginTop: '8px', maxWidth: '300px' }}>
            <Progress value={progress} max={100} height={4} />
            <div className="tabular" style={{ fontSize: '11px', color: 'var(--color-secondary)', marginTop: '4px' }}>
              {progressText || `Downloading ${progress.toFixed(0)}%`}
            </div>
          </div>
        )}
      </div>

      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexShrink: 0 }}>
        {model.installed ? (
          <>
            <Chip variant="success">
              <CheckCircle2 size={13} />
              Installed
            </Chip>
            {onDelete && (
              <Button
                variant="destructive-ghost"
                size="sm"
                title="Remove from local disk"
                aria-label={`Remove ${friendlyName}`}
                leftIcon={<Trash2 size={13} />}
                onClick={() => onDelete(model.name)}
              >
                Remove
              </Button>
            )}
          </>
        ) : isDownloading ? (
          <Button variant="secondary" size="sm" onClick={() => onCancel(model.name)}>
            Cancel
          </Button>
        ) : (
          <>
            <Button variant="primary" size="sm" leftIcon={<Download size={13} />} onClick={() => onDownload(model.name)}>
              Download
            </Button>
            {canImportFile && onImport && (
              <Button variant="ghost" size="sm" onClick={() => onImport(model.name)}>
                Import file
              </Button>
            )}
          </>
        )}
      </div>
    </div>
  );
};
