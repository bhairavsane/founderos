import React, { useEffect, useState } from 'react';
import { isLiveTauriWebview, resolveLocalAssetUrl } from '../../utils/assetUrl';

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
  const [embedFailed, setEmbedFailed] = useState(false);

  useEffect(() => {
    setEmbedFailed(false);
  }, [filePath, pageNum]);

  const assetUrl = resolveLocalAssetUrl(filePath);
  const canRenderIframe = embedReady && isLiveTauriWebview() && !embedFailed;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', flex: 1, minHeight: 0 }}>
      <div
        className="hud-glass-card"
        style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', padding: '7px 10px' }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px' }}>
          <button
            type="button"
            disabled={pageNum <= 1}
            onClick={onPrevPage}
            style={{
              fontSize: '11px',
              padding: '4px 9px',
              borderRadius: '6px',
              background: 'rgba(255, 255, 255, 0.08)',
              color: '#f8fafc',
              border: '1px solid rgba(255, 255, 255, 0.12)',
              cursor: pageNum > 1 ? 'pointer' : 'not-allowed',
              opacity: pageNum > 1 ? 1 : 0.45,
            }}
          >
            Prev
          </button>
          <button
            type="button"
            disabled={totalPages !== null && pageNum >= totalPages}
            onClick={onNextPage}
            style={{
              fontSize: '11px',
              padding: '4px 9px',
              borderRadius: '6px',
              background: 'rgba(255, 255, 255, 0.08)',
              color: '#f8fafc',
              border: '1px solid rgba(255, 255, 255, 0.12)',
              cursor: totalPages === null || pageNum < totalPages ? 'pointer' : 'not-allowed',
              opacity: totalPages === null || pageNum < totalPages ? 1 : 0.45,
            }}
          >
            Next
          </button>
        </div>
        <button
          type="button"
          onClick={onOpenAtPage}
          style={{
            fontSize: '11px',
            fontWeight: 600,
            padding: '4px 10px',
            borderRadius: '6px',
            background: '#1e40af',
            color: '#ffffff',
            border: '1px solid rgba(147, 197, 253, 0.35)',
            cursor: 'pointer',
          }}
        >
          Open at Page {pageNum}
        </button>
      </div>

      {canRenderIframe ? (
        <div className="hud-glass-card" style={{ flex: 1, minHeight: '260px', overflow: 'hidden', display: 'flex', flexDirection: 'column' }}>
          <iframe
            key={`${filePath}#${pageNum}`}
            title={`PDF preview for ${fileName}`}
            src={`${assetUrl}#page=${pageNum}&toolbar=0&view=FitH`}
            onError={() => setEmbedFailed(true)}
            style={{ width: '100%', height: '100%', flex: 1, border: 'none', background: '#0f172a' }}
          />
        </div>
      ) : (
        <div
          className="hud-glass-card"
          style={{ fontSize: '12.5px', lineHeight: 1.55, color: '#cbd5e1', padding: '12px', whiteSpace: 'pre-wrap' }}
        >
          {excerptText || 'No indexed excerpt for this page.'}
        </div>
      )}
    </div>
  );
};
