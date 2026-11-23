import React, { useState } from 'react';
import { Card } from '../ui/Card';
import { ChevronDown, ChevronRight, Info } from 'lucide-react';

export interface TechnicalDetailsDisclosureProps {
  projectorInstalled: boolean;
  projectorPath: string;
  initialOpen?: boolean;
}

export const TechnicalDetailsDisclosure: React.FC<TechnicalDetailsDisclosureProps> = ({
  projectorInstalled,
  projectorPath,
  initialOpen = false,
}) => {
  const [isOpen, setIsOpen] = useState(initialOpen);

  return (
    <Card variant="panel" style={{ padding: 'var(--space-4) var(--space-5)' }}>
      <button
        type="button"
        onClick={() => setIsOpen(!isOpen)}
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          width: '100%',
          background: 'transparent',
          border: 'none',
          padding: 0,
          cursor: 'pointer',
          color: 'var(--color-secondary)',
          fontSize: 'var(--text-sm)',
          fontFamily: 'var(--font-sans)',
          textAlign: 'left',
          outline: 'none',
        }}
        onFocus={(e) => { e.currentTarget.style.color = 'var(--color-text)'; }}
        onBlur={(e) => { e.currentTarget.style.color = 'var(--color-secondary)'; }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 'var(--space-2)' }}>
          <Info size={16} />
          <span style={{ fontWeight: 'var(--font-medium)', color: 'var(--color-text)' }}>
            Technical specifications & architecture
          </span>
        </div>
        {isOpen ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
      </button>

      {isOpen && (
        <div
          style={{
            marginTop: 'var(--space-4)',
            paddingTop: 'var(--space-4)',
            borderTop: '1px solid var(--color-hairline)',
            display: 'flex',
            flexDirection: 'column',
            gap: 'var(--space-3)',
            fontSize: 'var(--text-xs)',
            color: 'var(--color-secondary)',
          }}
        >
          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Vector dimension:</span>
            <span>768-d dense embedding vector space</span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Distance metric:</span>
            <span>Cosine similarity on unit sphere (L2-norm 1.0)</span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Text grounding:</span>
            <span>SQLite FTS5 full-text index joined with vector ANN index</span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Model integrity:</span>
            <span>Strict SHA-256 verification of weights before memory-mapping</span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Projector file:</span>
            <span>
              {projectorInstalled ? 'Installed' : 'Missing'} ({projectorPath})
            </span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Quantization:</span>
            <span>embeddinggemma-2-q8_0.gguf (q8_0, llama.cpp-b3800)</span>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '160px 1fr', gap: '8px' }}>
            <span style={{ color: 'var(--color-text)', fontWeight: 'var(--font-medium)' }}>Weight cache:</span>
            <span>Local weights directory</span>
          </div>
        </div>
      )}
    </Card>
  );
};
