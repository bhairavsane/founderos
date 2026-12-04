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

  if (!hasAny) return null;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '10px' }}>
      {snapshot.liveRecall && (
        <div
          style={{
            background: 'var(--color-success-subtle)',
            border: '1px solid rgba(23, 122, 101, 0.18)',
            borderRadius: 'var(--radius-lg)',
            padding: '12px 16px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-success)' }}>
            <Lightbulb size={14} /> Instant Recall · {snapshot.liveRecall.sourceFile}
            {snapshot.liveRecall.timestampOrPage ? ` (${snapshot.liveRecall.timestampOrPage})` : ''}
          </div>
          <div style={{ fontSize: '12.5px', color: 'var(--color-text)' }}>
            {snapshot.liveRecall.answerExcerpt}
          </div>
        </div>
      )}

      {snapshot.liveContradictions.map((c, idx) => (
        <div
          key={`${c.chunkId}-${idx}`}
          style={{
            background: 'var(--color-danger-subtle)',
            border: '1px solid rgba(220, 38, 38, 0.18)',
            borderRadius: 'var(--radius-lg)',
            padding: '12px 16px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-danger)' }}>
            <AlertTriangle size={14} /> Reality Check · {c.evidenceFile}
          </div>
          <div style={{ fontSize: '12.5px', color: 'var(--color-text)' }}>{c.note}</div>
          <div style={{ fontSize: '11.5px', color: 'var(--color-secondary)' }}>Record: {c.evidenceExcerpt}</div>
        </div>
      ))}

      {snapshot.wrapupRescue.length > 0 && (
        <div
          style={{
            background: 'var(--color-warning-subtle)',
            border: '1px solid rgba(133, 77, 14, 0.16)',
            borderRadius: 'var(--radius-lg)',
            padding: '12px 16px',
            display: 'flex',
            flexDirection: 'column',
            gap: '4px',
          }}
        >
          <div style={{ display: 'flex', alignItems: 'center', gap: '6px', fontSize: '12px', fontWeight: 600, color: 'var(--color-text)' }}>
            <HelpCircle size={14} /> Before You Hang Up — Unresolved Questions
          </div>
          {snapshot.wrapupRescue.map((q) => (
            <div key={q.id} style={{ fontSize: '12.5px', color: 'var(--color-text)' }}>
              • {q.questionText}
            </div>
          ))}
        </div>
      )}

      {snapshot.monologueNudge && (
        <div
          style={{
            background: 'var(--color-surface)',
            border: '1px solid var(--color-hairline)',
            borderRadius: 'var(--radius-full)',
            padding: '8px 14px',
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
