import React, { useState, useRef, useEffect, useCallback } from 'react';
import { askStream, cancelAsk, openSourceFile } from '../services/api';
import { SplitTokenBuffer } from '../services/citationParser.ts';
import { buildAskHistory, listPinnedMemories, pinMemoryItem, unpinMemoryItem } from '../services/memoryApi';
import { ClipboardItem, ModelConfigState } from '../types';
import { ChatMessage, ChatMessageBubble } from './ChatMessageBubble';
import { AskPromptSuggestions } from './ask/AskPromptSuggestions';
import { AskInputBar } from './ask/AskInputBar';
import { PinnedMemoryStrip } from './ask/PinnedMemoryStrip';
import { FounderOSMark } from './Icons';
import { Button, Toast } from './ui';
import { ChatHealthPill } from './ui/ChatHealthPill';

interface AskFounderOSProps {
  initialQuery?: string;
  modelStatus?: ModelConfigState | null;
  onModelChange?: () => void;
  onNavigateToSearch?: (query: string) => void;
}

export const AskFounderOS: React.FC<AskFounderOSProps> = ({
  initialQuery = '',
  modelStatus = null,
  onModelChange,
  onNavigateToSearch,
}) => {
  const [input, setInput] = useState(initialQuery);
  const [activeRequestId, setActiveRequestId] = useState<string | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [pinnedMemories, setPinnedMemories] = useState<ClipboardItem[]>([]);
  const [toastMsg, setToastMsg] = useState<{ text: string; variant: 'info' | 'success' | 'warning' } | null>(null);

  const messagesEndRef = useRef<HTMLDivElement>(null);

  const refreshPins = useCallback(() => {
    listPinnedMemories().then(setPinnedMemories).catch(() => {});
  }, []);

  useEffect(() => {
    refreshPins();
  }, [refreshPins]);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'auto' });
  }, [messages.length]);

  useEffect(() => {
    if (initialQuery && initialQuery !== input) {
      setInput(initialQuery);
    }
  }, [initialQuery]);

  const handleSend = async (_forceAsk = false, queryOverride?: string) => {
    const trimmed = (queryOverride ?? input).trim();
    if (!trimmed || activeRequestId) return;

    const reqId = `req-${Date.now()}`;
    const userMsg: ChatMessage = { id: `u-${Date.now()}`, sender: 'user', text: trimmed };
    const botMsg: ChatMessage = {
      id: reqId,
      sender: 'assistant',
      text: '',
      sources: [],
      isStreaming: true,
      modelUsed: modelStatus?.chatModel,
    };

    const history = buildAskHistory(messages);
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
            case 'status':
              return {
                ...m,
                modelUsed: event.model,
                usedFallback: event.usedFallback,
                warning: event.warning ?? null,
              };
            case 'flash':
              return { ...m, flash: { summary: event.summary, facts: event.facts } };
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
    }, modelStatus?.chatModel, history);
  };

  const handleNewChat = async () => {
    if (activeRequestId) {
      await cancelAsk(activeRequestId);
      setActiveRequestId(null);
    }
    setMessages([]);
    setInput('');
  };

  const handlePinAnswer = async (msg: ChatMessage) => {
    const saved = await pinMemoryItem(msg.text.slice(0, 800), 'Ask AI');
    if (saved) {
      refreshPins();
      setToastMsg({ text: 'Pinned answer to context memory.', variant: 'success' });
    }
  };

  const handleUnpin = async (id: string) => {
    await unpinMemoryItem(id);
    refreshPins();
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

  const isZeroState = messages.length === 0;

  return (
    <div style={{ padding: '28px 40px', maxWidth: '860px', margin: '0 auto', width: '100%', display: 'flex', flexDirection: 'column', height: '100%', boxSizing: 'border-box' }}>
      <div style={{ marginBottom: '12px', display: 'flex', justifyContent: 'space-between', alignItems: 'center', flexWrap: 'wrap', gap: '12px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: '10px' }}>
          <FounderOSMark size={22} />
          <span style={{ fontSize: '18px', fontWeight: 600, color: 'var(--color-text)', letterSpacing: '-0.02em' }}>
            Ask AI
          </span>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px' }}>
          {!isZeroState && onNavigateToSearch && (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => {
                const lastUser = [...messages].reverse().find((m) => m.sender === 'user');
                if (lastUser) onNavigateToSearch(lastUser.text);
              }}
            >
              View in Search
            </Button>
          )}
          {!isZeroState && (
            <Button size="sm" variant="secondary" onClick={handleNewChat}>
              New chat
            </Button>
          )}
          <ChatHealthPill modelStatus={modelStatus} allowSelect onModelChanged={onModelChange} />
        </div>
      </div>

      <PinnedMemoryStrip memories={pinnedMemories} onUnpin={handleUnpin} />

      {isZeroState ? (
        <div style={{ flex: 1, display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: '24px', minHeight: 0 }}>
          <div style={{ textAlign: 'center', marginBottom: '4px' }}>
            <h1 style={{ fontSize: '30px', fontWeight: 600, color: 'var(--color-text)', letterSpacing: '-0.025em', margin: '0 0 8px' }}>
              What do you want to know?
            </h1>
            <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', margin: 0 }}>
              Grounded answers synthesized strictly from your indexed documents, resumes, and notes.
            </p>
          </div>
          <AskInputBar
            value={input}
            onChange={setInput}
            onSubmit={() => handleSend(false)}
            onCancel={handleCancel}
            isStreaming={Boolean(activeRequestId)}
          />
          <AskPromptSuggestions onSelectPrompt={(p) => handleSend(true, p)} />
        </div>
      ) : (
        <>
          <div style={{ flex: 1, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: '22px', paddingRight: '8px', minHeight: 0 }}>
            {messages.map((m) => (
              <ChatMessageBubble key={m.id} message={m} onOpenSource={openSourceFile} onPinAnswer={handlePinAnswer} />
            ))}
            <div ref={messagesEndRef} />
          </div>
          <div style={{ marginTop: '16px', paddingTop: '10px' }}>
            <AskInputBar
              value={input}
              onChange={setInput}
              onSubmit={() => handleSend(false)}
              onCancel={handleCancel}
              isStreaming={Boolean(activeRequestId)}
            />
          </div>
        </>
      )}
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
