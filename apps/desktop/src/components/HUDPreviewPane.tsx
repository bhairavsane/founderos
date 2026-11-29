import React, { useEffect, useRef, useState } from 'react';
import { BoundedPreviewResult, SearchResultItem } from '../types.ts';
import { openSourceFile, readBoundedPreview } from '../services/api';
import { FileTypeBadge, getFileTypeMeta } from './ui/FileTypeBadge';
import { PdfPreview } from './preview/PdfPreview';
import { ImagePreview } from './preview/ImagePreview';
import { MediaPreview } from './preview/MediaPreview';
import { StructuredTextPreview } from './preview/StructuredTextPreview';
import { cleanRowSnippet, formatShortParent } from './HUDResultRow';

export const PREVIEW_SETTLE_DEBOUNCE_MS = 135;
export type PreviewKind = 'pdf' | 'image' | 'video' | 'audio' | 'text' | 'icon';

const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg']);
const VIDEO_EXTS = new Set(['mp4', 'mov', 'webm', 'mkv']);
const AUDIO_EXTS = new Set(['mp3', 'wav', 'm4a', 'flac']);
const TEXT_EXTS = new Set([
  'ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'rs', 'py', 'go', 'java', 'c', 'cpp', 'h', 'hpp',
  'cs', 'rb', 'php', 'swift', 'kt', 'sql', 'sh', 'bash', 'ps1', 'toml', 'yaml', 'yml',
  'json', 'md', 'mdx', 'markdown', 'txt', 'log', 'csv', 'tsv', 'env', 'ini', 'cfg', 'xml',
  'html', 'css', 'scss',
]);

export function resolvePreviewKind(fileName: string): PreviewKind {
  const ext = fileName.split('.').pop()?.toLowerCase() ?? '';
  if (ext === 'pdf') return 'pdf';
  if (IMAGE_EXTS.has(ext)) return 'image';
  if (VIDEO_EXTS.has(ext)) return 'video';
  if (AUDIO_EXTS.has(ext)) return 'audio';
  if (TEXT_EXTS.has(ext)) return 'text';
  return 'icon';
}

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
  const n = m ? Number(m[1]) : NaN;
  return Number.isFinite(n) && n >= 1 ? n : null;
}

export function isPdfHit(item: SearchResultItem): boolean {
  return resolvePreviewKind(item.fileName) === 'pdf';
}

export function shouldCommitPreviewLoad(loadKey: string, currentKey: string | null): boolean {
  return Boolean(currentKey && loadKey === currentKey);
}

export function isHeavyEmbedSettled(activeKey: string | null, settledKey: string | null): boolean {
  return Boolean(activeKey && settledKey && activeKey === settledKey);
}

const paneBaseStyle: React.CSSProperties = {
  flex: 1, minHeight: 0, borderLeft: '1px solid rgba(255, 255, 255, 0.1)',
  background: 'rgba(0, 0, 0, 0.18)', padding: '12px', display: 'flex', flexDirection: 'column',
};

export const HUDPreviewPane: React.FC<HUDPreviewPaneProps> = ({
  item, query = '', previewOverride = null, onOpenAtPage, previewLoader = readBoundedPreview,
}) => {
  const [loadedState, setLoadedState] = useState<{ key: string; data: BoundedPreviewResult } | null>(null);
  const [pdfPageState, setPdfPageState] = useState<{ itemId: string; page: number } | null>(null);
  const [settledKey, setSettledKey] = useState<string | null>(null);
  const [hudActive, setHudActive] = useState(true);
  const activeKeyRef = useRef<string | null>(null);

  const previewKind = item ? resolvePreviewKind(item.fileName) : 'icon';
  const effectivePage = item
    ? (pdfPageState?.itemId === item.id ? pdfPageState.page : (parsePageBadge(item.timestampOrPage) ?? 1))
    : 1;
  const activeKey = item ? `${item.id}:${previewKind === 'pdf' ? effectivePage : 'file'}` : null;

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
    if (previewOverride || !item || !activeKey || (previewKind !== 'pdf' && previewKind !== 'text')) {
      activeKeyRef.current = null;
      return;
    }
    const key = activeKey;
    activeKeyRef.current = key;
    let cancelled = false;
    void previewLoader({ filePath: item.filePath, assetId: item.assetId, query, snippet: item.snippet, page: effectivePage })
      .then((res) => { if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) setLoadedState({ key, data: res }); })
      .catch(() => { if (!cancelled && shouldCommitPreviewLoad(key, activeKeyRef.current)) setLoadedState(null); });
    return () => { cancelled = true; };
  }, [activeKey, previewKind, item?.id, item?.filePath, query, previewOverride, previewLoader]);

  if (!item) {
    return (
      <div style={{ ...paneBaseStyle, alignItems: 'center', justifyContent: 'center', color: '#94a3b8', fontSize: '12.5px' }}>
        Select an item to preview
      </div>
    );
  }

  const openTarget = (page?: number) => {
    if (onOpenAtPage) onOpenAtPage(item.filePath, page);
    else void openSourceFile(item.filePath);
  };

  const loadedPreview = previewOverride ?? (loadedState?.key === activeKey ? loadedState.data : null);
  const pageNum = loadedPreview?.page ?? effectivePage;
  const totalPages = loadedPreview?.totalPages ?? null;
  const duplicateCount = item.duplicateCount ?? 1;
  const embedReady = isHeavyEmbedSettled(activeKey, settledKey);

  if (previewKind === 'pdf') {
    return (
      <div style={paneBaseStyle}>
        <PdfPreview
          filePath={item.filePath} fileName={item.fileName} pageNum={pageNum} totalPages={totalPages}
          duplicateCount={duplicateCount} embedReady={embedReady}
          onPrevPage={() => setPdfPageState({ itemId: item.id, page: Math.max(1, effectivePage - 1) })}
          onNextPage={() => setPdfPageState({ itemId: item.id, page: effectivePage + 1 })}
          onOpenExternal={() => openTarget(pageNum)}
        />
      </div>
    );
  }

  const cleanedSnippet = cleanRowSnippet(item.snippet);
  const parentDir = formatShortParent(item.filePath);

  if (previewKind === 'icon') {
    const meta = getFileTypeMeta(item.fileName, '', 36);
    return (
      <div style={{ ...paneBaseStyle, alignItems: 'center', justifyContent: 'center', gap: '12px' }}>
        <div
          role="button" tabIndex={0} className="hud-icon-tile"
          aria-label={`Open ${item.fileName}`} title={`Open ${item.fileName}`}
          onClick={() => openTarget()}
          onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openTarget(); } }}
          style={{
            width: '68px', height: '68px', borderRadius: '16px', display: 'flex', alignItems: 'center', justifyContent: 'center',
            background: meta.tint, color: meta.color, border: '1px solid rgba(255, 255, 255, 0.14)', cursor: 'pointer',
          }}
        >
          {meta.icon}
        </div>
        {cleanedSnippet && (
          <div style={{ maxWidth: '320px', fontSize: '12px', color: '#cbd5e1', textAlign: 'center', lineHeight: 1.5 }}>
            {cleanedSnippet}
          </div>
        )}
      </div>
    );
  }

  return (
    <div style={{ ...paneBaseStyle, gap: '10px', overflowY: 'auto' }}>
      <div style={{ height: '32px', flexShrink: 0, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '10px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', minWidth: 0 }}>
          <button type="button" className="hud-preview-icon-btn" onClick={() => openTarget()} title="Open file" aria-label={`Open ${item.fileName}`}>
            <FileTypeBadge fileName={item.fileName} showLabel={false} iconSize={16} />
          </button>
          <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
            <span style={{ fontSize: '13px', fontWeight: 600, color: '#f8fafc', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {item.fileName}
            </span>
            {parentDir && (
              <span style={{ fontSize: '10.5px', color: '#94a3b8', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {parentDir}
              </span>
            )}
          </div>
          {duplicateCount > 1 && <span style={{ fontSize: '10px', color: '#94a3b8', flexShrink: 0 }}>+{duplicateCount - 1}</span>}
        </div>
        <button
          type="button" onClick={() => openTarget()}
          style={{ height: '28px', padding: '0 12px', borderRadius: '7px', background: '#2563eb', color: '#ffffff', border: '1px solid rgba(147, 197, 253, 0.35)', fontSize: '11.5px', fontWeight: 600, cursor: 'pointer', flexShrink: 0 }}
        >
          Open
        </button>
      </div>
      {previewKind === 'text' && (
        <StructuredTextPreview
          fileName={item.fileName}
          query={query}
          snippet={cleanedSnippet || item.snippet}
          loadedPreview={loadedPreview}
        />
      )}
      {previewKind === 'image' && <ImagePreview filePath={item.filePath} fileName={item.fileName} onOpenExternal={() => openTarget()} />}
      {(previewKind === 'video' || previewKind === 'audio') && (
        <MediaPreview
          filePath={item.filePath} fileName={item.fileName} modality={previewKind}
          timestampOrPage={item.timestampOrPage} mediaActive={hudActive} embedReady={embedReady} onOpenExternal={() => openTarget()}
        />
      )}
    </div>
  );
};
