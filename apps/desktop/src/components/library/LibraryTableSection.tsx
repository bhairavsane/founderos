import React from 'react';
import { AssetItem } from '../../types';
import { SearchField, SegmentedControl, EmptyState, Skeleton, Button } from '../ui';
import { FolderPlus } from 'lucide-react';
import { LibraryFileRow } from './LibraryFileRow';
import { LibrarySummaryResponse } from '../../services/libraryApi';

export const LIBRARY_PAGE_SIZE = 50;

interface LibraryTableSectionProps {
  isLoading: boolean;
  assets: AssetItem[];
  totalAssets: number;
  summary: LibrarySummaryResponse | null;
  searchFilter: string;
  onChangeSearch: (v: string) => void;
  segmentFilter: string;
  onChangeSegment: (v: string) => void;
  scopedFolder: string | null;
  page: number;
  onChangePage: (p: number) => void;
  onAddFolder: () => void;
  onOpenAsset: (path: string) => void;
}

export const LibraryTableSection: React.FC<LibraryTableSectionProps> = ({
  isLoading,
  assets,
  totalAssets,
  summary,
  searchFilter,
  onChangeSearch,
  segmentFilter,
  onChangeSegment,
  scopedFolder,
  page,
  onChangePage,
  onAddFolder,
  onOpenAsset,
}) => {
  const overallCount = summary?.totalAssets ?? totalAssets;
  const totalPages = Math.max(1, Math.ceil(totalAssets / LIBRARY_PAGE_SIZE));

  if (isLoading) {
    return (
      <div style={{ background: 'var(--color-surface)', borderRadius: 'var(--radius-lg)', border: '1px solid var(--color-hairline)', padding: '20px', display: 'flex', flexDirection: 'column', gap: '10px' }}>
        {[1, 2, 3, 4, 5].map((i) => <Skeleton key={i} height={42} delayMs={0} />)}
      </div>
    );
  }

  if (overallCount === 0 && !searchFilter && !scopedFolder) {
    return (
      <div style={{ padding: '56px 24px', background: 'var(--color-surface)', borderRadius: 'var(--radius-xl)', border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)' }}>
        <EmptyState
          icon={
            <div style={{ width: '56px', height: '56px', borderRadius: '18px', background: 'var(--color-canvas)', border: '1px solid var(--color-hairline)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
              <FolderPlus size={26} color="var(--color-secondary)" />
            </div>
          }
          title="No files added yet"
          description="Pick a folder on your computer to make your documents, screenshots, and recordings searchable."
          action={<Button variant="primary" size="md" onClick={onAddFolder}>Add folder</Button>}
        />
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '14px' }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px', flexWrap: 'wrap' }}>
        <div style={{ width: '280px' }}>
          <SearchField
            value={searchFilter}
            onChange={(e) => onChangeSearch(e.target.value)}
            onClear={() => onChangeSearch('')}
            placeholder="Filter files by name or path..."
            shortcutHint={null}
          />
        </div>
        <SegmentedControl
          options={[
            { value: 'all', label: `All (${(summary?.totalAssets ?? totalAssets).toLocaleString()})` },
            { value: 'docs', label: `Documents (${(summary?.docsCount ?? 0).toLocaleString()})` },
            { value: 'media', label: `Media (${(summary?.mediaCount ?? 0).toLocaleString()})` },
          ]}
          value={segmentFilter}
          onChange={onChangeSegment}
        />
      </div>

      <div style={{ background: 'var(--color-surface)', borderRadius: 'var(--radius-lg)', border: '1px solid var(--color-hairline)', boxShadow: 'var(--shadow-raised)', overflow: 'hidden' }}>
        <div
          style={{
            display: 'grid',
            gridTemplateColumns: 'minmax(280px, 3fr) 100px 90px 110px 40px',
            gap: '12px',
            padding: '12px 16px',
            borderBottom: '1px solid var(--color-hairline)',
            fontSize: '11px',
            color: 'var(--color-secondary)',
            fontWeight: 'var(--font-medium)',
          }}
        >
          <span>File</span>
          <span>Type</span>
          <span>Size</span>
          <span>Added</span>
          <span style={{ textAlign: 'right' }}>Open</span>
        </div>

        {assets.length === 0 ? (
          <div style={{ padding: '32px', textAlign: 'center', color: 'var(--color-secondary)', fontSize: 'var(--text-sm)' }}>
            No files match the current filter.
          </div>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column' }}>
            {assets.map((asset) => (
              <LibraryFileRow key={asset.id} asset={asset} onOpen={onOpenAsset} />
            ))}
          </div>
        )}

        {totalAssets > LIBRARY_PAGE_SIZE && (
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '12px 18px', borderTop: '1px solid var(--color-hairline)', fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
            <span className="tabular">
              Showing {(page * LIBRARY_PAGE_SIZE + 1).toLocaleString()}–{Math.min((page + 1) * LIBRARY_PAGE_SIZE, totalAssets).toLocaleString()} of {totalAssets.toLocaleString()}
            </span>
            <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
              <Button size="sm" variant="secondary" disabled={page === 0} onClick={() => onChangePage(Math.max(0, page - 1))}>
                Previous
              </Button>
              <span className="tabular">Page {page + 1} / {totalPages}</span>
              <Button size="sm" variant="secondary" disabled={page + 1 >= totalPages} onClick={() => onChangePage(page + 1)}>
                Next
              </Button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
