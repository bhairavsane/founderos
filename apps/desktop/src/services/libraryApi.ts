import { AssetItem, CleanupStatusPayload } from '../types';

let tauriInvoke: (<T>(cmd: string, args?: Record<string, unknown>) => Promise<T>) | null = null;

function isTauri(): boolean {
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

export interface FolderSourceInfo {
  path: string;
  name: string;
  file_count: number;
  total_size_bytes: number;
  last_indexed: string;
}

export interface ProjectorInfo {
  file_name: string;
  is_installed: boolean;
  file_size_bytes?: number;
  expected_path: string;
}

export interface AssetPageResponse {
  items: AssetItem[];
  total: number;
}

export interface LibrarySummaryResponse {
  totalAssets: number;
  docsCount: number;
  mediaCount: number;
  attentionCount: number;
  bloatCount: number;
  folders: FolderSourceInfo[];
}

export interface CleanupReportResponse {
  removedDuplicates: number;
  removedBloat: number;
  removedCorruptChunks: number;
}

export async function pickFolder(): Promise<string | null> {
  const invoke = await getInvoke();
  if (invoke) {
    try {
      return await invoke<string | null>('pick_folder');
    } catch {
      return null;
    }
  }
  if (typeof window !== 'undefined' && 'showDirectoryPicker' in window) {
    try {
      const handle = await (window as unknown as { showDirectoryPicker: () => Promise<{ name: string }> }).showDirectoryPicker();
      return handle.name;
    } catch {
      return null;
    }
  }
  return null;
}

export async function pickModelFile(): Promise<string | null> {
  const invoke = await getInvoke();
  if (!invoke) return null;
  try {
    return await invoke<string | null>('pick_model_file');
  } catch {
    return null;
  }
}

export async function fetchAssetsPage(
  offset: number,
  limit: number,
  search?: string,
  category?: string,
  folderPrefix?: string | null
): Promise<AssetPageResponse> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<AssetPageResponse>('list_assets_page', {
      offset,
      limit,
      search: search || null,
      category: category && category !== 'all' ? category : null,
      folderPrefix: folderPrefix || null,
    });
  }
  return { items: [], total: 0 };
}

export async function fetchLibrarySummary(): Promise<LibrarySummaryResponse | null> {
  const invoke = await getInvoke();
  if (!invoke) return null;
  try {
    return await invoke<LibrarySummaryResponse>('get_library_summary');
  } catch {
    return null;
  }
}

export async function fetchAttentionAssets(): Promise<AssetItem[]> {
  const invoke = await getInvoke();
  if (!invoke) return [];
  try {
    return await invoke<AssetItem[]>('get_attention_assets');
  } catch {
    return [];
  }
}

export async function cleanIndexBloat(): Promise<CleanupReportResponse | null> {
  const invoke = await getInvoke();
  if (!invoke) return null;
  return invoke<CleanupReportResponse>('clean_index_bloat');
}

export async function fetchFolderSources(): Promise<FolderSourceInfo[]> {
  const invoke = await getInvoke();
  if (invoke) {
    try {
      return await invoke<FolderSourceInfo[]>('get_folder_sources');
    } catch {
      return [];
    }
  }
  return [];
}

export async function fetchProjectorStatus(): Promise<ProjectorInfo> {
  const invoke = await getInvoke();
  if (invoke) {
    try {
      return await invoke<ProjectorInfo>('get_projector_status');
    } catch {
      // Fallback
    }
  }
  return {
    file_name: 'mmproj-embeddinggemma-2-q8_0.gguf',
    is_installed: false,
    expected_path: 'models/mmproj-embeddinggemma-2-q8_0.gguf',
  };
}

export async function fetchCleanupStatus(): Promise<CleanupStatusPayload> {
  const invoke = await getInvoke();
  if (!invoke) return { isCleaning: false, message: null };
  try {
    return await invoke<CleanupStatusPayload>('get_cleanup_status');
  } catch {
    return { isCleaning: false, message: null };
  }
}

export async function listenToCleanupStatus(
  onUpdate: (status: CleanupStatusPayload) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    const unlisten = await listen<CleanupStatusPayload>('library-cleanup-status', (ev) => {
      onUpdate(ev.payload);
    });
    return unlisten;
  } catch {
    return () => {};
  }
}

export async function logFrontendEvent(
  level: 'INFO' | 'WARN' | 'ERROR',
  component: string,
  message: string
): Promise<void> {
  const invoke = await getInvoke();
  if (!invoke) return;
  try {
    await invoke<void>('log_frontend_event', { level, component, message });
  } catch {
    // Never cascade logging failures
  }
}

export async function fetchRecentLogs(maxLines = 80): Promise<string[]> {
  const invoke = await getInvoke();
  if (!invoke) return [];
  try {
    return await invoke<string[]>('get_recent_logs', { maxLines });
  } catch {
    return [];
  }
}

export async function openLogsFolder(): Promise<void> {
  const invoke = await getInvoke();
  if (!invoke) return;
  await invoke<void>('open_logs_folder');
}
