import React, { useState, useEffect } from 'react';
import { IndexingProgress } from '../types';
import { pauseIndexing, resumeIndexing, cancelIndexing, listenToIndexingProgress } from '../services/api';
import { Button } from './ui/Button';
import { Progress } from './ui/Progress';

interface IndexingBannerProps {
  progressProp?: IndexingProgress | null;
}

export const IndexingBanner: React.FC<IndexingBannerProps> = ({ progressProp }) => {
  const [localProgress, setLocalProgress] = useState<IndexingProgress | null>(null);
  const [showDrawer, setShowDrawer] = useState(false);

  useEffect(() => {
    if (progressProp !== undefined) return;
    let unlisten: (() => void) | undefined;
    listenToIndexingProgress((prog) => setLocalProgress(prog)).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [progressProp]);

  const progress = progressProp !== undefined ? progressProp : localProgress;
  if (!progress || progress.state === 'completed' || progress.state === 'cancelled') {
    return null;
  }

  const pct = progress.bytesTotal && progress.bytesTotal > 0
    ? Math.min(100, Math.round((progress.bytesDone / progress.bytesTotal) * 100))
    : progress.filesTotal && progress.filesTotal > 0
      ? Math.min(100, Math.round((progress.filesDone / progress.filesTotal) * 100))
      : 0;

  const formatMb = (b?: number) => ((b || 0) / (1024 * 1024)).toFixed(1);
  const isScanning = progress.stage === 'scanning' && !progress.filesTotal;

  return (
    <div
      style={{
        background: 'var(--color-panel)',
        border: '1px solid var(--color-hairline-highlight)',
        borderRadius: 'var(--radius-md)',
        padding: '16px 20px',
        display: 'flex',
        flexDirection: 'column',
        gap: '10px',
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <span
            style={{
              fontSize: '11px',
              fontWeight: 600,
              textTransform: 'uppercase',
              letterSpacing: '0.04em',
              background: 'var(--color-accent-subtle)',
              color: 'var(--color-accent-highlight)',
              padding: '2px 8px',
              borderRadius: 'var(--radius-full)',
              flexShrink: 0,
            }}
          >
            {progress.state === 'paused' ? 'Paused' : progress.stage}
          </span>
          <span style={{ fontSize: 'var(--text-sm)', fontWeight: 600, color: 'var(--color-text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {progress.currentFile ? progress.currentFile.name : 'Scanning folder...'}
          </span>
          {progress.modality && (
            <span style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>({progress.modality})</span>
          )}
        </div>
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexShrink: 0 }}>
          {progress.state === 'paused' ? (
            <Button size="sm" variant="primary" onClick={() => resumeIndexing(progress.runId)}>Resume</Button>
          ) : (
            <Button size="sm" variant="secondary" onClick={() => pauseIndexing(progress.runId)}>Pause</Button>
          )}
          <Button size="sm" variant="destructive-ghost" onClick={() => cancelIndexing(progress.runId)}>Cancel</Button>
        </div>
      </div>

      <Progress value={isScanning ? 10 : pct} height={5} />

      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', flexWrap: 'wrap', gap: '8px' }}>
        <span className="tabular">
          {isScanning
            ? 'Scanning directory for indexable files...'
            : `${formatMb(progress.bytesDone)} / ${formatMb(progress.bytesTotal)} MB (${pct}%) · Files: ${progress.filesDone} / ${progress.filesTotal || '?'}`}
          {progress.skipped > 0 && <span style={{ color: 'var(--color-warning)', marginLeft: '8px' }}>· Skipped: {progress.skipped}</span>}
          {progress.failed > 0 && <span style={{ color: 'var(--color-danger)', marginLeft: '8px' }}>· Failed: {progress.failed}</span>}
        </span>
        {progress.issues && progress.issues.length > 0 && (
          <button
            type="button"
            onClick={() => setShowDrawer(!showDrawer)}
            style={{ background: 'transparent', border: 'none', color: 'var(--color-accent)', cursor: 'pointer', fontSize: '11px' }}
          >
            {showDrawer ? 'Hide issues' : `View issues (${progress.issues.length})`}
          </button>
        )}
      </div>

      {showDrawer && progress.issues && (
        <div style={{ maxHeight: '120px', overflowY: 'auto', background: 'var(--color-canvas)', borderRadius: 'var(--radius-sm)', padding: '8px 12px', border: '1px solid var(--color-hairline)' }}>
          {progress.issues.map((iss, i) => (
            <div key={i} style={{ fontSize: '11px', color: 'var(--color-secondary)', marginBottom: '4px', display: 'flex', justifyContent: 'space-between', gap: '8px' }}>
              <span style={{ color: 'var(--color-text)', fontWeight: 500, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{iss.fileName}</span>
              <span style={{ color: 'var(--color-danger)', flexShrink: 0 }}>{iss.reason}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
