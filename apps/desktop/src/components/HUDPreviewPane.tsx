import React, { useEffect, useRef, useState } from 'react';
import { BoundedPreviewResult, SearchResultItem } from '../types.ts';
import { openSourceFile, readBoundedPreview } from '../services/api';
import { describeFileType } from '../utils/fileType';
import { FileTypeBadge } from './ui/FileTypeBadge';
import { PdfPreview } from './preview/PdfPreview';
import { ImagePreview } from './preview/ImagePreview';
import { MediaPreview } from './preview/MediaPreview';
import { StructuredTextPreview } from './preview/StructuredTextPreview';

export const PREVIEW_SETTLE_DEBOUNCE_MS = 135;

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

export function isHeavyEmbedSettled(activeKey: string | null, settledKey: string | null): boolean {
  return Boolean(activeKey && settledKey && activeKey === settledKey);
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
  const [settledKey, setSettledKey] = useState<string | null>(null);
  const [hudActive, setHudActive] = useState(true);
  const activeKeyRef = useRef<string | null>(null);

  const effectivePage = item
    ? (pdfPageState?.itemId === item.id ? pdfPageState.page : (parsePageBadge(item.timestampOrPage) ?? 1))
    : 1;
  const activeKey = item ? `${item.id}:${isPdfHit(item) ? effectivePage : 'file'}` : null;

  useEffect(() => {
    if (!activeKey) { setSettledKey(null); return; }
    const timer = setTimeout(() => setSettledKey(activeKey), PREVIEW_SETTLE_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [activeKey]);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    let unlisten: (() => void) | undefined;
    const onHidden = () => setHudActive(false);
    const onVisChange = () => setHudActive(!document.hidden);
    const onFocus = () => setHudActive(true);
    window.addEventListener('blur', onHidden);
    window.addEventListener('pagehide', onHidden);
    window.addEventListener('focus', onFocus);
    document.addEventListener('visibilitychange', onVisChange);
    if ('__TAURI_INTERNALS__' in window) {
      void import('@tauri-apps/api/event').then(({ listen }) =>
        listen<boolean>('hud-visibility-changed', (ev) => setHudActive(Boolean(ev.payload)))
      ).then((fn) => { unlisten = fn; }).catch(() => {});
    }
    return () => {
      window.removeEventListener('blur', onHidden);
      window.removeEventListener('pagehide', onHidden);
      window.removeEventListener('focus', onFocus);
      document.removeEventListener('visibilitychange', onVisChange);
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (previewOverride || !item || !activeKey || item.modality === 'image' || item.modality === 'audio' || item.modality === 'video') {
      activeKeyRef.current = null;
      return;
    }
    const key = activeKey;
    activeKeyRef.current = key;
    let cancelled = false;
    void previewLoader({
      filePath: item.filePath, assetId: item.assetId, query, snippet: item.snippet, page: isPdfHit(item) ? effectivePage : undefined,
    })
      .then((res) => { if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) setLoadedState({ key, data: res }); })
      .catch(() => { if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) setLoadedState(null); });
    return () => { cancelled = true; };
  }, [activeKey, item?.id, item?.filePath, query, previewOverride, previewLoader]);

  if (!item) {
    return (
      <div style={{ flex: 1, display: 'flex', alignItems: 'center', justifyContent: 'center', color: '#94a3b8', fontSize: '12px', padding: '24px' }}>
        Select an item to preview
      </div>
    );
  }

  const loadedPreview = previewOverride ?? (loadedState?.key === activeKey ? loadedState.data : null);
  const descriptor = describeFileType(item.fileName);
  const isPdf = isPdfHit(item) || Boolean(loadedPreview?.isPdf);
  const pageNum = loadedPreview?.page ?? effectivePage;
  const totalPages = loadedPreview?.totalPages ?? null;
  const duplicateCount = item.duplicateCount ?? 1;
  const embedReady = isHeavyEmbedSettled(activeKey, settledKey);
  const openTarget = (page?: number) => {
    if (onOpenAtPage) onOpenAtPage(item.filePath, page);
    else void openSourceFile(item.filePath);
  };

  return (
    <div style={{ flex: 1, minHeight: 0, borderLeft: '1px solid rgba(255, 255, 255, 0.1)', background: 'rgba(0, 0, 0, 0.18)', padding: '14px 16px', display: 'flex', flexDirection: 'column', gap: '10px', overflowY: 'auto' }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px', minWidth: 0 }}>
          <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={18} />
          <div style={{ minWidth: 0 }}>
            <div style={{ fontSize: '13.5px', fontWeight: 600, color: '#f8fafc', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {item.fileName}
            </div>
            <div style={{ fontSize: '11px', color: '#94a3b8', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {item.filePath}
            </div>
          </div>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexShrink: 0 }}>
          {duplicateCount > 1 && (
            <span style={{ fontSize: '10px', fontWeight: 500, padding: '2px 6px', borderRadius: '5px', background: 'rgba(255, 255, 255, 0.05)', border: '1px solid rgba(255, 255, 255, 0.08)', color: '#94a3b8' }}>
              +{duplicateCount - 1} {duplicateCount === 2 ? 'copy' : 'copies'}
            </span>
          )}
          <span style={{ fontSize: '10px', fontWeight: 600, padding: '2px 7px', borderRadius: '5px', background: 'rgba(255, 255, 255, 0.07)', border: '1px solid rgba(255, 255, 255, 0.1)', color: '#cbd5e1' }}>
            {descriptor.label}
          </span>
        </div>
      </div>

      {loadedPreview && !loadedPreview.exists && (
        <div role="status" style={{ padding: '10px 12px', borderRadius: '8px', background: 'rgba(239, 68, 68, 0.14)', border: '1px solid rgba(239, 68, 68, 0.35)', color: '#fecaca', fontSize: '12px' }}>
          Missing file: no longer found on disk. Showing indexed metadata only.
        </div>
      )}

      {loadedPreview?.isBinary && !isPdf && item.modality === 'text' && (
        <div role="status" className="hud-glass-card" style={{ padding: '10px 12px', color: '#cbd5e1', fontSize: '12px' }}>
          Binary file detected — raw bytes hidden safely.
        </div>
      )}

      {item.modality === 'image' && (
        <ImagePreview filePath={item.filePath} fileName={item.fileName} onOpenExternal={() => openTarget()} />
      )}

      {(item.modality === 'video' || item.modality === 'audio') && (
        <MediaPreview
          filePath={item.filePath}
          fileName={item.fileName}
          modality={item.modality}
          timestampOrPage={item.timestampOrPage}
          snippet={item.snippet}
          mediaActive={hudActive}
          embedReady={embedReady}
          onOpenExternal={() => openTarget()}
        />
      )}

      {isPdf && (
        <PdfPreview
          filePath={item.filePath}
          fileName={item.fileName}
          pageNum={pageNum}
          totalPages={totalPages}
          excerptText={loadedPreview?.excerptText || item.snippet}
          embedReady={embedReady}
          onPrevPage={() => setPdfPageState({ itemId: item.id, page: Math.max(1, effectivePage - 1) })}
          onNextPage={() => setPdfPageState({ itemId: item.id, page: effectivePage + 1 })}
          onOpenAtPage={() => openTarget(pageNum)}
        />
      )}

      {!isPdf && item.modality === 'text' && !loadedPreview?.isBinary && (
        <StructuredTextPreview fileName={item.fileName} query={query} snippet={item.snippet} loadedPreview={loadedPreview} />
      )}
    </div>
  );
};
