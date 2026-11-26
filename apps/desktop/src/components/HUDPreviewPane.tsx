import React, { useEffect, useRef, useState } from 'react';
import { convertFileSrc } from '@tauri-apps/api/core';
import { BoundedPreviewResult, SearchResultItem } from '../types.ts';
import { openSourceFile, readBoundedPreview } from '../services/api';
import { describeFileType } from '../utils/fileType';
import { FileTypeBadge } from './ui/FileTypeBadge';
import { CodeSnippetView } from './CodeSnippetView';

interface HUDPreviewPaneProps {
  item: SearchResultItem | null;
  query?: string;
  previewOverride?: BoundedPreviewResult | null;
  onOpenAtPage?: (filePath: string, page?: number) => void;
  previewLoader?: typeof readBoundedPreview;
}

export function parsePageBadge(label?: string): number | null {
  if (!label) return null;
  const m = label.match(/Page\s+(\d+)/i);
  if (!m) return null;
  const n = Number(m[1]);
  return Number.isFinite(n) && n >= 1 ? n : null;
}

export function isPdfHit(item: SearchResultItem): boolean {
  return item.fileName.toLowerCase().endsWith('.pdf') || parsePageBadge(item.timestampOrPage) !== null;
}

export function shouldCommitPreviewLoad(loadKey: string, currentKey: string | null): boolean {
  return Boolean(currentKey && loadKey === currentKey);
}

function resolveImageSrc(filePath: string): string {
  if (/^https?:\/\//i.test(filePath) || filePath.startsWith('data:')) return filePath;
  try {
    return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
      ? convertFileSrc(filePath)
      : filePath;
  } catch {
    return filePath;
  }
}

export const HUDPreviewPane: React.FC<HUDPreviewPaneProps> = ({
  item,
  query = '',
  previewOverride = null,
  onOpenAtPage,
  previewLoader = readBoundedPreview,
}) => {
  const [loadedState, setLoadedState] = useState<{ key: string; data: BoundedPreviewResult } | null>(null);
  const [pdfPageState, setPdfPageState] = useState<{ itemId: string; page: number } | null>(null);
  const activeKeyRef = useRef<string | null>(null);

  const effectivePage = item
    ? (pdfPageState?.itemId === item.id ? pdfPageState.page : (parsePageBadge(item.timestampOrPage) ?? 1))
    : 1;
  const activeKey = item ? `${item.id}:${isPdfHit(item) ? effectivePage : 'file'}` : null;

  useEffect(() => {
    if (previewOverride || !item || !activeKey || item.modality === 'image' || item.modality === 'audio' || item.modality === 'video') {
      activeKeyRef.current = null;
      return;
    }
    const targetPage = isPdfHit(item) ? effectivePage : undefined;
    const key = activeKey;
    activeKeyRef.current = key;
    let cancelled = false;
    void previewLoader({
      filePath: item.filePath,
      assetId: item.assetId,
      query,
      snippet: item.snippet,
      page: targetPage,
    })
      .then((res) => {
        if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) {
          setLoadedState({ key, data: res });
        }
      })
      .catch(() => {
        if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) {
          setLoadedState(null);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [activeKey, item?.id, item?.filePath, query, previewOverride, previewLoader]);

  if (!item) {
    return (
      <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', color: 'var(--muted)', fontSize: '12px', padding: '24px' }}>
        Select a result to inspect preview
      </div>
    );
  }

  const loadedPreview = previewOverride ?? (loadedState?.key === activeKey ? loadedState.data : null);
  const descriptor = describeFileType(item.fileName);
  const isPdf = isPdfHit(item) || Boolean(loadedPreview?.isPdf);
  const pageNum = loadedPreview?.page ?? parsePageBadge(item.timestampOrPage) ?? effectivePage;
  const pdfPage = effectivePage;
  const setPdfPage = (updater: (prev: number) => number) => {
    setPdfPageState({ itemId: item.id, page: updater(effectivePage) });
  };
  const totalPages = loadedPreview?.totalPages ?? null;
  const openTarget = (page?: number) => {
    if (onOpenAtPage) onOpenAtPage(item.filePath, page);
    else void openSourceFile(item.filePath);
  };

  return (
    <div style={{ flex: 1, borderLeft: '1px solid var(--border)', background: '#0a0d14', padding: '16px 18px', display: 'flex', flexDirection: 'column', gap: '12px', overflowY: 'auto' }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px', minWidth: 0 }}>
          <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={20} />
          <div style={{ minWidth: 0 }}>
            <div style={{ fontSize: '13.5px', fontWeight: 600, color: 'var(--text)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {item.fileName}
            </div>
            <div style={{ fontSize: '11px', color: 'var(--muted)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {item.filePath}
            </div>
          </div>
        </div>
        <span style={{ fontSize: '10px', fontWeight: 600, padding: '2px 7px', borderRadius: '4px', background: '#1e293b', color: '#93c5fd', flexShrink: 0 }}>
          {isPdf ? `Page ${pageNum}${totalPages ? ` / ${totalPages}` : ''}` : descriptor.label}
        </span>
      </div>

      {loadedPreview && !loadedPreview.exists && (
        <div role="status" style={{ padding: '10px 12px', borderRadius: '6px', background: 'rgba(239, 68, 68, 0.12)', border: '1px solid rgba(239, 68, 68, 0.35)', color: '#fca5a5', fontSize: '12px' }}>
          Missing file: no longer found on disk. Showing indexed metadata only.
        </div>
      )}

      {loadedPreview?.isBinary && !isPdf && (
        <div role="status" style={{ padding: '10px 12px', borderRadius: '6px', background: '#111827', border: '1px solid #334155', color: '#cbd5e1', fontSize: '12px' }}>
          Binary file detected — raw bytes hidden safely.
        </div>
      )}

      {item.modality === 'image' && (
        <div style={{ border: '1px solid var(--border)', borderRadius: '8px', overflow: 'hidden', background: '#030712', display: 'flex', justifyContent: 'center', maxHeight: '210px' }}>
          <img src={resolveImageSrc(item.filePath)} alt={item.fileName} style={{ maxWidth: '100%', maxHeight: '210px', objectFit: 'contain' }} />
        </div>
      )}

      {isPdf && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', background: '#111827', padding: '7px 10px', borderRadius: '6px', border: '1px solid #1e293b' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
              <button type="button" disabled={pdfPage <= 1} onClick={() => setPdfPage((p) => Math.max(1, p - 1))} style={{ fontSize: '11px', padding: '3px 8px', borderRadius: '4px', background: '#1e293b', color: '#e2e8f0', border: 'none', cursor: pdfPage > 1 ? 'pointer' : 'not-allowed', opacity: pdfPage > 1 ? 1 : 0.45 }}>
                Prev
              </button>
              <button type="button" disabled={totalPages !== null && pdfPage >= totalPages} onClick={() => setPdfPage((p) => p + 1)} style={{ fontSize: '11px', padding: '3px 8px', borderRadius: '4px', background: '#1e293b', color: '#e2e8f0', border: 'none', cursor: totalPages === null || pdfPage < totalPages ? 'pointer' : 'not-allowed', opacity: totalPages === null || pdfPage < totalPages ? 1 : 0.45 }}>
                Next
              </button>
            </div>
            <button type="button" onClick={() => openTarget(pageNum)} style={{ fontSize: '11px', fontWeight: 600, padding: '4px 9px', borderRadius: '4px', background: '#1d4ed8', color: '#ffffff', border: 'none', cursor: 'pointer' }}>
              Open at Page {pageNum}
            </button>
          </div>
          <div style={{ fontSize: '12.5px', lineHeight: 1.55, color: '#cbd5e1', background: '#111827', padding: '12px', borderRadius: '8px', border: '1px solid var(--border)', whiteSpace: 'pre-wrap' }}>
            {loadedPreview?.excerptText || item.snippet || 'No indexed excerpt for this page.'}
          </div>
        </div>
      )}

      {!isPdf && !loadedPreview?.isBinary && loadedPreview && loadedPreview.lines.length > 0 && (
        <CodeSnippetView
          lines={loadedPreview.lines}
          query={query}
          matchLine={loadedPreview.matchLine}
          truncated={loadedPreview.truncated}
          startLine={loadedPreview.startLine}
          totalLines={loadedPreview.totalLines}
        />
      )}

      {!isPdf && (!loadedPreview || loadedPreview.lines.length === 0) && item.snippet && (
        <div style={{ fontSize: '12.5px', lineHeight: 1.55, color: '#cbd5e1', background: '#111827', padding: '12px', borderRadius: '8px', border: '1px solid var(--border)', whiteSpace: 'pre-wrap' }}>
          {item.snippet}
        </div>
      )}
    </div>
  );
};
