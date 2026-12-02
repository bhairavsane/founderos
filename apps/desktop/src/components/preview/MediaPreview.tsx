import React, { useEffect, useRef, useState } from 'react';
import { Modality } from '../../types.ts';
import { parseTimestampSeconds, resolveLocalAssetUrl } from '../../utils/assetUrl';

interface MediaPreviewProps {
  filePath: string;
  fileName: string;
  modality: Modality;
  timestampOrPage?: string;
  snippet?: string;
  mediaActive: boolean;
  embedReady: boolean;
  onOpenExternal: () => void;
}

export const MediaPreview: React.FC<MediaPreviewProps> = ({
  filePath,
  fileName,
  modality,
  timestampOrPage,
  snippet,
  mediaActive,
  embedReady,
  onOpenExternal,
}) => {
  const [codecError, setCodecError] = useState(false);
  const [authorized, setAuthorized] = useState(() => !(typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window));
  const mediaRef = useRef<HTMLVideoElement | HTMLAudioElement | null>(null);

  useEffect(() => {
    setCodecError(false);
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

  useEffect(() => {
    if (!mediaActive && mediaRef.current) {
      mediaRef.current.pause();
      mediaRef.current.removeAttribute('src');
      mediaRef.current.load();
    }
  }, [mediaActive]);

  const sec = parseTimestampSeconds(timestampOrPage);
  const baseUrl = resolveLocalAssetUrl(filePath);
  const srcUrl = sec !== null ? `${baseUrl}#t=${sec}` : baseUrl;

  if (codecError) {
    return (
      <div className="hud-glass-card" style={{ padding: '14px', display: 'flex', flexDirection: 'column', gap: '8px', color: '#cbd5e1', fontSize: '12px' }}>
        <div>Preview codec unavailable in embedded viewer for {fileName}.</div>
        {snippet && <div style={{ color: '#94a3b8', whiteSpace: 'pre-wrap' }}>{snippet}</div>}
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
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px', flex: 1, minHeight: 0 }}>
      {authorized && embedReady && mediaActive && modality === 'video' && (
        <div style={{ flex: 1, minHeight: 0, overflow: 'hidden', borderRadius: '10px', border: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(10, 12, 18, 0.65)', display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <video
            key={srcUrl}
            ref={(el) => { mediaRef.current = el; }}
            controls
            preload="metadata"
            src={srcUrl}
            onError={() => setCodecError(true)}
            style={{ width: '100%', maxHeight: '100%', display: 'block' }}
          />
        </div>
      )}

      {authorized && embedReady && mediaActive && modality === 'audio' && (
        <div style={{ padding: '14px', borderRadius: '10px', border: '1px solid rgba(255, 255, 255, 0.08)', background: 'rgba(10, 12, 18, 0.65)', display: 'flex', flexDirection: 'column', gap: '8px' }}>
          <div style={{ fontSize: '11.5px', color: '#cbd5e1', fontWeight: 500 }}>
            Audio player {timestampOrPage ? `· ${timestampOrPage}` : ''}
          </div>
          <audio
            key={srcUrl}
            ref={(el) => { mediaRef.current = el; }}
            controls
            preload="metadata"
            src={srcUrl}
            onError={() => setCodecError(true)}
            style={{ width: '100%' }}
          />
        </div>
      )}
    </div>
  );
};
