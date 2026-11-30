import React, { useState, useEffect, useMemo, useCallback, useRef } from 'react';
import { Plus, AlertCircle, Trash2, Folder, ChevronDown, ChevronRight } from 'lucide-react';
import { AssetItem, CleanupStatusPayload, IndexingProgress } from '../types';
import { Button, Toast } from './ui';
import { openSourceFile, indexDirectory, isTauri } from '../services/api';
import {
  pickFolder, fetchAssetsPage, fetchLibrarySummary, fetchAttentionAssets, cleanIndexBloat, LibrarySummaryResponse,
} from '../services/libraryApi';
import { getWatcherStatus } from '../services/memoryApi';
import { ConnectedSourcesSection } from './library/ConnectedSourcesSection';
import { LibraryTableSection, LIBRARY_PAGE_SIZE } from './library/LibraryTableSection';
import { NeedsAttentionSheet, FileAttentionIssue } from './library/NeedsAttentionSheet';
import { DragDropOverlay } from './library/DragDropOverlay';
import { WorkConnectorsBar } from './library/WorkConnectorsBar';
import { IndexingBanner } from './IndexingBanner';

export interface LibraryProps {
  initialOpenAttention?: boolean;
  onCloseAttention?: () => void;
  indexingProgress?: IndexingProgress | null;
  cleanupStatus?: CleanupStatusPayload;
  onOptimisticIndexStart?: (folderPath: string) => void;
}

export const Library: React.FC<LibraryProps> = ({
  initialOpenAttention = false,
  onCloseAttention,
  indexingProgress,
  cleanupStatus,
  onOptimisticIndexStart,
}) => {
  const [assets, setAssets] = useState<AssetItem[]>([]);
  const [totalAssets, setTotalAssets] = useState(0);
  const [summary, setSummary] = useState<LibrarySummaryResponse | null>(null);
  const [attentionAssets, setAttentionAssets] = useState<AssetItem[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [localCleaning, setLocalCleaning] = useState(false);
  const [watcherCount, setWatcherCount] = useState(0);
  const isCleaning = Boolean(cleanupStatus?.isCleaning || localCleaning);
  const wasCleaningRef = useRef(isCleaning);
  const [toastMsg, setToastMsg] = useState<{ text: string; variant: 'info' | 'success' | 'warning' } | null>(null);

  const [searchFilter, setSearchFilter] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [segmentFilter, setSegmentFilter] = useState('all');
  const [scopedFolder, setScopedFolder] = useState<string | null>(null);
  const [showFolders, setShowFolders] = useState(false);
  const [page, setPage] = useState(0);
  const [isDragOver, setIsDragOver] = useState(false);
  const [isAttentionSheetOpen, setIsAttentionSheetOpen] = useState(
    () => initialOpenAttention || (typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('sheet') === 'attention')
  );

  const queryParams = useMemo(
    () => new URLSearchParams(typeof window !== 'undefined' ? window.location.search : ''),
    []
  );

  useEffect(() => {
    const t = setTimeout(() => { setDebouncedSearch(searchFilter); setPage(0); }, 150);
    return () => clearTimeout(t);
  }, [searchFilter]);

  const loadSummaryAndIssues = useCallback(async () => {
    if (queryParams.get('empty') === 'true' || !isTauri()) {
      setSummary({ totalAssets: 0, docsCount: 0, mediaCount: 0, attentionCount: 0, bloatCount: 0, folders: [] });
      setAttentionAssets([]);
      return;
    }
    const [sumRes, attRes, watches] = await Promise.all([
      fetchLibrarySummary(),
      fetchAttentionAssets(),
      getWatcherStatus().catch(() => 0),
    ]);
    if (sumRes) setSummary(sumRes);
    setAttentionAssets(attRes);
    setWatcherCount(watches);
  }, [queryParams]);

  const loadPage = useCallback(async () => {
    if (queryParams.get('empty') === 'true' || !isTauri()) {
      setAssets([]); setTotalAssets(0); setIsLoading(false); return;
    }
    try {
      const res = await fetchAssetsPage(page * LIBRARY_PAGE_SIZE, LIBRARY_PAGE_SIZE, debouncedSearch, segmentFilter, scopedFolder);
      setAssets(res.items); setTotalAssets(res.total);
    } finally { setIsLoading(false); }
  }, [page, debouncedSearch, segmentFilter, scopedFolder, queryParams]);

  useEffect(() => { loadSummaryAndIssues(); }, [loadSummaryAndIssues]);
  useEffect(() => { loadPage(); }, [loadPage]);
  useEffect(() => {
    if (indexingProgress && ['completed', 'failed', 'cancelled'].includes(indexingProgress.state)) {
      loadSummaryAndIssues(); loadPage();
    }
  }, [indexingProgress?.state, loadSummaryAndIssues, loadPage]);
  useEffect(() => {
    if (wasCleaningRef.current && !isCleaning) {
      setPage(0); loadSummaryAndIssues(); loadPage();
    }
    wasCleaningRef.current = isCleaning;
  }, [isCleaning, loadSummaryAndIssues, loadPage]);
  useEffect(() => { if (initialOpenAttention) setIsAttentionSheetOpen(true); }, [initialOpenAttention]);

  const startFolderIndexing = async (dirPath: string) => {
    onOptimisticIndexStart?.(dirPath);
    const name = dirPath.split(/[\\/]/).filter(Boolean).pop() || dirPath;
    setToastMsg({ text: `Scanning "${name}" for indexing...`, variant: 'info' });
    await indexDirectory(dirPath);
    loadSummaryAndIssues(); loadPage();
  };

  const handlePickAndIndex = async () => {
    const selected = await pickFolder();
    if (selected) await startFolderIndexing(selected);
  };

  const handleCleanBloat = async () => {
    if (isCleaning) return;
    setLocalCleaning(true);
    try {
      const report = await cleanIndexBloat();
      if (report) {
        const total = report.removedDuplicates + report.removedBloat + report.removedCorruptChunks;
        const msg = total > 0
          ? `Cleaned ${report.removedDuplicates} duplicates, ${report.removedBloat} bloat files, and ${report.removedCorruptChunks} corrupt chunks.`
          : 'Index is already clean.';
        setToastMsg({ text: msg, variant: 'success' });
      }
      setPage(0); await loadSummaryAndIssues(); await loadPage();
    } finally { setLocalCleaning(false); }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault(); setIsDragOver(false);
    const droppedPath = (e.dataTransfer.files?.[0] as unknown as { path?: string } | undefined)?.path;
    if (droppedPath) startFolderIndexing(droppedPath);
  };

  const failedIssues: FileAttentionIssue[] = useMemo(() => (
    attentionAssets.map((a) => ({
      fileName: a.fileName, filePath: a.filePath,
      reason: a.status === 'failed' ? 'Failed to parse or embed' : 'Pending indexing completion',
    }))
  ), [attentionAssets]);

  const sources = summary?.folders ?? [];
  const overallCount = summary?.totalAssets ?? totalAssets;
  const showDragOverlay = isDragOver || queryParams.get('drag') === 'true';

  return (
    <div
      onDragOver={(e) => { e.preventDefault(); setIsDragOver(true); }}
      onDragLeave={() => setIsDragOver(false)}
      onDrop={handleDrop}
      style={{ padding: '32px', maxWidth: '1100px', margin: '0 auto', width: '100%', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '20px', position: 'relative' }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h1 style={{ margin: 0, fontSize: '28px', fontWeight: 600, letterSpacing: '-0.02em', color: 'var(--color-text)' }}>Library</h1>
          <p style={{ margin: '4px 0 0', fontSize: 'var(--text-sm)', color: 'var(--color-secondary)' }}>
            {isLoading
              ? 'Loading indexed records...'
              : `${overallCount.toLocaleString()} indexed files across ${sources.length} source folders${watcherCount > 0 ? ` · watching ${watcherCount}` : ''}`}
          </p>
        </div>
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
          {summary && summary.bloatCount > 0 && (
            <Button variant="secondary" size="sm" leftIcon={<Trash2 size={14} />} disabled={isCleaning} onClick={handleCleanBloat}>
              {isCleaning ? 'Cleaning...' : `Clean bloat (${summary.bloatCount.toLocaleString()})`}
            </Button>
          )}
          {failedIssues.length > 0 && (
            <Button variant="secondary" size="sm" leftIcon={<AlertCircle size={14} color="var(--color-warning)" />} onClick={() => setIsAttentionSheetOpen(true)}>
              Needs attention ({failedIssues.length})
            </Button>
          )}
          <Button variant="primary" size="sm" leftIcon={<Plus size={14} />} onClick={handlePickAndIndex}>
            Add folder
          </Button>
        </div>
      </div>

      <IndexingBanner progressProp={indexingProgress} />
      <WorkConnectorsBar onStatus={(text, variant) => setToastMsg({ text, variant })} onRefreshed={() => { void loadSummaryAndIssues(); void loadPage(); }} />
      {isCleaning && (
        <div style={{ padding: '10px 14px', borderRadius: 'var(--radius-sm)', background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
          {cleanupStatus?.message || 'Cleaning duplicate records and search index bloat...'}
        </div>
      )}

      {sources.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '10px' }}>
            <button
              type="button"
              onClick={() => setShowFolders((v) => !v)}
              style={{
                display: 'inline-flex', alignItems: 'center', gap: '6px', background: 'var(--color-surface)',
                border: '1px solid var(--color-hairline)', borderRadius: 'var(--radius-sm)', padding: '6px 12px',
                color: 'var(--color-text)', fontSize: 'var(--text-xs)', fontWeight: 500, cursor: 'pointer',
              }}
            >
              {showFolders ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
              <Folder size={13} color="var(--color-secondary)" />
              <span>{scopedFolder ? `Filtered: ${scopedFolder.split(/[\\/]/).pop()}` : `Source folders (${sources.length})`}</span>
            </button>
            {scopedFolder && (
              <Button size="sm" variant="ghost" onClick={() => { setScopedFolder(null); setPage(0); }}>Clear folder filter</Button>
            )}
          </div>
          {showFolders && (
            <ConnectedSourcesSection
              sources={sources}
              scopedFolder={scopedFolder}
              onSelectFolder={(path) => { setScopedFolder(scopedFolder === path ? null : path); setPage(0); }}
              onClearFilter={() => { setScopedFolder(null); setPage(0); }}
            />
          )}
        </div>
      )}

      <LibraryTableSection
        isLoading={isLoading}
        assets={assets}
        totalAssets={totalAssets}
        summary={summary}
        searchFilter={searchFilter}
        onChangeSearch={setSearchFilter}
        segmentFilter={segmentFilter}
        onChangeSegment={(v) => { setSegmentFilter(v); setPage(0); }}
        scopedFolder={scopedFolder}
        page={page}
        onChangePage={setPage}
        onAddFolder={handlePickAndIndex}
        onOpenAsset={openSourceFile}
      />

      <NeedsAttentionSheet
        isOpen={isAttentionSheetOpen}
        onClose={() => { setIsAttentionSheetOpen(false); onCloseAttention?.(); }}
        issues={failedIssues}
        onShowInFolder={openSourceFile}
      />
      <DragDropOverlay isVisible={showDragOverlay} />
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
