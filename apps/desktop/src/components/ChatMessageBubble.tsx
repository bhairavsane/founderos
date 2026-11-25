import React, { useState } from 'react';
import { SourceChunk } from '../types.ts';
import { parseGroundedText } from '../services/citationParser.ts';
import { SourceCard } from './SourceCard';
import { Button } from './ui/Button';

export interface RoutingPrompt {
  query: string;
  onSearch: () => void;
  onAskAnyway: () => void;
}

export interface ChatMessage {
  id: string;
  sender: 'user' | 'assistant';
  text: string;
  sources?: SourceChunk[];
  isStreaming?: boolean;
  routingPrompt?: RoutingPrompt;
}

interface ChatMessageBubbleProps {
  message: ChatMessage;
  onOpenSource: (filePath: string) => void;
}

function renderFormattedContent(text: string): React.ReactNode {
  const parts = text.split(/(\*\*[^*]+\*\*)/g);
  return parts.map((part, pIdx) => {
    if (part.startsWith('**') && part.endsWith('**')) {
      return (
        <strong key={pIdx} style={{ fontWeight: 'var(--font-semibold)', color: 'var(--color-text)' }}>
          {part.slice(2, -2)}
        </strong>
      );
    }
    return part;
  });
}

export const ChatMessageBubble: React.FC<ChatMessageBubbleProps> = ({
  message,
  onOpenSource,
}) => {
  const [hoveredChunk, setHoveredChunk] = useState<SourceChunk | null>(null);
  const [copied, setCopied] = useState(false);
  const segments = parseGroundedText(message.text, message.sources ?? []);
  const isUser = message.sender === 'user';

  const handleCopy = () => {
    if (!message.text) return;
    navigator.clipboard?.writeText(message.text);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <div
      style={{
        alignSelf: isUser ? 'flex-end' : 'flex-start',
        maxWidth: isUser ? '75%' : '100%',
        width: isUser ? 'auto' : '100%',
        background: isUser ? 'var(--color-surface)' : 'transparent',
        border: isUser ? '1px solid var(--color-hairline)' : 'none',
        borderRadius: isUser ? 'var(--radius-lg)' : '0',
        padding: isUser ? '12px 18px' : '8px 0',
        position: 'relative',
        boxSizing: 'border-box',
      }}
    >
      <div style={{ fontSize: 'var(--text-base)', lineHeight: 1.65, color: 'var(--color-text)', whiteSpace: 'pre-wrap' }}>
        {message.isStreaming && !message.text && (
          <div style={{ display: 'flex', alignItems: 'center', gap: '8px', color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', padding: '6px 0' }}>
            <span style={{ display: 'inline-block', width: '8px', height: '8px', borderRadius: '50%', background: 'var(--color-accent)', animation: 'pulse 1.2s infinite' }} />
            <span>Searching grounded records and citations...</span>
          </div>
        )}
        {segments.map((seg, idx) => {
          if (seg.type === 'text') {
            return <span key={idx}>{renderFormattedContent(seg.content)}</span>;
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
                borderRadius: 'var(--radius-sm)',
                background: 'var(--color-surface)',
                color: 'var(--color-text)',
                border: '1px solid var(--color-hairline)',
                fontSize: '11px',
                fontWeight: 600,
                cursor: 'pointer',
                fontFamily: 'var(--font-mono)',
              }}
              title={`${seg.chunk.displayName}: ${seg.chunk.excerpt}`}
            >
              [{seg.sourceIndex}]
            </button>
          );
        })}
        {message.isStreaming && message.text && (
          <span style={{ display: 'inline-block', width: '7px', height: '14px', background: 'var(--color-accent)', marginLeft: '4px', verticalAlign: 'baseline', borderRadius: '1px', animation: 'pulse 1s infinite' }} />
        )}
      </div>

      {!isUser && message.text && !message.isStreaming && (
        <div style={{ marginTop: '8px', display: 'flex', alignItems: 'center', gap: '8px' }}>
          <button
            onClick={handleCopy}
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--color-muted)',
              fontSize: 'var(--text-xs)',
              cursor: 'pointer',
              padding: '4px 8px',
              borderRadius: 'var(--radius-sm)',
            }}
          >
            {copied ? 'Copied' : 'Copy answer'}
          </button>
        </div>
      )}

      {message.routingPrompt && (
        <div style={{ marginTop: '12px', display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
          <Button variant="secondary" onClick={message.routingPrompt.onSearch}>
            View Search Results
          </Button>
          <Button variant="secondary" onClick={message.routingPrompt.onAskAnyway}>
            Ask anyway
          </Button>
        </div>
      )}

      {hoveredChunk && (
        <div
          style={{
            position: 'absolute',
            bottom: '100%',
            left: '0',
            marginBottom: '8px',
            background: 'var(--color-panel)',
            border: '1px solid var(--color-hairline-highlight)',
            borderRadius: 'var(--radius-md)',
            padding: '12px 16px',
            maxWidth: '380px',
            boxShadow: 'var(--shadow-popover)',
            zIndex: 10,
          }}
        >
          <div style={{ fontSize: 'var(--text-xs)', fontWeight: 600, color: 'var(--color-text)', marginBottom: '4px' }}>
            {hoveredChunk.displayName}
          </div>
          <div style={{ fontSize: '11px', color: 'var(--color-secondary)', lineHeight: 1.4 }}>
            "{hoveredChunk.excerpt}"
          </div>
        </div>
      )}

      {message.sources && message.sources.length > 0 && (
        <div style={{ marginTop: '20px', paddingTop: '16px', borderTop: '1px solid var(--color-hairline)' }}>
          <div style={{ fontSize: 'var(--text-xs)', fontWeight: 600, color: 'var(--color-muted)', marginBottom: '10px', textTransform: 'uppercase', letterSpacing: '0.05em' }}>
            Sources and grounded evidence
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
            {message.sources.map((c, idx) => (
              <SourceCard key={idx} index={idx + 1} chunk={c} onOpen={onOpenSource} />
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
