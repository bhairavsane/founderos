import React, { useEffect, useState } from 'react';
import { BoundedPreviewResult, SearchResultItem } from '../types';
import { Button } from './ui/Button';
import { ExternalLink } from './Icons';
import { FileTypeBadge } from './ui/FileTypeBadge';
import { readBoundedPreview } from '../services/api';
import { StructuredTextPreview } from './preview/StructuredTextPreview';
import { PdfPreview } from './preview/PdfPreview';
import { ImagePreview } from './preview/ImagePreview';
import { MediaPreview } from './preview/MediaPreview';
import { resolvePreviewKind } from './HUDPreviewPane';
import { cleanRowSnippet } from './HUDResultRow';

interface SearchResultPreviewModalProps {
  item: SearchResultItem | null;
  highlightQuery?: string;
  onClose: () => void;
  onOpenSource: (filePath: string) => void;
}

export const SearchResultPreviewModal: React.FC<SearchResultPreviewModalProps> = ({
  item,
  highlightQuery = '',
  onClose,
  onOpenSource,
}) => {
  const [loadedPreview, setLoadedPreview] = useState<BoundedPreviewResult | null>(null);
  const [pdfPage, setPdfPage] = useState(1);

  useEffect(() => {
    setPdfPage(1);
  }, [item?.id]);

  useEffect(() => {
    if (!item) {
      setLoadedPreview(null);
      return;
    }
    let cancelled = false;
    readBoundedPreview({
      filePath: item.filePath,
      assetId: item.assetId,
      query: highlightQuery,
      snippet: item.snippet,
      page: pdfPage,
    })
      .then((res) => { if (!cancelled) setLoadedPreview(res); })
      .catch(() => { if (!cancelled) setLoadedPreview(null); });
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      cancelled = true;
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [item, highlightQuery, pdfPage, onClose]);

  if (!item) return null;

  const kind = resolvePreviewKind(item.fileName);
  const isPdf = kind === 'pdf';
  const hasRichLines = Boolean(loadedPreview && !loadedPreview.isBinary && !loadedPreview.isPdf && loadedPreview.lines.length > 0);
  const cleanSnippet = cleanRowSnippet(item.snippet) || item.snippet;

  return (
    <div
      role="presentation"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: 'fixed',
        inset: 0,
        background: 'rgba(0, 0, 0, 0.7)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'center',
        zIndex: 1000,
        padding: '24px',
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="preview-title"
        style={{
          background: 'var(--color-panel)',
          border: '1px solid var(--color-hairline)',
          borderRadius: 'var(--radius-lg)',
          boxShadow: 'var(--shadow-sheet)',
          padding: 'var(--space-6)',
          width: '100%',
          maxWidth: isPdf ? '780px' : '640px',
          height: isPdf ? '620px' : undefined,
          display: 'flex',
          flexDirection: 'column',
          gap: 'var(--space-4)',
        }}
      >
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: '10px', minWidth: 0 }}>
            <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={18} />
            <div style={{ display: 'flex', flexDirection: 'column', gap: '2px', minWidth: 0 }}>
              <span
                id="preview-title"
                style={{
                  fontSize: 'var(--text-base)',
                  fontWeight: 'var(--font-semibold)',
                  color: 'var(--color-text)',
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                  whiteSpace: 'nowrap',
                }}
              >
                {item.fileName}
              </span>
              <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {item.filePath}
              </span>
            </div>
          </div>
          <button
            onClick={onClose}
            aria-label="Close preview"
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--color-secondary)',
              fontSize: '18px',
              cursor: 'pointer',
              padding: '4px',
              borderRadius: 'var(--radius-sm)',
            }}
          >
            ✕
          </button>
        </div>

        <div
          style={{
            flex: isPdf ? 1 : undefined,
            minHeight: isPdf ? 0 : undefined,
            background: 'var(--color-surface)',
            borderRadius: 'var(--radius-md)',
            padding: isPdf ? '12px' : '20px',
            border: '1px solid var(--color-hairline)',
            display: 'flex',
            flexDirection: 'column',
            gap: '12px',
          }}
        >
          {isPdf ? (
            <PdfPreview
              filePath={item.filePath}
              fileName={item.fileName}
              pageNum={pdfPage}
              totalPages={loadedPreview?.totalPages ?? null}
              embedReady={true}
              onPrevPage={() => setPdfPage((p) => Math.max(1, p - 1))}
              onNextPage={() => setPdfPage((p) => p + 1)}
              onOpenExternal={() => onOpenSource(item.filePath)}
            />
          ) : kind === 'image' ? (
            <ImagePreview filePath={item.filePath} fileName={item.fileName} onOpenExternal={() => onOpenSource(item.filePath)} />
          ) : kind === 'video' || kind === 'audio' ? (
            <MediaPreview
              filePath={item.filePath}
              fileName={item.fileName}
              modality={kind}
              timestampOrPage={item.timestampOrPage}
              mediaActive={true}
              embedReady={true}
              onOpenExternal={() => onOpenSource(item.filePath)}
            />
          ) : hasRichLines || kind === 'text' ? (
            <div style={{ maxHeight: '360px', overflowY: 'auto' }}>
              <StructuredTextPreview
                fileName={item.fileName}
                query={highlightQuery}
                snippet={cleanSnippet}
                loadedPreview={loadedPreview}
              />
            </div>
          ) : (
            <p
              style={{
                fontSize: 'var(--text-sm)',
                color: 'var(--color-text)',
                lineHeight: 1.6,
                margin: 0,
                whiteSpace: 'pre-wrap',
                maxHeight: '300px',
                overflowY: 'auto',
              }}
            >
              {cleanRowSnippet(loadedPreview?.excerptText || '') || cleanSnippet}
            </p>
          )}
        </div>

        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: '8px' }}>
          <Button variant="secondary" onClick={onClose}>
            Close
          </Button>
          <Button
            variant="primary"
            onClick={() => {
              onOpenSource(item.filePath);
              onClose();
            }}
          >
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: '6px' }}>
              <ExternalLink size={14} />
              Open file
            </span>
          </Button>
        </div>
      </div>
    </div>
  );
};
