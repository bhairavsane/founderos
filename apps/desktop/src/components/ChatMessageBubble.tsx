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
        background: isUser ? '#111317' : 'var(--color-surface)',
        color: isUser ? '#FFFFFF' : 'var(--color-text)',
        border: isUser ? 'none' : '1px solid var(--color-hairline)',
        borderRadius: isUser ? '24px 24px 6px 24px' : 'var(--radius-lg)',
        padding: isUser ? '12px 18px' : '20px 24px',
        boxShadow: isUser ? '0 8px 20px -6px rgba(17, 19, 23, 0.14)' : 'var(--shadow-raised)',
        position: 'relative',
        boxSizing: 'border-box',
      }}
    >
      {!isUser && message.warning && (
        <div
          style={{
            marginBottom: '12px',
            padding: '8px 14px',
            borderRadius: 'var(--radius-sm)',
            background: 'var(--color-warning-subtle)',
            color: 'var(--color-warning)',
            fontSize: 'var(--text-xs)',
          }}
        >
          {message.warning}
        </div>
      )}

      <div className="selectable-text" style={{ fontSize: 'var(--text-base)', lineHeight: 1.65, color: isUser ? '#FFFFFF' : 'var(--color-text)' }}>
        {message.isStreaming && !message.text && (
          <div
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              gap: '10px',
              padding: '6px 14px',
              borderRadius: '999px',
              background: 'var(--color-success-subtle)',
              color: 'var(--color-success)',
              fontSize: '12.5px',
              fontWeight: 500,
            }}
          >
            <span
              style={{
                width: '13px',
                height: '13px',
                borderRadius: '50%',
                border: '2px solid rgba(23, 122, 101, 0.25)',
                borderTopColor: 'var(--color-success)',
                display: 'inline-block',
                animation: 'spin 0.8s linear infinite',
              }}
            />
            <span>Thinking</span>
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
        <div style={{ marginTop: '12px', display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
          <button
            onClick={handleCopy}
            style={{
              background: 'var(--color-panel)',
              border: 'none',
              color: 'var(--color-text)',
              fontSize: 'var(--text-xs)',
              cursor: 'pointer',
              padding: '4px 12px',
              borderRadius: 'var(--radius-full)',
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
                background: pinned ? 'var(--color-success-subtle)' : 'var(--color-panel)',
                border: 'none',
                color: pinned ? 'var(--color-success)' : 'var(--color-secondary)',
                fontSize: 'var(--text-xs)',
                cursor: 'pointer',
                padding: '4px 12px',
                borderRadius: 'var(--radius-full)',
              }}
            >
              <Pin size={12} />
              {pinned ? 'Pinned' : 'Pin'}
            </button>
          )}
          {message.modelUsed && (
            <span style={{ fontSize: '11px', color: 'var(--color-secondary)', padding: '2px 8px' }}>
              {message.usedFallback ? `Fallback (${message.modelUsed})` : message.modelUsed}
            </span>
          )}
        </div>
      )}

      {message.routingPrompt && (
        <div style={{ marginTop: '12px', display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
          <Button variant="secondary" onClick={message.routingPrompt.onSearch}>View Search Results</Button>
          <Button variant="secondary" onClick={message.routingPrompt.onAskAnyway}>Ask anyway</Button>
        </div>
      )}

      {hoveredChunk && (
        <div
          style={{
            position: 'absolute',
            bottom: '100%',
            left: '0',
            marginBottom: '8px',
            background: 'rgba(255, 255, 255, 0.96)',
            backdropFilter: 'blur(20px)',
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
            &ldquo;{hoveredChunk.excerpt}&rdquo;
          </div>
        </div>
      )}

      {!isUser && !message.isStreaming && message.text && !isRefusalResponse(message.text) && message.sources && message.sources.length > 0 && (
        <div style={{ marginTop: '14px', paddingTop: '12px', borderTop: '1px solid var(--color-hairline)' }}>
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
              fontSize: '12px',
              fontWeight: 500,
              color: 'var(--color-secondary)',
              cursor: 'pointer',
            }}
          >
            {sourcesOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
            <span>Sources ({message.sources.length})</span>
          </button>
          {sourcesOpen && (
            <div style={{ marginTop: '10px', display: 'flex', flexDirection: 'column', gap: '8px' }}>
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
