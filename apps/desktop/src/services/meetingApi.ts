import {
  ActionProofBundle,
  CommitmentStatus,
  DetectorSnapshot,
  MeetingDossier,
  MeetingPlatform,
  MeetingSummaryRow,
  SpeakerChannel,
  SttStatusPayload,
} from '../types/meeting';

function hasTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function invokeMeeting<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!hasTauri()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export const IDLE_DETECTOR_SNAPSHOT: DetectorSnapshot = {
  phase: 'idle',
  platform: null,
  title: null,
  preRollSecs: 0,
  brainLoad: null,
  activeMeetingId: null,
  elapsedSecs: 0,
  monologueNudge: null,
  liveRecall: null,
  liveContradictions: [],
  wrapupRescue: [],
  stealthEnabled: true,
  sttWarning: null,
};

export async function getMeetingDetectorStatus(): Promise<DetectorSnapshot> {
  return (await invokeMeeting<DetectorSnapshot>('get_meeting_detector_status')) ?? IDLE_DETECTOR_SNAPSHOT;
}

export async function startMeetingRecording(
  platform?: MeetingPlatform,
  title?: string
): Promise<DetectorSnapshot | null> {
  return invokeMeeting<DetectorSnapshot>('start_meeting_recording', {
    platform: platform ?? null,
    title: title ?? null,
  });
}

export async function dismissMeetingPrompt(): Promise<DetectorSnapshot | null> {
  return invokeMeeting<DetectorSnapshot>('dismiss_meeting_prompt');
}

export async function submitMeetingTurn(params: {
  speakerChannel: SpeakerChannel;
  speakerLabel: string;
  startSec: number;
  endSec: number;
  transcript: string;
  turnLatencyMs?: number | null;
  rmsEnergyRatio?: number | null;
  keyframePath?: string | null;
}): Promise<DetectorSnapshot | null> {
  return invokeMeeting<DetectorSnapshot>('submit_meeting_turn', { payload: params });
}

export async function incinerateLastMinute(): Promise<number> {
  return (await invokeMeeting<number>('incinerate_last_minute')) ?? 0;
}

export async function stopMeetingRecording(): Promise<MeetingDossier | null> {
  return invokeMeeting<MeetingDossier>('stop_meeting_recording');
}

export async function listMeetings(): Promise<MeetingSummaryRow[]> {
  return (await invokeMeeting<MeetingSummaryRow[]>('list_meetings')) ?? [];
}

export async function getMeetingDossier(meetingId: string): Promise<MeetingDossier | null> {
  return invokeMeeting<MeetingDossier>('get_meeting_dossier', { meetingId });
}

export async function listOpenCommitments(): Promise<ActionProofBundle[]> {
  return (await invokeMeeting<ActionProofBundle[]>('list_open_commitments')) ?? [];
}

export async function resolveCommitment(
  commitmentId: string,
  status: CommitmentStatus
): Promise<boolean> {
  return (await invokeMeeting<boolean>('resolve_commitment', { commitmentId, status })) ?? false;
}

export async function setMeetingStealth(enabled: boolean): Promise<boolean> {
  return (await invokeMeeting<boolean>('set_meeting_stealth', { enabled })) ?? enabled;
}

export async function getSttStatus(languageHint?: string): Promise<SttStatusPayload> {
  return (
    (await invokeMeeting<SttStatusPayload>('get_stt_status', { languageHint: languageHint ?? null })) ?? {
      activeEngine: 'unavailable',
      parakeetWeightsInstalled: false,
      moonshineWeightsInstalled: false,
      whisperWeightsInstalled: false,
      parakeetBinaryFound: false,
      whisperBinaryFound: false,
      reason: 'Desktop backend unavailable.',
    }
  );
}

export async function downloadSttModel(modelName: string): Promise<string | null> {
  return invokeMeeting<string>('download_stt_model', { modelName });
}

export async function installSttRuntime(): Promise<SttStatusPayload | null> {
  return invokeMeeting<SttStatusPayload>('install_stt_runtime');
}

export async function openMeetingCopilot(): Promise<void> {
  await invokeMeeting<void>('open_meeting_copilot');
}

export async function listenToMeetingDetector(
  callback: (snap: DetectorSnapshot) => void
): Promise<() => void> {
  if (!hasTauri()) return () => {};
  try {
    const { listen } = await import('@tauri-apps/api/event');
    return await listen<DetectorSnapshot>('meeting-detector-updated', (ev) => callback(ev.payload));
  } catch {
    return () => {};
  }
}
