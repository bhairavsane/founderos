import React, { useState } from 'react';
import { AlertCircle, Check, Copy, FileText, Clock } from 'lucide-react';
import { ActionProofBundle, CommitmentStatus } from '../../types/meeting';

export interface ActionProofCardProps {
  item: ActionProofBundle;
  onResolve: (id: string, status: CommitmentStatus) => void;
}

export const ActionProofCard: React.FC<ActionProofCardProps> = ({ item, onResolve }) => {
  const [copied, setCopied] = useState(false);
  const [showDraft, setShowDraft] = useState(false);

  const handleCopyDraft = () => {
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      void navigator.clipboard.writeText(item.stagedDraft);
    }
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const dirLabel = item.direction === 'outbound_by_me' ? 'You owe' : 'They owe';

  return (
    <div
      style={{
        background: 'var(--color-panel)',
        border: '1px solid var(--color-hairline)',
        borderRadius: 'var(--radius-md)',
        padding: '12px 14px',
        display: 'flex',
        flexDirection: 'column',
        gap: '8px',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
          <span style={{ fontSize: '11px', fontWeight: 600, padding: '2px 7px', borderRadius: '6px', background: 'var(--color-accent-subtle)', color: 'var(--color-accent)' }}>
            {dirLabel} · {item.ownerLabel}
          </span>
          {item.slipCount > 0 && (
            <span style={{ fontSize: '11px', fontWeight: 600, padding: '2px 7px', borderRadius: '6px', background: 'var(--color-danger-subtle)', color: 'var(--color-danger)' }}>
              Drifted {item.slipCount}x
            </span>
          )}
          {item.advisory && (
            <span
              title={item.advisory.recommendation}
              style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', fontSize: '11px', padding: '2px 7px', borderRadius: '6px', background: 'var(--color-warning-subtle)', color: 'var(--color-warning)' }}
            >
              <AlertCircle size={11} /> {item.advisory.advisoryTag} (advisory)
            </span>
          )}
        </div>
        <span className="tabular" style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', fontSize: '11px', color: 'var(--color-secondary)' }}>
          <Clock size={11} /> {Math.round(item.evidenceStartSec)}s – {Math.round(item.evidenceEndSec)}s
        </span>
      </div>

      <div style={{ fontSize: '13px', color: 'var(--color-text)', lineHeight: 1.45 }}>
        {item.actionText}
      </div>

      {item.advisory && (
        <div style={{ fontSize: '11.5px', color: 'var(--color-secondary)', background: 'var(--color-surface)', padding: '6px 9px', borderRadius: 'var(--radius-sm)' }}>
          {item.advisory.recommendation}
        </div>
      )}

      {item.attachedFileNames.length > 0 && (
        <div style={{ display: 'flex', alignItems: 'center', gap: '6px', flexWrap: 'wrap' }}>
          {item.attachedFileNames.map((name) => (
            <span
              key={name}
              style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', fontSize: '11px', padding: '3px 8px', borderRadius: '6px', background: 'var(--color-surface)', border: '1px solid var(--color-hairline)', color: 'var(--color-text)' }}
            >
              <FileText size={11} /> {name}
            </span>
          ))}
        </div>
      )}

      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '8px', flexWrap: 'wrap' }}>
        <div style={{ display: 'flex', gap: '8px' }}>
          <button
            type="button"
            onClick={() => setShowDraft((v) => !v)}
            style={{ background: 'transparent', border: '1px solid var(--color-hairline)', color: 'var(--color-secondary)', borderRadius: '6px', padding: '4px 8px', fontSize: '11.5px', cursor: 'pointer' }}
          >
            {showDraft ? 'Hide Draft' : 'View Staged Draft'}
          </button>
          <button
            type="button"
            onClick={handleCopyDraft}
            style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', background: 'transparent', border: '1px solid var(--color-hairline)', color: 'var(--color-text)', borderRadius: '6px', padding: '4px 8px', fontSize: '11.5px', cursor: 'pointer' }}
          >
            <Copy size={11} /> {copied ? 'Copied' : 'Copy Draft'}
          </button>
        </div>

        {item.status !== 'fulfilled' && (
          <button
            type="button"
            onClick={() => onResolve(item.id, 'fulfilled')}
            style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', background: 'var(--color-success-subtle)', border: 'none', color: 'var(--color-success)', borderRadius: '6px', padding: '4px 9px', fontSize: '11.5px', fontWeight: 600, cursor: 'pointer' }}
          >
            <Check size={12} /> Mark Done
          </button>
        )}
      </div>

      {showDraft && (
        <pre className="selectable-text" style={{ fontSize: '11.5px', fontFamily: 'var(--font-mono)', whiteSpace: 'pre-wrap', background: 'var(--color-canvas)', padding: '8px 10px', borderRadius: 'var(--radius-sm)', color: 'var(--color-secondary)' }}>
          {item.stagedDraft}
        </pre>
      )}
    </div>
  );
};
