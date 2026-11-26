import React, { useEffect, useRef, useState } from 'react';
import { isLiveTauriWebview } from '../../utils/assetUrl';

interface PdfPreviewProps {
  filePath: string;
  fileName: string;
  pageNum: number;
  totalPages: number | null;
  excerptText?: string | null;
  embedReady: boolean;
  onPrevPage: () => void;
  onNextPage: () => void;
  onOpenAtPage: () => void;
}

const navBtnStyle = (enabled: boolean): React.CSSProperties => ({
  height: '28px',
  padding: '0 9px',
  borderRadius: '7px',
  background: 'rgba(255, 255, 255, 0.06)',
  border: '1px solid rgba(255, 255, 255, 0.12)',
  color: enabled ? '#f8fafc' : '#94a3b8',
  fontSize: '11.5px',
  fontWeight: 500,
  cursor: enabled ? 'pointer' : 'not-allowed',
  opacity: enabled ? 1 : 0.45,
});

export const PdfPreview: React.FC<PdfPreviewProps> = ({
  filePath,
  fileName,
  pageNum,
  totalPages,
  excerptText,
  embedReady,
  onPrevPage,
  onNextPage,
  onOpenAtPage,
}) => {
  const bytesCacheRef = useRef<{ path: string; buf: ArrayBuffer } | null>(null);
  const [blobUrl, setBlobUrl] = useState<string | null>(null);
  const [embedFailed, setEmbedFailed] = useState(false);
  const [showFullPdf, setShowFullPdf] = useState(pageNum === 1);
  const [ctaHover, setCtaHover] = useState(false);

  useEffect(() => {
    setShowFullPdf(pageNum === 1 || !excerptText);
  }, [filePath, pageNum, excerptText]);

  useEffect(() => {
    setBlobUrl(null);
    setEmbedFailed(false);
    if (!embedReady || !isLiveTauriWebview()) return;

    let cancelled = false;
    let createdUrl: string | null = null;
    const loadBytes =
      bytesCacheRef.current?.path === filePath
        ? Promise.resolve(bytesCacheRef.current.buf)
        : import('@tauri-apps/api/core')
            .then(({ invoke }) => invoke<ArrayBuffer>('read_binary_preview_file', { filePath }))
            .then((buf) => {
              bytesCacheRef.current = { path: filePath, buf };
              return buf;
            });

    void loadBytes
      .then((buf) => {
        if (cancelled) return;
        createdUrl = URL.createObjectURL(new Blob([buf], { type: 'application/pdf' }));
        setBlobUrl(createdUrl);
      })
      .catch(() => {
        if (!cancelled) setEmbedFailed(true);
      });

    return () => {
      cancelled = true;
      if (createdUrl) URL.revokeObjectURL(createdUrl);
    };
  }, [filePath, pageNum, embedReady]);

  const canRenderIframe = Boolean(blobUrl) && embedReady && !embedFailed;
  const canGoNext = totalPages === null || pageNum < totalPages;
  const displayIframe = canRenderIframe && (showFullPdf || !excerptText);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', flex: 1, minHeight: 0 }}>
      <div
        style={{
          height: '36px',
          flexShrink: 0,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: '8px',
          paddingBottom: '8px',
          borderBottom: '1px solid rgba(255, 255, 255, 0.09)',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
          <button type="button" disabled={pageNum <= 1} onClick={onPrevPage} style={navBtnStyle(pageNum > 1)}>
            Prev
          </button>
          <span
            style={{
              fontSize: '11.5px',
              color: '#cbd5e1',
              fontVariantNumeric: 'tabular-nums',
              padding: '0 4px',
            }}
          >
            Page {pageNum}{totalPages ? ` / ${totalPages}` : ''}
          </span>
          <button type="button" disabled={!canGoNext} onClick={onNextPage} style={navBtnStyle(canGoNext)}>
            Next
          </button>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
          {canRenderIframe && excerptText && (
            <button
              type="button"
              onClick={() => setShowFullPdf((v) => !v)}
              style={navBtnStyle(true)}
            >
              {displayIframe ? `Page ${pageNum} Excerpt` : 'Full PDF'}
            </button>
          )}
          <button
            type="button"
            onClick={onOpenAtPage}
            onMouseEnter={() => setCtaHover(true)}
            onMouseLeave={() => setCtaHover(false)}
            style={{
              height: '28px',
              padding: '0 10px',
              borderRadius: '7px',
              background: ctaHover ? '#1d4ed8' : '#2563eb',
              color: '#ffffff',
              border: '1px solid rgba(147, 197, 253, 0.35)',
              fontSize: '11.5px',
              fontWeight: 600,
              cursor: 'pointer',
            }}
          >
            Open at Page {pageNum}
          </button>
        </div>
      </div>

      {displayIframe ? (
        <div
          style={{
            flex: 1,
            minHeight: '260px',
            overflow: 'hidden',
            borderRadius: '10px',
            border: '1px solid rgba(255, 255, 255, 0.1)',
            background: '#141720',
            display: 'flex',
            flexDirection: 'column',
          }}
        >
          <iframe
            key={`${blobUrl}#page=${pageNum}`}
            title={`PDF preview for ${fileName}`}
            src={`${blobUrl}#page=${pageNum}&view=FitH`}
            onError={() => setEmbedFailed(true)}
            style={{ width: '100%', height: '100%', flex: 1, border: 'none', background: '#141720' }}
          />
        </div>
      ) : (
        <div className="hud-glass-card" style={{ padding: '12px 14px', display: 'flex', flexDirection: 'column', gap: '8px', overflowY: 'auto' }}>
          <div style={{ fontSize: '11px', fontWeight: 600, color: '#94a3b8', letterSpacing: '0.02em' }}>
            Matched Excerpt · Page {pageNum}{totalPages ? ` / ${totalPages}` : ''}
          </div>
          <div style={{ fontSize: '12.5px', lineHeight: 1.58, color: '#cbd5e1', whiteSpace: 'pre-wrap' }}>
            {excerptText || 'No indexed excerpt for this page.'}
          </div>
        </div>
      )}
    </div>
  );
};
