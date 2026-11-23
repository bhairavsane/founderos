import { ModelConfigState } from '../types';

export interface ProjectorStatus {
  fileName: string;
  isInstalled: boolean;
  fileSizeBytes?: number;
  expectedPath: string;
}

export const connectedModelConfig: ModelConfigState = {
  ollamaConnected: true,
  embeddingModel: 'embeddinggemma:latest',
  dimension: 768,
  chatModel: 'gemma2:9b',
  isChatMultimodal: false,
  storageBudgetGb: 10,
  storageUsedGb: 1.42,
};

export const disconnectedModelConfig: ModelConfigState = {
  ollamaConnected: false,
  embeddingModel: 'embeddinggemma:latest',
  dimension: 768,
  chatModel: 'gemma2:9b',
  isChatMultimodal: false,
  storageBudgetGb: 10,
  storageUsedGb: 0,
};

export const missingProjectorStatus: ProjectorStatus = {
  fileName: 'mmproj-embeddinggemma-2-q8_0.gguf',
  isInstalled: false,
  expectedPath: 'models/projectors/mmproj-embeddinggemma-2-q8_0.gguf',
};

export const installedProjectorStatus: ProjectorStatus = {
  fileName: 'mmproj-embeddinggemma-2-q8_0.gguf',
  isInstalled: true,
  fileSizeBytes: 589200000,
  expectedPath: 'models/projectors/mmproj-embeddinggemma-2-q8_0.gguf',
};
