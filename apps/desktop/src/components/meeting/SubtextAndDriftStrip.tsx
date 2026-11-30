import React from 'react';
import { AlertTriangle, HelpCircle, Lightbulb, Timer } from 'lucide-react';
import { DetectorSnapshot } from '../../types/meeting';

export interface SubtextAndDriftStripProps {
  snapshot: DetectorSnapshot;
}

export const SubtextAndDriftStrip: React.FC<SubtextAndDriftStripProps> = ({ snapshot }) => {
  const hasAny =
    Boolean(snapshot.liveRecall) ||
    snapshot.liveContradictions.length > 0 ||
    snapshot.wrapupRescue.length > 0 ||
    Boolean(snapshot.monologueNudge);

  if (!hasAny) {
    return null;
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      {snapshot.liveRecall && (
        <div
          style={{
            background: 'var(--color-success-subtle)',
            border: '1px solid rgba(16, 185, 129, 0.25)',
            borderRadius: 'var(--radius-md)',
            padding: '10px 12px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-success)' }}>
            <Lightbulb size={14} /> Instant Recall · {snapshot.liveRecall.sourceFile}
            {snapshot.liveRecall.timestampOrPage ? ` (${snapshot.liveRecall.timestampOrPage})` : ''}
          </div>
          <div style={{ fontSize: '12px', color: 'var(--color-text)' }}>
            {snapshot.liveRecall.answerExcerpt}
          </div>
        </div>
      )}

      {snapshot.liveContradictions.map((c, idx) => (
        <div
          key={`${c.chunkId}-${idx}`}
          style={{
            background: 'var(--color-danger-subtle)',
            border: '1px solid rgba(229, 72, 77, 0.28)',
            borderRadius: 'var(--radius-md)',
            padding: '10px 12px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-danger)' }}>
            <AlertTriangle size={14} /> Reality Check · {c.evidenceFile}
          </div>
          <div style={{ fontSize: '12px', color: 'var(--color-text)' }}>{c.note}</div>
          <div style={{ fontSize: '11.5px', color: 'var(--color-secondary)' }}>Record: {c.evidenceExcerpt}</div>
        </div>
      ))}

      {snapshot.wrapupRescue.length > 0 && (
        <div
          style={{
            background: 'var(--color-warning-subtle)',
            border: '1px solid rgba(245, 158, 11, 0.28)',
            borderRadius: 'var(--radius-md)',
            padding: '10px 12px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-warning)' }}>
            <HelpCircle size={14} /> Before You Hang Up — Unresolved Questions
          </div>
          {snapshot.wrapupRescue.map((q) => (
            <div key={q.id} style={{ fontSize: '12px', color: 'var(--color-text)' }}>
              • {q.questionText}
            </div>
          ))}
        </div>
      )}

      {snapshot.monologueNudge && (
        <div
          style={{
            background: 'var(--color-panel)',
            border: '1px solid var(--color-hairline-highlight)',
            borderRadius: 'var(--radius-sm)',
            padding: '8px 12px',
            display: 'flex',
            alignItems: 'center',
            gap: '8px',
            fontSize: '12px',
            color: 'var(--color-warning)',
          }}
        >
          <Timer size={14} /> {snapshot.monologueNudge}
        </div>
      )}
    </div>
  );
};
