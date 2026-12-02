import React, { useState } from 'react';
import { ChevronDown, ChevronRight, Pin } from 'lucide-react';
import { SourceChunk } from '../types.ts';
import { isRefusalResponse, stripOrphanCitations } from '../services/citationParser.ts';
import { SourceCard } from './SourceCard';
import { Button } from './ui/Button';
import { MarkdownContent } from '../utils/markdownLines';

export interface FlashCardData {
  summary: string;
  facts: string[];
}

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
  flash?: FlashCardData | null;
  isStreaming?: boolean;
  modelUsed?: string;
  usedFallback?: boolean;
  warning?: string | null;
  routingPrompt?: RoutingPrompt;
}

interface ChatMessageBubbleProps {
  message: ChatMessage;
  onOpenSource: (filePath: string) => void;
  onPinAnswer?: (message: ChatMessage) => void;
}

export const ChatMessageBubble: React.FC<ChatMessageBubbleProps> = ({
  message,
  onOpenSource,
  onPinAnswer,
}) => {
  const [hoveredChunk, setHoveredChunk] = useState<SourceChunk | null>(null);
  const [copied, setCopied] = useState(false);
  const [pinned, setPinned] = useState(false);
  const [sourcesOpen, setSourcesOpen] = useState(false);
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
      {!isUser && message.warning && (
        <div
          style={{
            marginBottom: '10px',
            padding: '8px 12px',
            borderRadius: 'var(--radius-sm)',
            background: 'var(--color-warning-subtle)',
            border: '1px solid rgba(245, 158, 11, 0.35)',
            color: 'var(--color-warning)',
            fontSize: 'var(--text-xs)',
          }}
        >
          {message.warning}
        </div>
      )}

      <div className="selectable-text" style={{ fontSize: 'var(--text-base)', lineHeight: 1.65, color: 'var(--color-text)' }}>
        {message.isStreaming && !message.text && (
          <div
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '10px',
              padding: '8px 14px',
              borderRadius: '999px',
              background: 'rgba(59, 130, 246, 0.08)',
              border: '1px solid rgba(96, 165, 250, 0.22)',
              color: '#e2e8f0',
              fontSize: '13px',
              fontWeight: 500,
            }}
          >
            <span
              style={{
                width: '14px',
                height: '14px',
                borderRadius: '50%',
                border: '2px solid rgba(96, 165, 250, 0.25)',
                borderTopColor: '#60a5fa',
                display: 'inline-block',
                animation: 'spin 0.8s linear infinite',
              }}
            />
            <span style={{ letterSpacing: '0.01em' }}>Thinking</span>
          </div>
        )}
        <MarkdownContent
          text={!isUser && isRefusalResponse(message.text) ? stripOrphanCitations(message.text) : message.text}
          sources={!isUser && isRefusalResponse(message.text) ? [] : (message.sources ?? [])}
          onOpenSource={onOpenSource}
          onHoverChunk={setHoveredChunk}
        />
      </div>

      {!isUser && message.text && !message.isStreaming && message.id !== 'welcome' && !message.routingPrompt && (
        <div style={{ marginTop: '8px', display: 'flex', alignItems: 'center', gap: '10px', flexWrap: 'wrap' }}>
          <button
            onClick={handleCopy}
            style={{
              background: 'transparent',
              border: 'none',
              color: 'var(--color-secondary)',
              fontSize: 'var(--text-xs)',
              cursor: 'pointer',
              padding: '4px 8px',
              borderRadius: 'var(--radius-sm)',
            }}
          >
            {copied ? 'Copied' : 'Copy answer'}
          </button>
          {onPinAnswer && !isRefusalResponse(message.text) && (
            <button
              type="button"
              onClick={() => {
                onPinAnswer(message);
                setPinned(true);
                setTimeout(() => setPinned(false), 2000);
              }}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: '4px',
                background: 'transparent',
                border: 'none',
                color: pinned ? '#93c5fd' : 'var(--color-secondary)',
                fontSize: 'var(--text-xs)',
                cursor: 'pointer',
                padding: '4px 8px',
                borderRadius: 'var(--radius-sm)',
              }}
            >
              <Pin size={12} />
              {pinned ? 'Pinned' : 'Pin'}
            </button>
          )}
          {message.modelUsed && (
            <span style={{ fontSize: '11px', color: message.usedFallback ? 'var(--color-warning)' : '#94a3b8', fontFamily: 'var(--font-mono)' }}>
              {message.usedFallback ? `Fallback (${message.modelUsed})` : `Model: ${message.modelUsed}`}
            </span>
          )}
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

      {!isUser && !message.isStreaming && message.text && !isRefusalResponse(message.text) && message.sources && message.sources.length > 0 && (
        <div style={{ marginTop: '14px', paddingTop: '10px', borderTop: '1px solid var(--color-hairline)' }}>
          <button
            type="button"
            onClick={() => setSourcesOpen((prev) => !prev)}
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '6px',
              background: 'transparent',
              border: 'none',
              padding: '4px 0',
              fontSize: '11px',
              fontWeight: 600,
              color: '#94a3b8',
              textTransform: 'uppercase',
              letterSpacing: '0.05em',
              cursor: 'pointer',
            }}
          >
            {sourcesOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
            <span>Verified sources ({message.sources.length})</span>
          </button>
          {sourcesOpen && (
            <div style={{ marginTop: '8px', display: 'flex', flexDirection: 'column', gap: '8px' }}>
              {message.sources.map((c, idx) => (
                <SourceCard key={idx} index={idx + 1} chunk={c} onOpen={onOpenSource} />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
