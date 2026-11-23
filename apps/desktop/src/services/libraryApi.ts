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

export async function pickFolder(): Promise<string | null> {
  const invoke = await getInvoke();
  if (invoke) {
    try {
      const res = await invoke<string | null>('pick_folder');
      return res;
    } catch {
      // Fallback
    }
  }

  // Web API fallback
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
