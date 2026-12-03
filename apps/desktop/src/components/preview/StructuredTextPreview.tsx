import React from 'react';
import { BoundedPreviewResult } from '../../types.ts';
import { CodeSnippetView } from '../CodeSnippetView';

interface StructuredTextPreviewProps {
  fileName: string;
  query: string;
  snippet?: string;
  loadedPreview: BoundedPreviewResult | null;
}

function isMarkdownFile(name: string): boolean {
  const lower = name.toLowerCase();
  return lower.endsWith('.md') || lower.endsWith('.mdx') || lower.endsWith('.markdown');
}

function isDelimitedFile(name: string): boolean {
  const lower = name.toLowerCase();
  return lower.endsWith('.csv') || lower.endsWith('.tsv');
}

function parseDelimitedRows(text: string, sep: string): string[][] {
  return text
    .split(/\r?\n/)
    .filter((l) => l.trim().length > 0)
    .slice(0, 25)
    .map((row) => row.split(sep).slice(0, 8).map((c) => c.trim().replace(/^"|"$/g, '')));
}

export const StructuredTextPreview: React.FC<StructuredTextPreviewProps> = ({
  fileName,
  query,
  snippet,
  loadedPreview,
}) => {
  const lines = loadedPreview?.lines ?? [];
  const rawText = lines.length > 0 ? lines.map((l) => l.text).join('\n') : (snippet ?? '');

  if (isDelimitedFile(fileName) && rawText) {
    const sep = fileName.toLowerCase().endsWith('.tsv') ? '\t' : ',';
    const rows = parseDelimitedRows(rawText, sep);
    if (rows.length > 0) {
      return (
        <div className="hud-glass-card" style={{ overflow: 'auto', maxHeight: '280px' }}>
          <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: '11.5px', color: '#111317' }}>
            <tbody>
              {rows.map((cols, rIdx) => (
                <tr key={rIdx} style={{ background: rIdx === 0 ? '#F4F5F7' : 'transparent', fontWeight: rIdx === 0 ? 600 : 400 }}>
                  {cols.map((cell, cIdx) => (
                    <td key={cIdx} style={{ padding: '6px 10px', borderBottom: '1px solid rgba(17, 19, 23, 0.06)', whiteSpace: 'nowrap' }}>
                      {cell}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    }
  }

  if (lines.length > 0 && !isMarkdownFile(fileName)) {
    return (
      <CodeSnippetView
        lines={lines}
        query={query}
        matchLine={loadedPreview?.matchLine}
        truncated={loadedPreview?.truncated}
        startLine={loadedPreview?.startLine}
        totalLines={loadedPreview?.totalLines}
      />
    );
  }

  if (isMarkdownFile(fileName) && rawText) {
    return (
      <div className="hud-glass-card" style={{ padding: '14px', display: 'flex', flexDirection: 'column', gap: '6px', color: '#111317', fontSize: '12.5px', lineHeight: 1.6 }}>
        {rawText.split(/\r?\n/).map((line, i) => {
          const trimmed = line.trim();
          if (!trimmed) return <div key={i} style={{ height: '4px' }} />;
          if (trimmed.startsWith('#')) {
            return <div key={i} style={{ fontWeight: 600, color: '#111317', fontSize: '13.5px' }}>{trimmed.replace(/^#+\s*/, '')}</div>;
          }
          if (trimmed.startsWith('- ') || trimmed.startsWith('* ')) {
            return <div key={i} style={{ paddingLeft: '10px', color: '#5A606D' }}>• {trimmed.slice(2)}</div>;
          }
          return <div key={i} style={{ color: '#5A606D', whiteSpace: 'pre-wrap' }}>{line}</div>;
        })}
      </div>
    );
  }

  if (!rawText) return null;
  return (
    <div className="hud-glass-card" style={{ fontSize: '12.5px', lineHeight: 1.55, color: '#5A606D', padding: '14px', whiteSpace: 'pre-wrap' }}>
      {rawText}
    </div>
  );
};
