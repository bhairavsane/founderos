import React, { useState } from 'react';
import { Card } from '../ui/Card';
import { Button } from '../ui/Button';
import { ChevronDown, ChevronRight, Info, FolderOpen, FileText } from 'lucide-react';
import { fetchRecentLogs, openLogsFolder } from '../../services/libraryApi';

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
  const [showLogs, setShowLogs] = useState(false);
  const [logLines, setLogLines] = useState<string[]>([]);

  const handleToggleLogs = async () => {
    if (!showLogs) {
      const lines = await fetchRecentLogs(80);
      setLogLines(lines);
    }
    setShowLogs((v) => !v);
  };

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
        }}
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

          <div style={{ borderTop: '1px solid var(--color-hairline)', paddingTop: 'var(--space-3)', display: 'flex', flexDirection: 'column', gap: 'var(--space-2)' }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: '8px' }}>
              <span>Diagnostics &amp; local logs (7-day auto-cleanup)</span>
              <div style={{ display: 'flex', gap: '8px' }}>
                <Button size="sm" variant="secondary" leftIcon={<FileText size={13} />} onClick={handleToggleLogs}>
                  {showLogs ? 'Hide recent logs' : 'View recent logs'}
                </Button>
                <Button size="sm" variant="secondary" leftIcon={<FolderOpen size={13} />} onClick={() => openLogsFolder()}>
                  Open logs folder
                </Button>
              </div>
            </div>
            {showLogs && (
              <pre
                className="selectable-text"
                style={{
                  margin: 0,
                  padding: '10px 12px',
                  borderRadius: 'var(--radius-sm)',
                  background: 'var(--color-canvas)',
                  border: '1px solid var(--color-hairline)',
                  maxHeight: '220px',
                  overflowY: 'auto',
                  fontFamily: 'var(--font-mono)',
                  fontSize: '11px',
                  lineHeight: 1.5,
                  color: 'var(--color-text)',
                  whiteSpace: 'pre-wrap',
                  wordBreak: 'break-word',
                }}
              >
                {logLines.length > 0 ? logLines.join('\n') : 'No log entries recorded today yet.'}
              </pre>
            )}
          </div>
        </div>
      )}
    </Card>
  );
};
