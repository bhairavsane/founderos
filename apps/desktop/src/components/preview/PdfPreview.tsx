import React, { useEffect, useRef, useState } from 'react';
import { isLiveTauriWebview } from '../../utils/assetUrl';
import { FileTypeBadge } from '../ui/FileTypeBadge';

interface PdfPreviewProps {
  filePath: string;
  fileName: string;
  pageNum: number;
  totalPages: number | null;
  duplicateCount?: number;
  embedReady: boolean;
  onPrevPage: () => void;
  onNextPage: () => void;
  onOpenExternal: () => void;
}

const stepperBtnStyle = (enabled: boolean): React.CSSProperties => ({
  width: '22px',
  height: '22px',
  display: 'inline-flex',
  alignItems: 'center',
  justifyContent: 'center',
  borderRadius: '5px',
  background: 'transparent',
  border: 'none',
  color: enabled ? '#f8fafc' : '#64748b',
  fontSize: '14px',
  lineHeight: 1,
  cursor: enabled ? 'pointer' : 'not-allowed',
  opacity: enabled ? 1 : 0.45,
});

export const PdfPreview: React.FC<PdfPreviewProps> = ({
  filePath,
  fileName,
  pageNum,
  totalPages,
  duplicateCount = 1,
  embedReady,
  onPrevPage,
  onNextPage,
  onOpenExternal,
}) => {
  const bytesCacheRef = useRef<{ path: string; buf: ArrayBuffer } | null>(null);
  const [blobUrl, setBlobUrl] = useState<string | null>(null);
  const [embedFailed, setEmbedFailed] = useState(false);
  const [ctaHover, setCtaHover] = useState(false);

  const safePage = totalPages ? Math.max(1, Math.min(pageNum, totalPages)) : Math.max(1, pageNum);
  const showStepper = totalPages !== null && totalPages > 1;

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
  }, [filePath, safePage, embedReady]);

  const canRenderIframe = Boolean(blobUrl) && embedReady && !embedFailed;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', flex: 1, minHeight: 0 }}>
      <div style={{ height: '32px', flexShrink: 0, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <button
            type="button"
            className="hud-preview-icon-btn"
            onClick={onOpenExternal}
            title="Open file"
            aria-label={`Open ${fileName}`}
          >
            <FileTypeBadge fileName={fileName} showLabel={false} iconSize={16} />
          </button>
          <span style={{ fontSize: '13px', fontWeight: 600, color: '#f8fafc', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {fileName}
          </span>
          {duplicateCount > 1 && (
            <span style={{ fontSize: '10px', color: '#94a3b8', flexShrink: 0 }}>
              +{duplicateCount - 1}
            </span>
          )}
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexShrink: 0 }}>
          {showStepper && (
            <div style={{ display: 'inline-flex', alignItems: 'center', gap: '2px', height: '28px', padding: '0 4px', borderRadius: '7px', background: 'rgba(255, 255, 255, 0.05)', border: '1px solid rgba(255, 255, 255, 0.1)' }}>
              <button type="button" aria-label="Previous page" title="Previous page" disabled={safePage <= 1} onClick={onPrevPage} style={stepperBtnStyle(safePage > 1)}>‹</button>
              <span style={{ fontSize: '11.5px', color: '#cbd5e1', fontVariantNumeric: 'tabular-nums', padding: '0 4px' }}>
                {safePage} / {totalPages}
              </span>
              <button type="button" aria-label="Next page" title="Next page" disabled={safePage >= totalPages} onClick={onNextPage} style={stepperBtnStyle(safePage < totalPages)}>›</button>
            </div>
          )}
          <button
            type="button"
            onClick={onOpenExternal}
            onMouseEnter={() => setCtaHover(true)}
            onMouseLeave={() => setCtaHover(false)}
            style={{ height: '28px', padding: '0 12px', borderRadius: '7px', background: ctaHover ? '#1d4ed8' : '#2563eb', color: '#ffffff', border: '1px solid rgba(147, 197, 253, 0.35)', fontSize: '11.5px', fontWeight: 600, cursor: 'pointer' }}
          >
            Open
          </button>
        </div>
      </div>

      {canRenderIframe ? (
        <div style={{ flex: 1, minHeight: 0, height: '100%', overflow: 'hidden', borderRadius: '10px', border: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(10, 12, 18, 0.65)', display: 'flex', flexDirection: 'column' }}>
          <iframe
            key={`${filePath}#${safePage}`}
            title={`PDF preview for ${fileName}`}
            src={`${blobUrl}#page=${safePage}&view=FitH`}
            onError={() => setEmbedFailed(true)}
            style={{ width: '100%', height: '100%', flex: 1, border: 'none', background: 'transparent' }}
          />
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, borderRadius: '10px', border: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(10, 12, 18, 0.65)', display: 'flex', alignItems: 'center', justifyContent: 'center', padding: '20px', color: '#94a3b8', fontSize: '12px', textAlign: 'center' }}>
          {embedFailed ? 'PDF inline preview unavailable. Click Open to view.' : 'Loading PDF preview…'}
        </div>
      )}
    </div>
  );
};
