import { useCallback, useEffect, useState } from 'react';
import { DetectorSnapshot } from '../types/meeting';
import {
  dismissMeetingPrompt,
  getMeetingDetectorStatus,
  IDLE_DETECTOR_SNAPSHOT,
  incinerateLastMinute,
  listenToMeetingDetector,
  pauseMeetingRecording,
  resumeMeetingRecording,
  startMeetingRecording,
  stopMeetingRecording,
} from '../services/meetingApi';

export function useMeetingDetector() {
  const [detector, setDetector] = useState<DetectorSnapshot>(IDLE_DETECTOR_SNAPSHOT);

  useEffect(() => {
    void getMeetingDetectorStatus().then(setDetector);
    let unsub: (() => void) | undefined;
    void listenToMeetingDetector(setDetector).then((fn) => { unsub = fn; });
    return () => { if (unsub) unsub(); };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.altKey && e.key === 'Backspace' && detector.phase === 'recording') {
        e.preventDefault();
        void incinerateLastMinute();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [detector.phase]);

  const startNotes = useCallback(() => {
    void startMeetingRecording().then((next) => { if (next) setDetector(next); });
  }, []);

  const dismissPrompt = useCallback(() => {
    void dismissMeetingPrompt().then((next) => { if (next) setDetector(next); });
  }, []);

  const wipeLast60s = useCallback(() => {
    void incinerateLastMinute();
  }, []);

  const stopNotes = useCallback(() => {
    void stopMeetingRecording();
  }, []);

  const pauseNotes = useCallback(() => {
    void pauseMeetingRecording().then((next) => { if (next) setDetector(next); });
  }, []);

  const resumeNotes = useCallback(() => {
    void resumeMeetingRecording().then((next) => { if (next) setDetector(next); });
  }, []);

  return { detector, startNotes, pauseNotes, resumeNotes, dismissPrompt, wipeLast60s, stopNotes };
}
