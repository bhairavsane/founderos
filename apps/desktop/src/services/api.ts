import {
  SearchResultItem,
  AssetItem,
  CitationItem,
  Modality,
  AskStreamEvent,
  IndexingProgress,
  SearchStreamEvent,
  BoundedPreviewResult,
} from '../types';
export {
  fetchModelStatus,
  setPreferredChatModel,
  fetchStartupStatus,
  listenToStartupStatus,
  listInstalledModels,
  listenToDownloadProgress,
  downloadModel,
  cancelDownload,
  importOfflineModel,
  deleteInstalledModel,
  type InstalledModelInfo,
  type DownloadProgress,
} from './modelApi';

let tauriInvoke: (<T>(cmd: string, args?: Record<string, unknown>) => Promise<T>) | null = null;

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function getInvoke() {
  if (!isTauri()) return null;
  if (tauriInvoke) return tauriInvoke;
  try {
    const tauri = await import('@tauri-apps/api/core');
    tauriInvoke = tauri.invoke;
    return tauriInvoke;
  } catch {
    return null;
  }
}

export async function searchNodra(queryText: string, modality: Modality | 'all'): Promise<SearchResultItem[]> {
  const invoke = await getInvoke();
  if (invoke) return invoke<SearchResultItem[]>('search', { queryText, modality });
  return [];
}

export async function searchStream(
  query: string,
  requestId: number,
  modality: Modality | 'all',
  onEvent: (event: SearchStreamEvent) => void
): Promise<void> {
  if (!isTauri()) {
    onEvent({ type: 'phase1', requestId, hits: [], elapsedMs: 0 });
    onEvent({ type: 'done', requestId });
    return;
  }
  const { invoke, Channel } = await import('@tauri-apps/api/core');
  const channel = new Channel<SearchStreamEvent>();
  channel.onmessage = (event) => onEvent(event);
  await invoke('search_stream', { query, requestId, modality, onEvent: channel });
}

export async function askNodra(question: string): Promise<{ answer: string; citations: CitationItem[] }> {
  const invoke = await getInvoke();
  if (invoke) return invoke<{ answer: string; citations: CitationItem[] }>('ask', { question });
  return {
    answer: 'No grounded documents indexed yet. Index your company folder in Knowledge Library to enable grounded answers.',
    citations: [],
  };
}

export async function fetchAssets(): Promise<AssetItem[]> {
  const invoke = await getInvoke();
  if (invoke) return invoke<AssetItem[]>('list_assets');
  return [];
}

export async function openSourceFile(filePath: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('open_source_file', { filePath });
  } else {
    alert(`[Nodra Desktop] Opening source file locally: ${filePath}`);
  }
}

export async function indexDirectory(dirPath: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) return invoke<string>('index_directory', { dirPath });
  throw new Error('Tauri desktop backend is not available.');
}

export async function pauseIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) await invoke('pause_indexing', { runId });
}

export async function resumeIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) await invoke('resume_indexing', { runId });
}

export async function cancelIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) await invoke('cancel_indexing', { runId });
}

export async function fetchIndexingProgress(): Promise<IndexingProgress | null> {
  const invoke = await getInvoke();
  if (invoke) return invoke<IndexingProgress | null>('get_indexing_progress');
  return null;
}

export async function listenToIndexingProgress(
  callback: (progress: IndexingProgress) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<IndexingProgress>('indexing-progress', (event) => callback(event.payload));
  } catch {
    return () => {};
  }
}

export async function askStream(
  requestId: string,
  question: string,
  onEvent: (event: AskStreamEvent) => void,
  modelName?: string | null,
  history?: [string, string][] | null
): Promise<void> {
  if (!isTauri()) {
    onEvent({ type: 'sources', chunks: [] });
    onEvent({ type: 'token', text: 'Tauri backend is not available.' });
    onEvent({ type: 'done', cancelled: false });
    return;
  }
  try {
    const { invoke, Channel } = await import('@tauri-apps/api/core');
    const channel = new Channel<AskStreamEvent>();
    channel.onmessage = (event) => onEvent(event);
    await invoke('ask_stream', {
      requestId,
      question,
      modelName: modelName ?? null,
      history: history && history.length > 0 ? history : null,
      onEvent: channel,
    });
  } catch (err: unknown) {
    onEvent({ type: 'error', code: 'INVOKE_ERROR', message: String(err) });
  }
}

export async function cancelAsk(requestId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) await invoke('cancel_ask', { requestId });
}

export interface HudShortcutStatus {
  registered: boolean;
  active_shortcut: string | null;
  status: 'active' | 'collision' | 'wayland_degraded';
  error: string | null;
  suggested_fallback: string | null;
}

export async function hideHud(): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) await invoke('hide_hud');
}

export async function toggleHud(): Promise<boolean> {
  const invoke = await getInvoke();
  if (invoke) return invoke<boolean>('toggle_hud');
  return false;
}

export async function getHudShortcutConfig(): Promise<HudShortcutStatus | null> {
  const invoke = await getInvoke();
  if (invoke) return invoke<HudShortcutStatus>('get_hud_shortcut_config');
  return null;
}

export async function registerHudShortcut(shortcut: string): Promise<HudShortcutStatus | null> {
  const invoke = await getInvoke();
  if (invoke) return invoke<HudShortcutStatus>('register_hud_shortcut', { shortcut });
  return null;
}

export async function revealInFolder(filePath: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('reveal_in_folder', { filePath });
    return;
  }
  throw new Error('Desktop backend is not available to reveal folders.');
}

export async function readBoundedPreview(params: {
  filePath: string;
  assetId?: string;
  query?: string;
  snippet?: string;
  page?: number;
}): Promise<BoundedPreviewResult> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<BoundedPreviewResult>('read_bounded_preview', params);
  }
  return {
    exists: true,
    isBinary: false,
    isPdf: params.filePath.toLowerCase().endsWith('.pdf'),
    totalLines: 0,
    startLine: 1,
    truncated: false,
    page: params.page ?? null,
    excerptText: params.snippet ?? null,
    lines: [],
  };
}
