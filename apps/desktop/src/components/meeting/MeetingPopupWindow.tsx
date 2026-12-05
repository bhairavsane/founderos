import React from 'react';
import '../../styles/hud-glass.css';
import { MeetingAutoPopup } from '../MeetingAutoPopup';
import { useMeetingDetector } from '../../hooks/useMeetingDetector';
import { openMeetingCopilot } from '../../services/meetingApi';

export const MeetingPopupWindow: React.FC = () => {
  const { detector, startNotes, pauseNotes, resumeNotes, dismissPrompt, wipeLast60s, stopNotes } = useMeetingDetector();

  return (
    <div style={{ width: '100vw', height: '100vh', padding: '8px', boxSizing: 'border-box', background: 'transparent' }}>
      <MeetingAutoPopup
        standalone
        snapshot={detector}
        onStart={startNotes}
        onPause={pauseNotes}
        onResume={resumeNotes}
        onDismiss={dismissPrompt}
        onOpenCopilot={() => void openMeetingCopilot()}
        onIncinerate60s={wipeLast60s}
        onStop={stopNotes}
      />
    </div>
  );
};
