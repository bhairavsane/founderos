import { ModelConfigState } from '../types';

export interface ProjectorStatus {
  fileName: string;
  isInstalled: boolean;
  fileSizeBytes?: number;
  expectedPath: string;
}

export const connectedModelConfig: ModelConfigState = {
  ollamaConnected: true,
  embeddingModel: 'embeddinggemma-2-740m-q8_0',
  dimension: 768,
  chatModel: 'llama-3.2-3b-instruct-q4_k_m',
  availableChatModels: ['qwen2.5-coder:3b', 'founderos-chat'],
  isChatMultimodal: false,
  storageBudgetGb: 10,
  storageUsedGb: 2.32,
};

export const disconnectedModelConfig: ModelConfigState = {
  ollamaConnected: false,
  embeddingModel: 'embeddinggemma-2-740m-q8_0',
  dimension: 768,
  chatModel: 'llama-3.2-3b-instruct-q4_k_m',
  availableChatModels: [],
  isChatMultimodal: false,
  storageBudgetGb: 10,
  storageUsedGb: 0,
};

export const missingProjectorStatus: ProjectorStatus = {
  fileName: 'mmproj-embeddinggemma-2-q8_0.gguf',
  isInstalled: false,
  fileSizeBytes: 554821056,
  expectedPath: 'models/mmproj-embeddinggemma-2-q8_0.gguf',
};

export const installedProjectorStatus: ProjectorStatus = {
  fileName: 'mmproj-embeddinggemma-2-q8_0.gguf',
  isInstalled: true,
  fileSizeBytes: 554821056,
  expectedPath: 'models/mmproj-embeddinggemma-2-q8_0.gguf',
};
