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
      <div className="hud-glass-card" style={{ padding: '14px', display: 'flex', flexDirection: 'column', gap: '8px', color: '#cbd5e1', fontSize: '12px' }}>
        <div>Image preview unavailable for {fileName}.</div>
        <button
          type="button"
          onClick={onOpenExternal}
          style={{ alignSelf: 'flex-start', height: '28px', padding: '0 12px', borderRadius: '7px', background: '#2563eb', color: '#ffffff', border: '1px solid rgba(147, 197, 253, 0.35)', fontSize: '11.5px', fontWeight: 600, cursor: 'pointer' }}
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
          borderRadius: '10px',
          border: '1px solid rgba(255, 255, 255, 0.08)',
          backgroundColor: 'rgba(10, 12, 18, 0.65)',
          display: 'flex',
          justifyContent: 'center',
          alignItems: 'center',
          backgroundImage: 'repeating-conic-gradient(rgba(255,255,255,0.03) 0% 25%, rgba(0,0,0,0.22) 0% 50%)',
          backgroundSize: '16px 16px',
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
      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: '11px', color: '#94a3b8', flexShrink: 0 }}>
        <span>{dims ? `${dims.w} × ${dims.h} px` : 'Image'}</span>
        <span>{zoomed ? 'Full size (click to fit)' : 'Click to zoom'}</span>
      </div>
    </div>
  );
};
