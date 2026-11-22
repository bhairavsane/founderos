import React, { useState } from 'react';
import { SourceChunk } from '../types.ts';
import { ExternalLink } from './Icons';
import { parseGroundedText } from '../services/citationParser.ts';

export interface ChatMessage {
  id: string;
  sender: 'user' | 'assistant';
  text: string;
  sources?: SourceChunk[];
  isStreaming?: boolean;
}

interface ChatMessageBubbleProps {
  message: ChatMessage;
  onOpenSource: (filePath: string) => void;
}

export const ChatMessageBubble: React.FC<ChatMessageBubbleProps> = ({
  message,
  onOpenSource,
}) => {
  const [hoveredChunk, setHoveredChunk] = useState<SourceChunk | null>(null);
  const segments = parseGroundedText(message.text, message.sources ?? []);

  return (
    <div
      style={{
        alignSelf: message.sender === 'user' ? 'flex-end' : 'flex-start',
        maxWidth: '85%',
        background: message.sender === 'user' ? '#1e293b' : 'var(--card)',
        border: '1px solid var(--border)',
        borderRadius: '8px',
        padding: '16px 20px',
        position: 'relative',
      }}
    >
      <div style={{ fontSize: '14px', lineHeight: 1.6, color: 'var(--text)' }}>
        {message.isStreaming && !message.text && (
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', color: '#93c5fd', fontSize: '13px', padding: '4px 0' }}>
            <span style={{ display: 'inline-block', width: '8px', height: '8px', borderRadius: '50%', background: '#38bdf8', animation: 'ping 1s cubic-bezier(0, 0, 0.2, 1) infinite' }} />
            <span>Searching grounded records & citations...</span>
          </div>
        )}
        {segments.map((seg, idx) => {
          if (seg.type === 'text') {
            return <span key={idx}>{seg.content}</span>;
          }
          return (
            <button
              key={idx}
              onClick={() => onOpenSource(seg.chunk.filePath)}
              onMouseEnter={() => setHoveredChunk(seg.chunk)}
              onMouseLeave={() => setHoveredChunk(null)}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                margin: '0 3px',
                padding: '1px 6px',
                borderRadius: '4px',
                background: '#1e3a8a',
                color: '#93c5fd',
                border: '1px solid #3b82f6',
                fontSize: '11px',
                fontWeight: 600,
                cursor: 'pointer',
              }}
              title={`${seg.chunk.displayName}: ${seg.chunk.excerpt}`}
            >
              [{seg.sourceIndex}]
            </button>
          );
        })}
        {message.isStreaming && (
          <span style={{ display: 'inline-block', width: '8px', height: '14px', background: '#3b82f6', marginLeft: '4px', animation: 'pulse 1s infinite' }} />
        )}
      </div>

      {hoveredChunk && (
        <div
          style={{
            position: 'absolute',
            bottom: '100%',
            left: '20px',
            marginBottom: '8px',
            background: '#0f172a',
            border: '1px solid #3b82f6',
            borderRadius: '6px',
            padding: '10px 14px',
            maxWidth: '360px',
            boxShadow: '0 8px 24px rgba(0,0,0,0.5)',
            zIndex: 10,
          }}
        >
          <div style={{ fontSize: '12px', fontWeight: 600, color: '#93c5fd', marginBottom: '4px' }}>
            {hoveredChunk.displayName}
          </div>
          <div style={{ fontSize: '11px', color: '#cbd5e1', lineHeight: 1.4 }}>
            "{hoveredChunk.excerpt}"
          </div>
        </div>
      )}

      {message.sources && message.sources.length > 0 && (
        <div style={{ marginTop: '16px', paddingTop: '12px', borderTop: '1px solid var(--border)' }}>
          <div style={{ fontSize: '12px', fontWeight: 600, color: 'var(--muted)', marginBottom: '8px' }}>
            Sources & Evidence:
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
            {message.sources.map((c, idx) => (
              <div
                key={idx}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'space-between',
                  fontSize: '11px',
                  background: '#0e111a',
                  padding: '6px 10px',
                  borderRadius: '4px',
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
                  <span style={{ color: '#60a5fa', fontWeight: 700 }}>[{idx + 1}]</span>
                  <span style={{ color: 'var(--text)', fontWeight: 500 }}>{c.displayName}</span>
                  <span style={{ color: 'var(--muted)' }}>— {c.excerpt}</span>
                </div>
                <button
                  onClick={() => onOpenSource(c.filePath)}
                  style={{ background: 'transparent', border: 'none', color: '#60a5fa', cursor: 'pointer', display: 'flex', alignItems: 'center' }}
                >
                  <ExternalLink size={12} />
                </button>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
