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
          style={{ alignSelf: 'flex-start', padding: '4px 10px', borderRadius: '6px', background: '#1e40af', color: '#fff', border: 'none', fontSize: '11px', cursor: 'pointer' }}
        >
          Open in default app
        </button>
      </div>
    );
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      {authorized && embedReady && mediaActive && modality === 'video' && (
        <div className="hud-glass-card" style={{ overflow: 'hidden', background: '#030712' }}>
          <video
            key={srcUrl}
            ref={(el) => { mediaRef.current = el; }}
            controls
            preload="metadata"
            src={srcUrl}
            onError={() => setCodecError(true)}
            style={{ width: '100%', maxHeight: '260px', display: 'block' }}
          />
        </div>
      )}

      {authorized && embedReady && mediaActive && modality === 'audio' && (
        <div className="hud-glass-card" style={{ padding: '12px', display: 'flex', flexDirection: 'column', gap: '8px' }}>
          <div style={{ fontSize: '11.5px', color: '#cbd5e1', fontWeight: 500 }}>
            Audio player {timestampOrPage ? `· Match at ${timestampOrPage}` : ''}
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

      {snippet && (
        <div className="hud-glass-card" style={{ padding: '12px', fontSize: '12px', lineHeight: 1.55, color: '#cbd5e1', whiteSpace: 'pre-wrap' }}>
          {snippet}
        </div>
      )}
    </div>
  );
};
