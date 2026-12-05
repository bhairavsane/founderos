import { ModelConfigState, StartupStatus } from '../types';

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
  { name: 'embeddinggemma-2-740m-q8_0', filename: 'embeddinggemma-2-q8_0.gguf', installed: false, sizeBytes: 309855456, engineVersion: 'llama.cpp-b12973' },
  { name: 'mmproj-embeddinggemma-2-740m-f16', filename: 'mmproj-embeddinggemma-2-q8_0.gguf', installed: false, sizeBytes: 554821056, engineVersion: 'llama.cpp-b12973' },
  { name: 'llama-3.2-3b-instruct-q4_k_m', filename: 'llama-3.2-3b-instruct-q4_k_m.gguf', installed: false, sizeBytes: 2019377696, engineVersion: 'llama.cpp-b12973' },
  { name: 'smollm2-1.7b-instruct-q4_k_m', filename: 'smollm2-1.7b-instruct-q4_k_m.gguf', installed: false, sizeBytes: 1055609536, engineVersion: 'llama.cpp-b12973' },
];

export async function fetchModelStatus(): Promise<ModelConfigState> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<ModelConfigState>('get_model_status');
  }
  return {
    ollamaConnected: false,
    embeddingModel: 'embeddinggemma-2:740m',
    dimension: 768,
    chatModel: 'qwen2.5-coder:3b',
    availableChatModels: [],
    isChatMultimodal: false,
    storageBudgetGb: 10.0,
    storageUsedGb: 0.0,
  };
}

export async function setPreferredChatModel(modelName: string | null): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke('set_preferred_chat_model', { modelName });
  }
}

export async function fetchStartupStatus(): Promise<StartupStatus> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<StartupStatus>('get_startup_status');
  }
  return { vectorsLoaded: true, vectorCount: 0, engineReady: false, engineChecked: true, ollamaOnline: false };
}

export async function listenToStartupStatus(callback: (status: StartupStatus) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<StartupStatus>('app-startup-status', (event) => callback(event.payload));
  } catch {
    return () => {};
  }
}

export async function listInstalledModels(): Promise<InstalledModelInfo[]> {
  const invoke = await getInvoke();
  if (invoke) return invoke<InstalledModelInfo[]>('list_installed_models');
  return [...fallbackModels];
}

export async function listenToDownloadProgress(callback: (progress: DownloadProgress) => void): Promise<() => void> {
  if (!isTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<DownloadProgress>('model-download-progress', (event) => callback(event.payload));
  } catch {
    return () => {};
  }
}

export async function downloadModel(modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) return invoke<string>('download_model', { modelName });
  throw new Error('Tauri backend is not available. Please run inside the Nodra desktop app.');
}

export async function cancelDownload(modelName: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) return invoke<void>('cancel_download', { modelName });
}

export async function importOfflineModel(sourcePath: string, modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) return invoke<string>('import_model', { sourcePath, modelName });
  throw new Error('Tauri backend is not available.');
}

export async function deleteInstalledModel(modelName: string): Promise<void> {
  const invoke = await getInvoke();
  if (invoke) {
    await invoke<void>('delete_model', { modelName });
    return;
  }
  throw new Error('Tauri backend is not available.');
}
