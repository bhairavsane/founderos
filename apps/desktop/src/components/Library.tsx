import React, { useState, useEffect, useMemo } from 'react';
import { Plus, FolderPlus, AlertCircle } from 'lucide-react';
import { AssetItem } from '../types';
import { Button, SearchField, SegmentedControl, EmptyState } from './ui';
import { fetchAssets, openSourceFile, indexDirectory, listenToIndexingProgress } from '../services/api';
import { pickFolder, fetchFolderSources, FolderSourceInfo } from '../services/libraryApi';
import { standardAssets } from '../fixtures/library';
import { SAMPLE_SOURCES } from './library/sampleSources';
import { ConnectedSourcesSection } from './library/ConnectedSourcesSection';
import { LibraryFileRow } from './library/LibraryFileRow';
import { NeedsAttentionSheet, FileAttentionIssue } from './library/NeedsAttentionSheet';
import { DragDropOverlay } from './library/DragDropOverlay';

export interface LibraryProps {
  initialOpenAttention?: boolean;
  onCloseAttention?: () => void;
}

export const Library: React.FC<LibraryProps> = ({
  initialOpenAttention = false,
  onCloseAttention,
}) => {
  const [assets, setAssets] = useState<AssetItem[]>([]);
  const [sources, setSources] = useState<FolderSourceInfo[]>([]);
  const [searchFilter, setSearchFilter] = useState('');
  const [segmentFilter, setSegmentFilter] = useState('all');
  const [scopedFolder, setScopedFolder] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [isAttentionSheetOpen, setIsAttentionSheetOpen] = useState(
    () => initialOpenAttention || (typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('sheet') === 'attention')
  );

  const queryParams = useMemo(() => {
    if (typeof window === 'undefined') return new URLSearchParams();
    return new URLSearchParams(window.location.search);
  }, []);

  const loadData = () => {
    if (queryParams.get('empty') === 'true') {
      setAssets([]);
      setSources([]);
      return;
    }
    fetchAssets().then((res) => {
      setAssets(res.length > 0 ? res : standardAssets);
    });
    fetchFolderSources().then((res) => {
      setSources(res.length > 0 ? res : SAMPLE_SOURCES);
    });
  };

  useEffect(() => {
    loadData();
    let unlisten: (() => void) | undefined;
    listenToIndexingProgress((prog) => {
      if (prog.state === 'completed' || prog.state === 'failed') loadData();
    }).then((fn) => { unlisten = fn; });
    return () => { if (unlisten) unlisten(); };
  }, []);

  useEffect(() => {
    if (initialOpenAttention) setIsAttentionSheetOpen(true);
  }, [initialOpenAttention]);

  const handlePickAndIndex = async () => {
    const selected = await pickFolder();
    if (selected) {
      await indexDirectory(selected);
      loadData();
    }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(false);
    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      const droppedPath = (e.dataTransfer.files[0] as unknown as { path?: string }).path;
      if (droppedPath) indexDirectory(droppedPath).then(loadData);
    }
  };

  const failedIssues: FileAttentionIssue[] = useMemo(() => {
    return [
      {
        fileName: 'corrupt_scan_2026.tiff',
        filePath: '/Users/founder/Documents/Scans/corrupt_scan_2026.tiff',
        reason: 'Damaged image format header',
      },
      {
        fileName: 'locked_financials.pdf',
        filePath: '/Users/founder/Documents/Legal/locked_financials.pdf',
        reason: 'Password-protected or encrypted PDF',
      },
    ];
  }, []);

  const filteredAssets = useMemo(() => {
    return assets.filter((a) => {
      if (scopedFolder && !a.filePath.startsWith(scopedFolder)) return false;
      if (searchFilter) {
        const q = searchFilter.toLowerCase();
        if (!a.fileName.toLowerCase().includes(q) && !a.filePath.toLowerCase().includes(q)) return false;
      }
      if (segmentFilter === 'docs') return a.mimeType.includes('pdf') || a.mimeType.includes('text');
      if (segmentFilter === 'media') return a.mimeType.includes('image') || a.mimeType.includes('audio') || a.mimeType.includes('video');
      return true;
    });
  }, [assets, searchFilter, segmentFilter, scopedFolder]);

  const showDragOverlay = isDragOver || queryParams.get('drag') === 'true';
  const showDuplicates = queryParams.get('duplicates') === 'true';

  return (
    <div
      onDragOver={(e) => { e.preventDefault(); setIsDragOver(true); }}
      onDragLeave={() => setIsDragOver(false)}
      onDrop={handleDrop}
      style={{
        padding: '32px',
        maxWidth: '1100px',
        margin: '0 auto',
        width: '100%',
        boxSizing: 'border-box',
        display: 'flex',
        flexDirection: 'column',
        gap: '24px',
        position: 'relative',
      }}
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', flexWrap: 'wrap', gap: '16px' }}>
        <div>
          <h1 style={{ margin: 0, fontSize: '28px', fontWeight: 600, letterSpacing: '-0.02em', color: 'var(--color-text)' }}>
            Library
          </h1>
          <p style={{ margin: '4px 0 0', fontSize: 'var(--text-sm)', color: 'var(--color-secondary)' }}>
            Folders and documents indexed into private search and memory.
          </p>
        </div>
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
          {assets.length > 0 && failedIssues.length > 0 && (
            <Button
              variant="secondary"
              size="sm"
              leftIcon={<AlertCircle size={14} color="var(--color-warning)" />}
              onClick={() => setIsAttentionSheetOpen(true)}
            >
              Needs attention ({failedIssues.length})
            </Button>
          )}
          {assets.length > 0 && (
            <Button variant="primary" size="sm" leftIcon={<Plus size={14} />} onClick={handlePickAndIndex}>
              Add folder
            </Button>
          )}
        </div>
      </div>

      <ConnectedSourcesSection
        sources={sources}
        scopedFolder={scopedFolder}
        onSelectFolder={(path) => setScopedFolder(scopedFolder === path ? null : path)}
        onClearFilter={() => setScopedFolder(null)}
      />

      {assets.length === 0 ? (
        <div style={{ padding: '60px 20px', background: 'var(--color-surface)', borderRadius: 'var(--radius-md)', border: '1px solid var(--color-hairline)' }}>
          <EmptyState
            icon={<FolderPlus size={36} color="var(--color-secondary)" />}
            title="No documents indexed yet"
            description="Add a folder to begin private semantic search across your documents."
            action={<Button variant="primary" size="md" onClick={handlePickAndIndex}>Add folder</Button>}
          />
        </div>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '16px' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px', flexWrap: 'wrap' }}>
            <div style={{ width: '280px' }}>
              <SearchField
                value={searchFilter}
                onChange={(e) => setSearchFilter(e.target.value)}
                placeholder="Filter files..."
                shortcutHint={null}
              />
            </div>
            <SegmentedControl
              options={[
                { value: 'all', label: `All (${assets.length})` },
                { value: 'docs', label: 'Documents' },
                { value: 'media', label: 'Media' },
              ]}
              value={segmentFilter}
              onChange={setSegmentFilter}
            />
          </div>

          <div style={{ background: 'var(--color-surface)', borderRadius: 'var(--radius-md)', border: '1px solid var(--color-hairline)', overflow: 'hidden' }}>
            <div
              style={{
                display: 'grid',
                gridTemplateColumns: 'minmax(280px, 3fr) 100px 90px 110px 40px',
                gap: '12px',
                padding: '10px 12px',
                borderBottom: '1px solid var(--color-hairline)',
                fontSize: '11px',
                color: 'var(--color-secondary)',
                fontWeight: 'var(--font-medium)',
              }}
            >
              <span>File</span>
              <span>Type</span>
              <span>Size</span>
              <span>Indexed</span>
              <span style={{ textAlign: 'right' }}>Action</span>
            </div>

            <div style={{ display: 'flex', flexDirection: 'column' }}>
              {filteredAssets.map((asset, idx) => (
                <LibraryFileRow
                  key={asset.id}
                  asset={asset}
                  duplicatesCount={(showDuplicates && idx === 0) ? 2 : undefined}
                  onOpen={openSourceFile}
                />
              ))}
            </div>
          </div>
        </div>
      )}

      <NeedsAttentionSheet
        isOpen={isAttentionSheetOpen}
        onClose={() => {
          setIsAttentionSheetOpen(false);
          if (onCloseAttention) onCloseAttention();
        }}
        issues={failedIssues}
      />

      <DragDropOverlay isVisible={showDragOverlay} />
    </div>
  );
};
