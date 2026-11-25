import React from 'react';
import { Sparkles } from '../Icons';

interface AskPromptSuggestionsProps {
  onSelectPrompt: (prompt: string) => void;
}

const STARTER_PROMPTS = [
  {
    title: 'Summarize meeting discussions',
    description: 'Synthesize recent decisions, action items, and owner assignments.',
    prompt: 'Summarize our recent product decisions and key takeaways from meetings.',
  },
  {
    title: 'Financial metrics & runway',
    description: 'Look up revenue numbers, burn rate, and financial runway.',
    prompt: 'What are our latest reported revenue numbers, cash burn, and runway?',
  },
  {
    title: 'Architecture & technical specs',
    description: 'Query database choices, system constraints, and contracts.',
    prompt: 'What architectural decisions were made regarding storage and indexing?',
  },
];

export const AskPromptSuggestions: React.FC<AskPromptSuggestionsProps> = ({ onSelectPrompt }) => {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '16px', marginTop: '24px' }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', color: 'var(--color-muted)' }}>
        <Sparkles size={16} />
        <span
          style={{
            fontSize: 'var(--text-xs)',
            fontWeight: 'var(--font-semibold)',
            textTransform: 'uppercase',
            letterSpacing: '0.05em',
          }}
        >
          Suggested questions
        </span>
      </div>

      <div
        style={{
          display: 'grid',
          gridTemplateColumns: 'repeat(auto-fit, minmax(240px, 1fr))',
          gap: '12px',
        }}
      >
        {STARTER_PROMPTS.map((item, idx) => (
          <button
            key={idx}
            onClick={() => onSelectPrompt(item.prompt)}
            style={{
              background: 'var(--color-surface)',
              border: '1px solid var(--color-hairline)',
              borderRadius: 'var(--radius-lg)',
              padding: '16px 18px',
              textAlign: 'left',
              cursor: 'pointer',
              display: 'flex',
              flexDirection: 'column',
              gap: '6px',
              transition: 'background var(--duration-micro), border-color var(--duration-micro), transform var(--duration-micro)',
            }}
          >
            <span
              style={{
                fontSize: 'var(--text-sm)',
                fontWeight: 'var(--font-medium)',
                color: 'var(--color-text)',
              }}
            >
              {item.title}
            </span>
            <span
              style={{
                fontSize: 'var(--text-xs)',
                color: 'var(--color-secondary)',
                lineHeight: 1.4,
              }}
            >
              {item.description}
            </span>
          </button>
        ))}
      </div>
    </div>
  );
};
