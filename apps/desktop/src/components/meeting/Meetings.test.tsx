import { describe, test } from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { MeetingAutoPopup } from '../MeetingAutoPopup.tsx';
import { ActionProofCard } from './ActionProofCard.tsx';
import { DEFAULT_STT_MODEL, STT_DOWNLOAD_OPTIONS, SttEngineBadge } from './SttEngineBadge.tsx';
import { SubtextAndDriftStrip } from './SubtextAndDriftStrip.tsx';
import { IDLE_DETECTOR_SNAPSHOT } from '../../services/meetingApi.ts';
import type { ActionProofBundle, DetectorSnapshot } from '../../types/meeting.ts';

describe('Meetings UI components', () => {
  test('MeetingAutoPopup renders friendly pre-roll prompt, wave animation, and Transcribe CTA', () => {
    const snap: DetectorSnapshot = {
      ...IDLE_DETECTOR_SNAPSHOT,
      phase: 'pre_roll_prompt',
      platform: 'google_meet',
      title: 'Meet - kyx-pqrn-vwt',
      preRollSecs: 28,
      stealthEnabled: true,
      brainLoad: {
        previousSealedNote: 'Previous call sealed (2 action proofs ready)',
        lastMeetingTitle: 'Acme Sync',
        lastOutcome: 'Discussed MSA cap',
        openByMe: 1,
        openToMe: 2,
        driftedCount: 1,
        topDriftedItems: ['Send pricing sheet (1x slipped)'],
      },
    };
    const html = renderToStaticMarkup(
      <MeetingAutoPopup
        snapshot={snap}
        onStart={() => {}}
        onDismiss={() => {}}
        onOpenCopilot={() => {}}
        onIncinerate60s={() => {}}
        onStop={() => {}}
      />
    );
    assert.match(html, /Google Meet/);
    assert.match(html, /Call detected/);
    assert.match(html, /Stealth/);
    assert.match(html, /Last call: Acme Sync/);
    assert.match(html, /3 open follow-ups/);
    assert.match(html, /nodraWave/);
    assert.match(html, /Transcribe/);
  });

  test('MeetingAutoPopup renders Pause, Resume, and Stop icon actions across recording and paused phases', () => {
    const recHtml = renderToStaticMarkup(
      <MeetingAutoPopup
        snapshot={{ ...IDLE_DETECTOR_SNAPSHOT, phase: 'recording', platform: 'google_meet', elapsedSecs: 75 }}
        onStart={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onDismiss={() => {}}
        onOpenCopilot={() => {}}
        onIncinerate60s={() => {}}
        onStop={() => {}}
      />
    );
    assert.match(recHtml, /Transcribing/);
    assert.match(recHtml, /1:15/);
    assert.match(recHtml, /Pause/);
    assert.match(recHtml, /Stop/);

    const pausedHtml = renderToStaticMarkup(
      <MeetingAutoPopup
        snapshot={{ ...IDLE_DETECTOR_SNAPSHOT, phase: 'paused', platform: 'google_meet', elapsedSecs: 75 }}
        onStart={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onDismiss={() => {}}
        onOpenCopilot={() => {}}
        onIncinerate60s={() => {}}
        onStop={() => {}}
      />
    );
    assert.match(pausedHtml, /Paused/);
    assert.match(pausedHtml, /Resume/);
    assert.match(pausedHtml, /Stop/);
  });

  test('SttEngineBadge defaults to Moonshine Base instead of Parakeet', () => {
    assert.equal(DEFAULT_STT_MODEL, 'moonshine-base-en');
    assert.equal(STT_DOWNLOAD_OPTIONS[0].id, 'moonshine-base-en');
  });

  test('ActionProofCard renders soft advisory recommendation without decisive verdict', () => {
    const item: ActionProofBundle = {
      id: 'c1',
      meetingId: 'm1',
      direction: 'inbound_to_me',
      ownerLabel: 'Alex',
      actionText: 'Send security questionnaire by Friday',
      dueHint: 'Friday',
      status: 'drifted',
      slipCount: 2,
      attachedAssetIds: ['a1'],
      attachedFileNames: ['Enterprise_MSA.pdf'],
      stagedDraft: 'Hi Alex, checking in on the security questionnaire.',
      evidenceStartSec: 120,
      evidenceEndSec: 138,
      advisory: {
        advisoryTag: 'Check alignment?',
        recommendation: 'Observed noticeable pause before replying — consider confirming (advisory only).',
        turnLatencyMs: 2100,
        rmsEnergyRatio: 0.58,
        hedgePhrases: ['potentially'],
      },
      createdAt: 1700000000,
    };
    const html = renderToStaticMarkup(<ActionProofCard item={item} onResolve={() => {}} />);
    assert.match(html, /They owe · Alex/);
    assert.match(html, /Drifted 2x/);
    assert.match(html, /Check alignment\? \(advisory\)/);
    assert.match(html, /Enterprise_MSA\.pdf/);
    assert.match(html, /120s – 138s/);
  });

  test('SubtextAndDriftStrip renders Silent Ear recall, Reality Check, Wrap-Up Rescue, and Monologue nudge', () => {
    const snap: DetectorSnapshot = {
      ...IDLE_DETECTOR_SNAPSHOT,
      phase: 'recording',
      monologueNudge: "You've been speaking continuously for 125s — consider pausing.",
      liveRecall: {
        questionText: 'What is our encryption spec?',
        answerExcerpt: 'AES-256-GCM at rest.',
        sourceFile: 'SOC2_Summary.pdf',
        assetId: 'a2',
        timestampOrPage: 'p.3',
        score: 0.9,
      },
      liveContradictions: [
        {
          spokenClaim: '$35k cap',
          evidenceFile: 'MSA.pdf',
          evidenceExcerpt: '$43,820 minimum',
          assetId: 'a1',
          chunkId: 'ch1',
          timestampOrPage: 'p.4',
          note: 'Spoken figure differs from indexed record.',
        },
      ],
      wrapupRescue: [
        { id: 'q1', askedAtSec: 45, questionText: 'Who signs off on procurement?', status: 'unresolved_check' },
      ],
    };
    const html = renderToStaticMarkup(<SubtextAndDriftStrip snapshot={snap} />);
    assert.match(html, /Instant Recall · SOC2_Summary\.pdf/);
    assert.match(html, /Reality Check · MSA\.pdf/);
    assert.match(html, /Before You Hang Up — Unresolved Questions/);
    assert.match(html, /Who signs off on procurement\?/);
  });

  test('SttEngineBadge renders cleanly without throwing during initial mount', () => {
    const html = renderToStaticMarkup(<SttEngineBadge />);
    assert.equal(html, '');
  });
});
