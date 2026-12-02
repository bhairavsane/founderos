import React from 'react';
import { Pause, Play, X, RotateCcw } from 'lucide-react';
import { IndexingProgress } from '../types';
import { Progress, Button } from './ui';

export interface IndexingPopoverContentProps {
  progress: IndexingProgress | null;
  stageLabel: string;
  pct: number;
  onPauseResume: () => void;
  onRequestCancel: () => void;
  onViewDetails?: () => void;
  onRetry?: () => void;
  onDismiss: () => void;
}

export const IndexingPopoverContent: React.FC<IndexingPopoverContentProps> = ({
  progress,
  stageLabel,
  pct,
  onPauseResume,
  onRequestCancel,
  onViewDetails,
  onRetry,
  onDismiss,
}) => {
  const isRunning = progress?.state === 'running';
  const isPaused = progress?.state === 'paused';
  const isFailed = progress?.state === 'failed';
  const isActive = isRunning || isPaused;

  const headerTitle = isPaused ? 'Paused' : isRunning ? 'Indexing' : isFailed ? 'Needs attention' : 'Index status';
  const headerSubtitle = isRunning ? stageLabel : isFailed ? `${progress?.failed || 0} files` : isPaused ? `${pct}%` : 'Current';

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <span style={{ fontSize: 'var(--text-xs)', fontWeight: 'var(--font-semibold)', color: 'var(--color-text)' }}>
          {headerTitle}
        </span>
        <span style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>
          {headerSubtitle}
        </span>
      </div>

      {isActive && progress && (
        <>
          <Progress value={pct} height={4} />
          <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '11px', color: 'var(--color-secondary)' }}>
            <span className="tabular">{progress.filesDone} of {progress.filesTotal || '?'} files</span>
            {isRunning && progress.etaSeconds !== undefined && progress.etaSeconds > 0 && (
              <span className="tabular">~{progress.etaSeconds}s remaining</span>
            )}
          </div>
          {progress.currentFile && (
            <div style={{ fontSize: '11px', color: 'var(--color-secondary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {progress.currentFile.name}
            </div>
          )}
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px', marginTop: '4px' }}>
            <Button
              size="sm"
              variant="secondary"
              onClick={onPauseResume}
              leftIcon={isPaused ? <Play size={12} /> : <Pause size={12} />}
            >
              {isPaused ? 'Resume' : 'Pause'}
            </Button>
            <Button
              size="sm"
              variant="destructive-ghost"
              onClick={onRequestCancel}
              leftIcon={<X size={12} />}
            >
              Cancel
            </Button>
          </div>
        </>
      )}

      {isFailed && progress && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
          <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.4 }}>
            {`Couldn't read ${progress.failed} file${progress.failed > 1 ? 's' : ''}. Other files are ready.`}
          </div>
          {progress.issues && progress.issues.length > 0 && (
            <div style={{ background: 'var(--color-surface)', borderRadius: 'var(--radius-sm)', padding: '6px 8px', display: 'flex', flexDirection: 'column', gap: '4px' }}>
              {progress.issues.slice(0, 2).map((iss, idx) => (
                <div key={idx} style={{ fontSize: '11px', display: 'flex', justifyContent: 'space-between', color: 'var(--color-secondary)' }}>
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', maxWidth: '160px' }}>{iss.fileName}</span>
                  <span style={{ color: 'var(--color-warning)' }}>{iss.reason}</span>
                </div>
              ))}
              {progress.issues.length > 2 && (
                <div style={{ fontSize: '11px', color: 'var(--color-secondary)', textAlign: 'center', paddingTop: '2px' }}>
                  +{progress.issues.length - 2} more
                </div>
              )}
            </div>
          )}
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px', marginTop: '4px' }}>
            <Button size="sm" variant="secondary" onClick={onViewDetails || onDismiss}>
              View details
            </Button>
            <Button size="sm" variant="secondary" onClick={onRetry || onPauseResume} leftIcon={<RotateCcw size={12} />}>
              Retry
            </Button>
            <Button size="sm" variant="ghost" onClick={onDismiss}>
              Dismiss
            </Button>
          </div>
        </div>
      )}

      {!isActive && !isFailed && (
        <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', lineHeight: 1.4 }}>
          Everything is indexed and ready to search.
        </div>
      )}
    </div>
  );
};
