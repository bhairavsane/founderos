import { SearchResultItem, AssetItem, ModelConfigState, CitationItem, Modality } from '../types';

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
    ollamaConnected: true,
    embeddingModel: 'embeddinggemma-2:740m',
    dimension: 768,
    chatModel: 'llama3.2-vision:11b',
    isChatMultimodal: true,
    storageBudgetGb: 10.0,
    storageUsedGb: 1.45,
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

export async function indexDirectory(dirPath: string): Promise<number> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<number>('index_directory', { dirPath });
  }
  return 42;
}

export interface InstalledModelInfo {
  name: string;
  filename: string;
  installed: boolean;
  sizeBytes: number;
  engineVersion: string;
}

const mockModels: InstalledModelInfo[] = [
  {
    name: 'embeddinggemma-2-740m-q8_0',
    filename: 'embeddinggemma-2-740m-q8_0.gguf',
    installed: true,
    sizeBytes: 812445120,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'mmproj-embeddinggemma-2-740m-f16',
    filename: 'mmproj-embeddinggemma-2-740m-f16.gguf',
    installed: true,
    sizeBytes: 345221888,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'llama-3.2-3b-instruct-q4_k_m',
    filename: 'llama-3.2-3b-instruct-q4_k_m.gguf',
    installed: false,
    sizeBytes: 2020112000,
    engineVersion: 'llama.cpp-b3800',
  },
  {
    name: 'smollm2-1.7b-instruct-q4_k_m',
    filename: 'smollm2-1.7b-instruct-q4_k_m.gguf',
    installed: false,
    sizeBytes: 980440000,
    engineVersion: 'llama.cpp-b3800',
  },
];

export async function listInstalledModels(): Promise<InstalledModelInfo[]> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<InstalledModelInfo[]>('list_installed_models');
  }
  return [...mockModels];
}

export async function downloadModel(modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<string>('download_model', { modelName });
  }
  await new Promise((r) => setTimeout(r, 600));
  const m = mockModels.find((item) => item.name === modelName || item.filename === modelName);
  if (m) m.installed = true;
  return `.founderos/models/${modelName}`;
}

export async function importOfflineModel(sourcePath: string, modelName: string): Promise<string> {
  const invoke = await getInvoke();
  if (invoke) {
    return invoke<string>('import_model', { sourcePath, modelName });
  }
  const m = mockModels.find((item) => item.name === modelName || item.filename === modelName);
  if (m) m.installed = true;
  return `.founderos/models/${modelName}`;
}

