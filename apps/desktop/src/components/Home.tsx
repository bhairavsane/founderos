import React, { useState, useCallback, useRef } from 'react';
import { HomeUnifiedInput, UnifiedMode } from './home/HomeUnifiedInput';
import { classifyQueryIntent } from '../services/queryIntent';
import { askStream, cancelAsk, openSourceFile } from '../services/api';
import { pinMemoryItem } from '../services/memoryApi';
import { useTwoPhaseSearch } from '../hooks/useTwoPhaseSearch';
import { Modality, ModelConfigState, SearchResultItem } from '../types';
import { SearchModalityTabs } from './search/SearchModalityTabs';
import { SearchResultList } from './search/SearchResultList';
import { SearchResultPreviewModal } from './SearchResultPreviewModal';
import { ChatMessage, ChatMessageBubble } from './ChatMessageBubble';
import { AskPromptSuggestions } from './ask/AskPromptSuggestions';
import { SplitTokenBuffer } from '../services/citationParser';
import { FounderOSMark, Sparkles } from './Icons';
import { ChatHealthPill } from './ui/ChatHealthPill';
import { Toast } from './ui';

interface HomeProps {
  modelStatus?: ModelConfigState | null;
}

export const Home: React.FC<HomeProps> = ({ modelStatus = null }) => {
  const [query, setQuery] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [mode, setMode] = useState<UnifiedMode>('auto');
  const [activeView, setActiveView] = useState<'idle' | 'search' | 'ask'>('idle');
  const [activeModality, setActiveModality] = useState<Modality | 'all'>('all');
  const [previewItem, setPreviewItem] = useState<SearchResultItem | null>(null);
  const [toastMsg, setToastMsg] = useState<{ text: string; variant: 'info' | 'success' | 'warning' } | null>(null);

  const [askMessage, setAskMessage] = useState<ChatMessage | null>(null);
  const [activeReqId, setActiveReqId] = useState<string | null>(null);
  const tokenBufferRef = useRef<SplitTokenBuffer | null>(null);

  const { results, selectedId, setSelectedId, lockCursor, isSemanticPending } = useTwoPhaseSearch({
    query: activeView === 'search' ? searchQuery : '',
    modality: activeModality,
  });
  const primaryResults = results.filter((r) => r.matchType !== 'vector_semantic');
  const relatedResults = results.filter((r) => r.matchType === 'vector_semantic');

  const runSearch = useCallback((q: string, mod: Modality | 'all') => {
    setActiveView('search');
    setActiveModality(mod);
    setSearchQuery(q);
  }, []);

  const runAsk = useCallback(async (q: string) => {
    setActiveView('ask');
    const reqId = `home-ask-${Date.now()}`;
    setActiveReqId(reqId);
    setAskMessage({
      id: reqId,
      sender: 'assistant',
      text: '',
      sources: [],
      isStreaming: true,
      modelUsed: modelStatus?.chatModel,
    });
    tokenBufferRef.current = new SplitTokenBuffer();

    await askStream(reqId, q, (event) => {
      setAskMessage((prev) => {
        if (!prev || prev.id !== reqId) return prev;
        if (event.type === 'sources') return { ...prev, sources: event.chunks };
        if (event.type === 'flash') return { ...prev, flash: { summary: event.summary, facts: event.facts } };
        if (event.type === 'status') {
          return {
            ...prev,
            modelUsed: event.model,
            usedFallback: event.usedFallback,
            warning: event.warning ?? null,
          };
        }
        if (event.type === 'token') {
          const t = tokenBufferRef.current?.processToken(event.text) ?? event.text;
          return { ...prev, text: prev.text + t };
        }
        if (event.type === 'done') {
          const rem = tokenBufferRef.current?.flush() ?? '';
          return { ...prev, text: prev.text + rem, isStreaming: false };
        }
        if (event.type === 'error') {
          return { ...prev, text: `Error: ${event.message}`, isStreaming: false };
        }
        return prev;
      });
      if (event.type === 'done' || event.type === 'error') setActiveReqId(null);
    }, modelStatus?.chatModel);
  }, [modelStatus?.chatModel]);

  const handleSubmit = () => {
    const trimmed = query.trim();
    if (!trimmed) return;
    const isQuestion = classifyQueryIntent(trimmed).isQuestion;
    const shouldAsk = mode === 'ask' || (mode === 'auto' && isQuestion);
    if (shouldAsk) runAsk(trimmed);
    else runSearch(trimmed, activeModality);
  };

  const handleCancelStream = async () => {
    if (activeReqId) {
      await cancelAsk(activeReqId);
      setActiveReqId(null);
      setAskMessage((prev) => (prev ? { ...prev, isStreaming: false } : null));
    }
  };

  return (
    <div style={{ padding: '40px 40px', maxWidth: '880px', margin: '0 auto', width: '100%', boxSizing: 'border-box' }}>
      <div style={{ textAlign: 'center', marginBottom: '28px' }}>
        <div style={{ display: 'inline-flex', alignItems: 'center', gap: '10px', marginBottom: '8px' }}>
          <FounderOSMark size={32} />
          <span style={{ fontSize: '24px', fontWeight: 600, color: 'var(--color-text)', letterSpacing: '-0.02em' }}>
            FounderOS
          </span>
        </div>
        <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', margin: '0 0 10px' }}>
          Search files or ask questions across your private knowledge
        </p>
        <ChatHealthPill modelStatus={modelStatus} />
      </div>

      <HomeUnifiedInput
        query={query}
        onChangeQuery={(next) => {
          setQuery(next);
          if (mode === 'search') {
            if (next.trim()) {
              setActiveView('search');
              setSearchQuery(next);
            } else {
              setActiveView('idle');
              setSearchQuery('');
            }
          }
        }}
        onSubmit={handleSubmit}
        mode={mode}
        onChangeMode={(m) => {
          setMode(m);
          if (query.trim()) {
            if (m === 'ask') runAsk(query.trim());
            else if (m === 'search') runSearch(query.trim(), activeModality);
          }
        }}
        isStreaming={Boolean(activeReqId)}
        onCancelStream={handleCancelStream}
      />

      {activeView === 'idle' && (
        <div style={{ marginTop: '24px' }}>
          <AskPromptSuggestions onSelectPrompt={(p) => { setQuery(p); runAsk(p); }} />
        </div>
      )}

      {activeView === 'search' && (
        <div style={{ marginTop: '24px' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '16px' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: '12px' }}>
              <SearchModalityTabs activeModality={activeModality} onChange={(m) => { setActiveModality(m); runSearch(query, m); }} />
              {isSemanticPending && (
                <span style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>Refining semantic matches…</span>
              )}
            </div>
            <button
              onClick={() => runAsk(query)}
              style={{
                display: 'inline-flex',
                alignItems: 'center',
                gap: '6px',
                background: 'var(--color-surface)',
                border: '1px solid var(--color-hairline)',
                color: 'var(--color-text)',
                borderRadius: 'var(--radius-md)',
                padding: '6px 12px',
                fontSize: 'var(--text-xs)',
                cursor: 'pointer',
              }}
            >
              <Sparkles size={14} />
              Ask about results
            </button>
          </div>
          <SearchResultList
            primaryResults={primaryResults}
            relatedResults={relatedResults}
            selectedId={selectedId}
            highlightQuery={searchQuery}
            onSelect={(id) => setSelectedId(id, true)}
            onHover={lockCursor}
            onPreview={setPreviewItem}
            onPin={async (item) => {
              const saved = await pinMemoryItem(`${item.fileName}: ${item.snippet}`, item.fileName);
              if (saved) setToastMsg({ text: `Pinned "${item.fileName}" to memory.`, variant: 'success' });
            }}
          />
        </div>
      )}

      {activeView === 'ask' && askMessage && (
        <div style={{ marginTop: '32px' }}>
          <ChatMessageBubble
            message={askMessage}
            onOpenSource={openSourceFile}
            onPinAnswer={async (msg) => {
              const saved = await pinMemoryItem(msg.text.slice(0, 800), 'Home Ask');
              if (saved) setToastMsg({ text: 'Pinned answer to memory.', variant: 'success' });
            }}
          />
        </div>
      )}

      <SearchResultPreviewModal item={previewItem} highlightQuery={searchQuery} onClose={() => setPreviewItem(null)} onOpenSource={openSourceFile} />
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
