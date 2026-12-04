import React from 'react';

interface AskPromptSuggestionsProps {
  onSelectPrompt: (prompt: string) => void;
}

const STARTER_PROMPTS = [
  {
    title: 'Summarize recent meetings',
    description: 'Pull key takeaways, decisions, and follow-ups from your call notes.',
    prompt: 'Summarize our recent product decisions and key takeaways from meetings.',
  },
  {
    title: 'Key numbers & budgets',
    description: 'Find pricing tiers, financial targets, and agreed caps across files.',
    prompt: 'What are our latest reported revenue numbers, cash burn, and runway?',
  },
  {
    title: 'Project specs & notes',
    description: 'Check technical plans, design notes, and open agreements.',
    prompt: 'What architectural decisions were made regarding storage and indexing?',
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
            type="button"
            onClick={() => onSelectPrompt(item.prompt)}
            style={{
              background: 'var(--color-surface)',
              border: '1px solid var(--color-hairline)',
              borderRadius: 'var(--radius-lg)',
              padding: '18px 20px',
              textAlign: 'left',
              cursor: 'pointer',
              display: 'flex',
              flexDirection: 'column',
              gap: '6px',
              boxShadow: 'var(--shadow-raised)',
              transition: 'border-color var(--duration-micro) var(--ease-out), box-shadow var(--duration-micro) var(--ease-out)',
            }}
            onMouseEnter={(e) => {
              e.currentTarget.style.borderColor = 'var(--color-hairline-highlight)';
              e.currentTarget.style.boxShadow = 'var(--shadow-hover)';
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.borderColor = 'var(--color-hairline)';
              e.currentTarget.style.boxShadow = 'var(--shadow-raised)';
            }}
          >
            <span
              style={{
                fontSize: 'var(--text-base)',
                fontWeight: 'var(--font-medium)',
                color: 'var(--color-text)',
                lineHeight: 1.35,
              }}
            >
              {item.title}
            </span>
            <span
              style={{
                fontSize: 'var(--text-xs)',
                color: 'var(--color-secondary)',
                lineHeight: 1.5,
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
