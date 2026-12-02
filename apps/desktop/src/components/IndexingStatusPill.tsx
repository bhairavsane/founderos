import React, { useState, useEffect } from 'react';
import { IndexingProgress, IndexingStage, StartupStatus } from '../types';
import { ProgressRing, Popover, Dialog, Tooltip } from './ui';
import { pauseIndexing, resumeIndexing, cancelIndexing, listenToIndexingProgress } from '../services/api';
import { IndexingPopoverContent } from './IndexingPopoverContent';

interface IndexingStatusPillProps {
  isCollapsed?: boolean;
  initialOpen?: boolean;
  liveProgress?: IndexingProgress | null;
  startupStatus?: StartupStatus | null;
  fixtureProgress?: IndexingProgress | null;
  onViewDetails?: () => void;
  onRetry?: () => void;
  forceTooltip?: boolean;
  isModelSetupReady?: boolean;
}

function getPlainStageText(stage: IndexingStage): string {
  switch (stage) {
    case 'scanning':
    case 'parsing':
      return 'Reading';
    case 'embedding':
      return 'Understanding';
    case 'storing':
      return 'Saving';
    default:
      return 'Reading';
  }
}

export const IndexingStatusPill: React.FC<IndexingStatusPillProps> = ({
  isCollapsed = false,
  initialOpen = false,
  liveProgress,
  startupStatus,
  fixtureProgress,
  onViewDetails,
  onRetry,
  forceTooltip = false,
  isModelSetupReady = true,
}) => {
  const [subscribedProgress, setSubscribedProgress] = useState<IndexingProgress | null>(null);
  const [isPopoverOpen, setIsPopoverOpen] = useState(initialOpen);
  const [showCancelDialog, setShowCancelDialog] = useState(
    () => typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('cancelConfirm') === 'true'
  );

  useEffect(() => {
    if (fixtureProgress !== undefined && fixtureProgress !== null) {
      return;
    }
    if (liveProgress !== undefined) {
      return;
    }
    let unlisten: (() => void) | undefined;
    listenToIndexingProgress((prog) => {
      setSubscribedProgress(prog);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [fixtureProgress, liveProgress]);

  const progress = fixtureProgress !== undefined && fixtureProgress !== null
    ? fixtureProgress
    : liveProgress !== undefined
      ? liveProgress
      : subscribedProgress;

  const isRunning = progress?.state === 'running';
  const isPaused = progress?.state === 'paused';
  const isFailed = progress?.state === 'failed';
  const isActive = isRunning || isPaused;
  const stageLabel = progress ? getPlainStageText(progress.stage) : 'Reading';
  const isHydrating = Boolean(startupStatus && !startupStatus.vectorsLoaded);

  const pct = progress && progress.bytesTotal && progress.bytesTotal > 0
    ? Math.min(100, Math.round((progress.bytesDone / progress.bytesTotal) * 100))
    : progress?.filesTotal && progress.filesTotal > 0
      ? Math.min(100, Math.round((progress.filesDone / progress.filesTotal) * 100))
      : 0;

  const handlePauseResume = async () => {
    if (!progress) return;
    if (isPaused) {
      await resumeIndexing(progress.runId);
    } else {
      await pauseIndexing(progress.runId);
    }
  };

  const handleConfirmCancel = async () => {
    if (!progress) return;
    await cancelIndexing(progress.runId);
    setShowCancelDialog(false);
    setIsPopoverOpen(false);
  };

  const getPillLabel = () => {
    if (isPaused) return 'Paused';
    if (isRunning) {
      if (progress?.stage === 'scanning' && !progress?.filesTotal) return 'Scanning folder...';
      return `Indexing ${pct}%`;
    }
    if (isFailed) return `${progress?.failed || 0} files need attention`;
    if (isHydrating) return 'Loading index...';
    if (!isModelSetupReady) return 'Setup needed';
    return 'Up to date';
  };

  const getTooltipText = () => {
    if (isPaused) return `Paused (${pct}%)`;
    if (isRunning) return `${getPillLabel()} · ${stageLabel}`;
    if (isFailed) return `${progress?.failed || 0} files need attention`;
    if (isHydrating) return 'Loading vector search index in background';
    if (!isModelSetupReady) return 'Setup needed';
    return 'Everything is indexed and ready to search.';
  };

  const triggerButton = (
    <button
      type="button"
      onClick={() => setIsPopoverOpen(!isPopoverOpen)}
      aria-label="Indexing status"
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: '8px',
        width: isCollapsed ? '40px' : '100%',
        height: '36px',
        margin: isCollapsed ? '0 auto' : undefined,
        padding: isCollapsed ? '0' : '6px 10px',
        justifyContent: isCollapsed ? 'center' : 'space-between',
        borderRadius: 'var(--radius-sm)',
        background: isPopoverOpen ? 'var(--color-surface-hover)' : 'transparent',
        border: 'none',
        cursor: 'pointer',
        color: 'var(--color-secondary)',
        fontFamily: 'var(--font-sans)',
        fontSize: 'var(--text-xs)',
        outline: 'none',
        transition: 'background var(--duration-micro), color var(--duration-micro)',
      }}
      onMouseEnter={(e) => { e.currentTarget.style.background = 'var(--color-surface-hover)'; }}
      onMouseLeave={(e) => { if (!isPopoverOpen) e.currentTarget.style.background = 'transparent'; }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
        {isActive ? (
          <ProgressRing value={pct} size={16} strokeWidth={2} isPaused={isPaused} />
        ) : (
          <span
            aria-hidden="true"
            style={{
              width: '8px',
              height: '8px',
              borderRadius: 'var(--radius-full)',
              background: isHydrating
                ? 'var(--color-accent)'
                : (!isModelSetupReady || isFailed)
                  ? 'var(--color-warning)'
                  : 'var(--color-success)',
              boxShadow: (!isModelSetupReady || isFailed) ? 'none' : '0 0 6px rgba(16, 185, 129, 0.4)',
              flexShrink: 0,
            }}
          />
        )}
        {!isCollapsed && (
          <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {getPillLabel()}
          </span>
        )}
      </div>
      {!isCollapsed && (
        <span style={{ fontSize: '11px', color: 'var(--color-secondary)', flexShrink: 0 }}>
          {isPaused ? `${pct}%` : isRunning ? stageLabel : ''}
        </span>
      )}
    </button>
  );

  return (
    <>
      <Popover
        isOpen={isPopoverOpen}
        onClose={() => setIsPopoverOpen(false)}
        trigger={isCollapsed ? <Tooltip content={getTooltipText()} position="right" forceVisible={forceTooltip}>{triggerButton}</Tooltip> : triggerButton}
        width={300}
      >
        <IndexingPopoverContent
          progress={progress}
          stageLabel={stageLabel}
          pct={pct}
          onPauseResume={handlePauseResume}
          onRequestCancel={() => setShowCancelDialog(true)}
          onViewDetails={onViewDetails}
          onRetry={onRetry}
          onDismiss={() => setIsPopoverOpen(false)}
        />
      </Popover>

      <Dialog
        isOpen={showCancelDialog}
        onClose={() => setShowCancelDialog(false)}
        title="Cancel indexing?"
        description="Files indexed so far will remain in private memory. Incomplete files will be skipped."
        confirmLabel="Cancel indexing"
        cancelLabel="Continue indexing"
        isDestructive
        onConfirm={handleConfirmCancel}
      />
    </>
  );
};
