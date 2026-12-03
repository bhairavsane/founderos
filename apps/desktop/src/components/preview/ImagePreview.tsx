import React, { useEffect, useState } from 'react';
import { resolveLocalAssetUrl } from '../../utils/assetUrl';

interface ImagePreviewProps {
  filePath: string;
  fileName: string;
  onOpenExternal: () => void;
}

export const ImagePreview: React.FC<ImagePreviewProps> = ({ filePath, fileName, onOpenExternal }) => {
  const [zoomed, setZoomed] = useState(false);
  const [dims, setDims] = useState<{ w: number; h: number } | null>(null);
  const [failed, setFailed] = useState(false);
  const [authorized, setAuthorized] = useState(() => !(typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window));

  useEffect(() => {
    setZoomed(false);
    setDims(null);
    setFailed(false);
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
      setAuthorized(true);
      return;
    }
    let cancelled = false;
    setAuthorized(false);
    void import('@tauri-apps/api/core')
      .then(({ invoke }) => invoke<boolean>('authorize_preview_asset', { filePath }))
      .then((ok) => { if (!cancelled) setAuthorized(ok); })
      .catch(() => { if (!cancelled) setAuthorized(true); });
    return () => { cancelled = true; };
  }, [filePath]);

  if (failed) {
    return (
      <div className="hud-glass-card" style={{ padding: '14px', display: 'flex', flexDirection: 'column', gap: '8px', color: '#5A606D', fontSize: '12px' }}>
        <div>Image preview unavailable for {fileName}.</div>
        <button
          type="button"
          onClick={onOpenExternal}
          style={{ alignSelf: 'flex-start', height: '28px', padding: '0 14px', borderRadius: '999px', background: '#111317', color: '#ffffff', border: 'none', fontSize: '11.5px', fontWeight: 500, cursor: 'pointer' }}
        >
          Open
        </button>
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', flex: 1, minHeight: 0 }}>
      <div
        style={{
          flex: 1,
          minHeight: 0,
          overflow: zoomed ? 'auto' : 'hidden',
          borderRadius: '18px',
          border: '1px solid rgba(17, 19, 23, 0.06)',
          backgroundColor: '#FFFFFF',
          display: 'flex',
          justifyContent: 'center',
          alignItems: 'center',
          cursor: zoomed ? 'zoom-out' : 'zoom-in',
        }}
        onClick={() => setZoomed((z) => !z)}
        title={zoomed ? 'Click to fit' : 'Click to zoom'}
      >
        {authorized && (
          <img
            src={resolveLocalAssetUrl(filePath)}
            alt={fileName}
            onLoad={(e) => setDims({ w: e.currentTarget.naturalWidth, h: e.currentTarget.naturalHeight })}
            onError={() => setFailed(true)}
            style={{
              maxWidth: zoomed ? 'none' : '100%',
              maxHeight: zoomed ? 'none' : '100%',
              objectFit: zoomed ? 'none' : 'contain',
            }}
          />
        )}
      </div>
      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '11px', color: '#5A606D', flexShrink: 0 }}>
        <span>{dims ? `${dims.w} × ${dims.h} px` : 'Image'}</span>
        <span>{zoomed ? 'Full size (click to fit)' : 'Click to zoom'}</span>
      </div>
    </div>
  );
};
