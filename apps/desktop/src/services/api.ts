import { SearchResultItem, AssetItem, ModelConfigState, CitationItem, Modality, AskStreamEvent } from '../types';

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

export async function searchFounderOS(queryText: string, modality: Modality | 'all'): Promise<SearchResultItem[]> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<SearchResultItem[]>('search', { queryText, modality });
  }
  return [];
}

export async function askFounderOS(question: string): Promise<{ answer: string; citations: CitationItem[] }> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<{ answer: string; citations: CitationItem[] }>('ask', { question });
  }
  return {
    answer: 'No grounded documents indexed yet. Index your company folder in Knowledge Library to enable grounded answers.',
    citations: [],
  };
}

export async function fetchAssets(): Promise<AssetItem[]> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<AssetItem[]>('list_assets');
  }
  return [];
}

export async function fetchModelStatus(): Promise<ModelConfigState> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<ModelConfigState>('get_model_status');
  }

  return {
    ollamaConnected: false,
    embeddingModel: 'embeddinggemma-2:740m',
    dimension: 768,
    chatModel: 'llama-3.2-3b-instruct',
    isChatMultimodal: false,
    storageBudgetGb: 10.0,
    storageUsedGb: 0.0,
  };
}

export async function openSourceFile(filePath: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('open_source_file', { filePath });
  } else {
    alert(`[FounderOS Desktop] Opening source file locally: ${filePath}`);
  }
}

export async function indexDirectory(dirPath: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<string>('index_directory', { dirPath });
  }
  throw new Error('Tauri desktop backend is not available.');
}

export async function pauseIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('pause_indexing', { runId });
  }
}

export async function resumeIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('resume_indexing', { runId });
  }
}

export async function cancelIndexing(runId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('cancel_indexing', { runId });
  }
}

export interface InstalledModelInfo {
  name: string;
  filename: string;
  installed: boolean;
  sizeBytes: number;
  engineVersion: string;
}

export interface DownloadProgress {
  modelName: string;
  downloadedBytes: number;
  totalBytes: number;
  percentage: number;
  speedMbps: number;
  status: string;
}

const fallbackModels: InstalledModelInfo[] = [
  {
    name: 'embeddinggemma-2-740m-q8_0',
    filename: 'embeddinggemma-2-q8_0.gguf',
    installed: false,
    sizeBytes: 309855456,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'mmproj-embeddinggemma-2-740m-f16',
    filename: 'mmproj-embeddinggemma-2-q8_0.gguf',
    installed: false,
    sizeBytes: 554821056,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'llama-3.2-3b-instruct-q4_k_m',
    filename: 'llama-3.2-3b-instruct-q4_k_m.gguf',
    installed: false,
    sizeBytes: 2019377696,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'smollm2-1.7b-instruct-q4_k_m',
    filename: 'smollm2-1.7b-instruct-q4_k_m.gguf',
    installed: false,
    sizeBytes: 1055609536,
    engineVersion: 'llama.cpp-b3800',
  },
];

export async function listInstalledModels(): Promise<InstalledModelInfo[]> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<InstalledModelInfo[]>('list_installed_models');
  }
  return [...fallbackModels];
}

export async function listenToDownloadProgress(
  callback: (progress: DownloadProgress) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<DownloadProgress>('model-download-progress', (event) => {
      callback(event.payload);
    });
  } catch {
    return () => {};
  }
}

export async function listenToIndexingProgress(
  callback: (progress: import('../types').IndexingProgress) => void
): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<import('../types').IndexingProgress>('indexing-progress', (event) => {
      callback(event.payload);
    });
  } catch {
    return () => {};
  }
}

export async function downloadModel(modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<string>('download_model', { modelName });
  }
  throw new Error('Tauri backend is not available. Please run inside the FounderOS desktop app.');
}

export async function cancelDownload(modelName: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<void>('cancel_download', { modelName });
  }
}

export async function importOfflineModel(sourcePath: string, modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<string>('import_model', { sourcePath, modelName });
  }
  throw new Error('Tauri backend is not available.');
}

export async function askStream(
  requestId: string,
  question: string,
  onEvent: (event: AskStreamEvent) => void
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
    await invoke('ask_stream', { requestId, question, onEvent: channel });
  } catch (err: unknown) {
    onEvent({ type: 'error', code: 'INVOKE_ERROR', message: String(err) });
  }
}

export async function cancelAsk(requestId: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('cancel_ask', { requestId });
  }
}

export async function hideHud(): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('hide_hud');
  }
}

