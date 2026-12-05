export type MeetingPlatform = 'zoom' | 'google_meet' | 'ms_teams' | 'other';
export type MeetingStatus = 'recording' | 'processing' | 'completed' | 'failed';
export type SpeakerChannel = 'you' | 'them';
export type DetectorPhase = 'idle' | 'candidate' | 'pre_roll_prompt' | 'recording' | 'paused' | 'finalizing' | 'cooldown';
export type CommitmentDirection = 'outbound_by_me' | 'inbound_to_me';
export type CommitmentStatus = 'open' | 'fulfilled' | 'drifted' | 'dismissed';
export type QuestionStatus = 'open' | 'addressed' | 'unresolved_check';

export interface SubtextAdvisory {
  advisoryTag: string;
  recommendation: string;
  turnLatencyMs?: number | null;
  rmsEnergyRatio?: number | null;
  hedgePhrases: string[];
}

export interface ContradictionAlert {
  spokenClaim: string;
  evidenceFile: string;
  evidenceExcerpt: string;
  assetId: string;
  chunkId: string;
  timestampOrPage?: string | null;
  note: string;
}

export interface CurveballRecallCard {
  questionText: string;
  answerExcerpt: string;
  sourceFile: string;
  assetId: string;
  timestampOrPage?: string | null;
  score: number;
}

export interface TrackedQuestion {
  id: string;
  askedAtSec: number;
  questionText: string;
  status: QuestionStatus;
}

export interface ActionProofBundle {
  id: string;
  meetingId: string;
  direction: CommitmentDirection;
  ownerLabel: string;
  actionText: string;
  dueHint?: string | null;
  status: CommitmentStatus;
  slipCount: number;
  attachedAssetIds: string[];
  attachedFileNames: string[];
  stagedDraft: string;
  evidenceStartSec: number;
  evidenceEndSec: number;
  advisory?: SubtextAdvisory | null;
  createdAt: number;
}

export interface MeetingSegment {
  id: string;
  meetingId: string;
  chunkId: string;
  speakerChannel: SpeakerChannel;
  speakerLabel: string;
  startSec: number;
  endSec: number;
  transcript: string;
  turnLatencyMs?: number | null;
  rmsEnergyRatio?: number | null;
  advisory?: SubtextAdvisory | null;
  keyframePath?: string | null;
}

export interface MeetingSummaryRow {
  id: string;
  assetId: string;
  title: string;
  platform: MeetingPlatform;
  startedAt: number;
  endedAt?: number | null;
  status: MeetingStatus;
  commitmentCount: number;
  contradictionCount: number;
}

export interface MeetingDossier {
  id: string;
  assetId: string;
  title: string;
  platform: MeetingPlatform;
  startedAt: number;
  endedAt?: number | null;
  status: MeetingStatus;
  privateDossierMd?: string | null;
  externalRecapMd?: string | null;
  segments: MeetingSegment[];
  contradictions: ContradictionAlert[];
  commitments: ActionProofBundle[];
  unresolvedQuestions: TrackedQuestion[];
}

export interface BrainLoadFlashcard {
  previousSealedNote?: string | null;
  lastMeetingTitle?: string | null;
  lastOutcome?: string | null;
  openByMe: number;
  openToMe: number;
  driftedCount: number;
  topDriftedItems: string[];
}

export type SttEngineKind = 'parakeet_tdt06b_v3' | 'moonshine_base_en' | 'whisper_large_v3_turbo' | 'unavailable';

export interface SttStatusPayload {
  activeEngine: SttEngineKind;
  parakeetWeightsInstalled: boolean;
  moonshineWeightsInstalled: boolean;
  whisperWeightsInstalled: boolean;
  parakeetBinaryFound: boolean;
  whisperBinaryFound: boolean;
  reason?: string | null;
}

export interface DetectorSnapshot {
  phase: DetectorPhase;
  platform?: MeetingPlatform | null;
  title?: string | null;
  preRollSecs: number;
  brainLoad?: BrainLoadFlashcard | null;
  activeMeetingId?: string | null;
  elapsedSecs: number;
  monologueNudge?: string | null;
  liveRecall?: CurveballRecallCard | null;
  liveContradictions: ContradictionAlert[];
  wrapupRescue: TrackedQuestion[];
  stealthEnabled: boolean;
  sttWarning?: string | null;
}
