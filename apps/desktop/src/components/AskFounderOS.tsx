import React, { useState, useRef, useEffect } from 'react';
import { Sparkles } from './Icons';
import { askStream, cancelAsk, openSourceFile } from '../services/api';
import { SplitTokenBuffer } from '../services/citationParser.ts';
import { classifyQueryIntent } from '../services/queryIntent.ts';
import { ChatMessage, ChatMessageBubble } from './ChatMessageBubble';

interface AskFounderOSProps {
  initialQuery?: string;
  onNavigateToSearch?: (query: string) => void;
}

export const AskFounderOS: React.FC<AskFounderOSProps> = ({
  initialQuery = '',
  onNavigateToSearch,
}) => {
  const [input, setInput] = useState(initialQuery);
  const [activeRequestId, setActiveRequestId] = useState<string | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      id: 'welcome',
      sender: 'assistant',
      text: 'Ask any question across your company documents, pitch decks, meeting audio, and financials. Answers are streamed and grounded in your private indexed records with verified citations.',
    },
  ]);

  const messagesEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  useEffect(() => {
    if (initialQuery && initialQuery !== input) {
      setInput(initialQuery);
    }
  }, [initialQuery]);

  const handleSend = async (forceAsk = false, queryOverride?: string) => {
    const trimmed = (queryOverride ?? input).trim();
    if (!trimmed || activeRequestId) return;

    if (!forceAsk) {
      const intent = classifyQueryIntent(trimmed);
      if (!intent.isQuestion) {
        const routeMsgId = `route-${Date.now()}`;
        const userMsg: ChatMessage = { id: `u-${Date.now()}`, sender: 'user', text: trimmed };
        const suggestionMsg: ChatMessage = {
          id: routeMsgId,
          sender: 'assistant',
          text: `"${trimmed}" looks like a keyword query rather than a question. Would you like to view search results, or ask anyway?`,
          routingPrompt: {
            query: trimmed,
            onSearch: () => onNavigateToSearch?.(trimmed),
            onAskAnyway: () => handleSend(true, trimmed),
          },
        };
        setMessages((prev) => [...prev, userMsg, suggestionMsg]);
        setInput('');
        return;
      }
    }

    const reqId = `req-${Date.now()}`;
    const userMsg: ChatMessage = { id: `u-${Date.now()}`, sender: 'user', text: trimmed };
    const botMsg: ChatMessage = {
      id: reqId,
      sender: 'assistant',
      text: '',
      sources: [],
      isStreaming: true,
    };

    setMessages((prev) => [...prev, userMsg, botMsg]);
    setInput('');
    setActiveRequestId(reqId);

    const tokenBuffer = new SplitTokenBuffer();

    await askStream(reqId, trimmed, (event) => {
      setMessages((prev) =>
        prev.map((m) => {
          if (m.id !== reqId) return m;

          switch (event.type) {
            case 'sources':
              return { ...m, sources: event.chunks };
            case 'token': {
              const processed = tokenBuffer.processToken(event.text);
              return { ...m, text: m.text + processed };
            }
            case 'done': {
              const remaining = tokenBuffer.flush();
              return { ...m, text: m.text + remaining, isStreaming: false };
            }
            case 'error':
              return {
                ...m,
                text: m.text ? `${m.text}\n\n[Error: ${event.message}]` : `Error: ${event.message}`,
                isStreaming: false,
              };
            default:
              return m;
          }
        })
      );

      if (event.type === 'done' || event.type === 'error') {
        setActiveRequestId(null);
      }
    });
  };

  const handleCancel = async () => {
    if (activeRequestId) {
      await cancelAsk(activeRequestId);
      setActiveRequestId(null);
      setMessages((prev) =>
        prev.map((m) => (m.id === activeRequestId ? { ...m, isStreaming: false } : m))
      );
    }
  };

  return (
    <div style={{ padding: '32px 40px', maxWidth: '880px', margin: '0 auto', width: '100%', display: 'flex', flexDirection: 'column', height: '100vh', boxSizing: 'border-box' }}>
      <div style={{ marginBottom: '20px' }}>
        <h1 style={{ fontSize: '24px', fontWeight: 600, color: 'var(--text)' }}>Ask FounderOS</h1>
        <p style={{ color: 'var(--muted)', fontSize: '13px', marginTop: '4px' }}>
          Conversational intelligence grounded in private company documents and media.
        </p>
      </div>

      <div style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: '16px', paddingRight: '8px' }}>
        {messages.map((m) => (
          <ChatMessageBubble key={m.id} message={m} onOpenSource={openSourceFile} />
        ))}
        <div ref={messagesEndRef} />
      </div>

      <div style={{ marginTop: '20px', display: 'flex', gap: '10px' }}>
        <input
          type="text"
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && handleSend(false)}
          placeholder="Ask FounderOS about meetings, decisions, financial numbers, or designs..."
          style={{
            flex: 1,
            background: 'var(--card)',
            border: '1px solid var(--border)',
            borderRadius: '6px',
            padding: '12px 16px',
            color: 'var(--text)',
            fontSize: '14px',
            outline: 'none',
          }}
        />
        {activeRequestId ? (
          <button
            onClick={handleCancel}
            style={{
              padding: '0 20px',
              background: '#dc2626',
              border: 'none',
              borderRadius: '6px',
              color: '#fff',
              fontWeight: 600,
              cursor: 'pointer',
              display: 'flex',
              alignItems: 'center',
              gap: '6px',
            }}
          >
            Stop
          </button>
        ) : (
          <button
            onClick={() => handleSend(false)}
            style={{
              padding: '0 20px',
              background: '#2563eb',
              border: 'none',
              borderRadius: '6px',
              color: '#fff',
              fontWeight: 600,
              cursor: 'pointer',
              display: 'flex',
              alignItems: 'center',
              gap: '6px',
            }}
          >
            <Sparkles size={16} />
            Ask
          </button>
        )}
      </div>
    </div>
  );
};
