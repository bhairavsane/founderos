import React from 'react';
import { ArrowUpRight } from 'lucide-react';

interface AskPromptSuggestionsProps {
  onSelectPrompt: (prompt: string) => void;
}

const STARTER_PROMPTS = [
  {
    title: 'Summarize recent meetings',
    description: 'Pull key takeaways, decisions, and follow-ups from your call notes.',
    prompt: 'Summarize our recent product decisions and key takeaways from meetings.',
    bg: 'var(--aura-aqua-peach)',
  },
  {
    title: 'Key numbers & budgets',
    description: 'Find pricing tiers, financial targets, and agreed caps across files.',
    prompt: 'What are our latest reported revenue numbers, cash burn, and runway?',
    bg: 'var(--card-tint-olive)',
  },
  {
    title: 'Project specs & notes',
    description: 'Check technical plans, design notes, and open agreements.',
    prompt: 'What architectural decisions were made regarding storage and indexing?',
    bg: 'var(--card-tint-sage)',
  },
];

export const AskPromptSuggestions: React.FC<AskPromptSuggestionsProps> = ({ onSelectPrompt }) => {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '12px', marginTop: '8px' }}>
      <div style={{ fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--color-secondary)', paddingLeft: '4px' }}>
        Suggested questions
      </div>

      <div
        style={{
          display: 'grid',
          gridTemplateColumns: 'repeat(auto-fit, minmax(230px, 1fr))',
          gap: '12px',
        }}
      >
        {STARTER_PROMPTS.map((item, idx) => (
          <button
            key={idx}
            onClick={() => onSelectPrompt(item.prompt)}
            style={{
              background: item.bg,
              border: '1px solid rgba(255, 255, 255, 0.85)',
              borderRadius: 'var(--radius-xl)',
              padding: '20px',
              textAlign: 'left',
              cursor: 'pointer',
              display: 'flex',
              flexDirection: 'column',
              justifyContent: 'space-between',
              gap: '14px',
              boxShadow: 'var(--shadow-raised)',
              transition: 'transform var(--duration-micro)',
            }}
          >
            <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: '8px' }}>
              <span
                style={{
                  fontSize: 'var(--text-base)',
                  fontWeight: 'var(--font-medium)',
                  color: '#111317',
                  lineHeight: 1.3,
                }}
              >
                {item.title}
              </span>
              <span
                style={{
                  width: '30px',
                  height: '30px',
                  borderRadius: '50%',
                  background: 'rgba(255, 255, 255, 0.72)',
                  display: 'inline-flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  color: '#111317',
                  flexShrink: 0,
                }}
              >
                <ArrowUpRight size={14} />
              </span>
            </div>
            <span
              style={{
                fontSize: 'var(--text-xs)',
                color: '#3E4552',
                lineHeight: 1.45,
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
