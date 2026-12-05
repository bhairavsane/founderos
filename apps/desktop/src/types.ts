export type NavTab = 'home' | 'search' | 'ask' | 'meetings' | 'library' | 'models';

export type Modality = 'text' | 'image' | 'audio' | 'video';

export type MatchType = 'vector_semantic' | 'lexical_fts' | 'hybrid_fused';

export type CitationType = 'native' | 'derived';

export interface SearchResultItem {
  id: string;
  assetId: string;
  fileName: string;
  filePath: string;
  modality: Modality;
  snippet: string;
  timestampOrPage?: string;
  score: number;
  matchType: MatchType;
  duplicateCount?: number;
}

export interface CitationItem {
  fileName: string;
  filePath: string;
  citationType: CitationType;
  evidence: string;
  timestampOrPage?: string;
}

export interface AssetItem {
  id: string;
  fileName: string;
  filePath: string;
  mimeType: string;
  fileSize: number;
  status: 'indexed' | 'processing' | 'failed' | 'pending';
  indexedAt: string;
}

export interface ModelConfigState {
  ollamaConnected: boolean;
  embeddingModel: string;
  dimension: number;
  chatModel: string;
  availableChatModels: string[];
  isChatMultimodal: boolean;
  storageBudgetGb: number;
  storageUsedGb: number;
}

export interface StartupStatus {
  vectorsLoaded: boolean;
  vectorCount: number;
  engineReady: boolean;
  engineChecked?: boolean;
  ollamaOnline: boolean;
  activeChatModel?: string | null;
  activeEmbedModel?: string | null;
}

export interface FileRef {
  name: string;
  path: string;
}

export interface FileIssue {
  fileName: string;
  filePath: string;
  reason: string;
}

export type RunState = 'running' | 'paused' | 'completed' | 'cancelled' | 'failed';
export type IndexingStage = 'scanning' | 'parsing' | 'embedding' | 'storing';

export interface IndexingProgress {
  runId: string;
  state: RunState;
  stage: IndexingStage;
  currentFile?: FileRef;
  modality?: Modality;
  filesDone: number;
  filesTotal?: number;
  bytesDone: number;
  bytesTotal?: number;
  skipped: number;
  failed: number;
  issues?: FileIssue[];
  etaSeconds?: number;
  rssMb: number;
}

export interface SourceChunk {
  chunkId: string;
  assetId: string;
  filePath: string;
  displayName: string;
  modality: Modality;
  pageNumber?: number;
  timestampStart?: number;
  timestampEnd?: number;
  excerpt: string;
  score: number;
}

export type AskStreamEvent =
  | { type: 'sources'; chunks: SourceChunk[] }
  | { type: 'status'; model: string; usedFallback: boolean; warning?: string | null }
  | { type: 'flash'; summary: string; facts: string[] }
  | { type: 'token'; text: string }
  | { type: 'done'; cancelled: boolean }
  | { type: 'error'; code: string; message: string };

export interface CleanupStatusPayload {
  isCleaning: boolean;
  message?: string | null;
}

export type SearchPhase = 'idle' | 'searching' | 'phase1' | 'complete';

export type SearchStreamEvent =
  | { type: 'phase1'; requestId: number; hits: SearchResultItem[]; elapsedMs: number }
  | { type: 'phase2'; requestId: number; hits: SearchResultItem[]; elapsedMs: number }
  | { type: 'semanticUnavailable'; requestId: number; reason: string }
  | { type: 'done'; requestId: number };

export interface BoundedPreviewLine {
  lineNumber: number;
  text: string;
  isMatch: boolean;
}

export interface BoundedPreviewResult {
  exists: boolean;
  isBinary: boolean;
  isPdf: boolean;
  totalLines: number;
  startLine: number;
  matchLine?: number | null;
  truncated: boolean;
  page?: number | null;
  totalPages?: number | null;
  excerptText?: string | null;
  lines: BoundedPreviewLine[];
  error?: string | null;
}

export type ClipboardStatus = 'active' | 'paused' | 'waylandDegraded' | 'unavailable';

export interface ClipboardStatusPayload {
  status: ClipboardStatus;
  paused: boolean;
  retentionDays: number;
  reason?: string | null;
}

export interface ClipboardItem {
  id: string;
  kind: 'text' | 'link' | 'image' | string;
  content: string;
  sourceApp?: string | null;
  sourceDomain?: string | null;
  embedStatus: string;
  createdAt: number;
  updatedAt: number;
  expiresAt: number;
}

export type ClipboardSearchEvent =
  | { type: 'phase1'; requestId: number; items: ClipboardItem[] }
  | { type: 'phase2'; requestId: number; items: ClipboardItem[] }
  | { type: 'done'; requestId: number };
