import React from 'react';
import { Sparkles } from '../Icons';

export interface FlashCardData {
  summary: string;
  facts: string[];
}

interface FlashCardStripProps {
  flash?: FlashCardData | null;
  compact?: boolean;
}

export const FlashCardStrip: React.FC<FlashCardStripProps> = ({ flash, compact = false }) => {
  if (!flash || (!flash.summary.trim() && flash.facts.length === 0)) return null;

  return (
    <div
      style={{
        marginBottom: compact ? '4px' : '12px',
        padding: compact ? '10px 12px' : '12px 14px',
        borderRadius: 'var(--radius-md)',
        background: 'rgba(59, 130, 246, 0.08)',
        border: '1px solid rgba(96, 165, 250, 0.25)',
        display: 'flex',
        flexDirection: 'column',
        gap: '6px',
      }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '6px',
          fontSize: '11px',
          fontWeight: 600,
          textTransform: 'uppercase',
          letterSpacing: '0.05em',
          color: '#93c5fd',
        }}
      >
        <Sparkles size={12} />
        <span>Instant match</span>
      </div>
      {flash.summary && (
        <div
          style={{
            fontSize: compact ? '12.5px' : 'var(--text-sm)',
            lineHeight: 1.5,
            color: compact ? '#e2e8f0' : 'var(--color-text)',
          }}
        >
          {flash.summary}
        </div>
      )}
      {flash.facts.length > 0 && (
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px', marginTop: '2px' }}>
          {flash.facts.slice(0, 5).map((fact, idx) => (
            <span
              key={idx}
              style={{
                fontSize: '11px',
                padding: '2px 8px',
                borderRadius: 'var(--radius-full)',
                background: 'rgba(15, 23, 42, 0.55)',
                border: '1px solid rgba(148, 163, 184, 0.22)',
                color: '#cbd5e1',
              }}
            >
              {fact}
            </span>
          ))}
        </div>
      )}
    </div>
  );
};
