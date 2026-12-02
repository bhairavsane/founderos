import React, { useEffect, useRef, useState } from 'react';
import { SearchResultItem, SourceChunk } from '../types.ts';
import { askStream, cancelAsk, openSourceFile } from '../services/api';
import { isRefusalResponse, SplitTokenBuffer, stripOrphanCitations } from '../services/citationParser';
import { MarkdownContent } from '../utils/markdownLines';

interface HUDAskPanelProps {
  query: string;
  pinnedHit: SearchResultItem | null;
  submitSeq?: number;
}

export function buildPinnedAskPrompt(question: string, pinnedHit: SearchResultItem | null): string {
  const q = question.trim();
  if (!pinnedHit) return q;
  const snippet = pinnedHit.snippet.trim().slice(0, 320);
  const pageTag = pinnedHit.timestampOrPage ? ` [${pinnedHit.timestampOrPage}]` : '';
  const contextHeader = `Focused file: ${pinnedHit.fileName}${pageTag} (${pinnedHit.filePath})${snippet ? `\nRelevant excerpt: "${snippet}"` : ''}`;
  return q ? `${contextHeader}\n\nQuestion: ${q}` : `Summarize and explain the key points in ${pinnedHit.fileName}.\n\n${contextHeader}`;
}

export const HUDAskPanel: React.FC<HUDAskPanelProps> = ({ query, pinnedHit, submitSeq = 0 }) => {
  const [answer, setAnswer] = useState('');
  const [sources, setSources] = useState<SourceChunk[]>([]);
  const [activeReqId, setActiveReqId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const activeReqRef = useRef<string | null>(null);
  const lastSeqRef = useRef(submitSeq);

  useEffect(() => () => {
    if (activeReqRef.current) void cancelAsk(activeReqRef.current);
  }, []);

  const handleAsk = async () => {
    const prompt = buildPinnedAskPrompt(query, pinnedHit);
    if (!prompt || activeReqRef.current) return;
    const reqId = `hud-ask-${Date.now()}`;
    const tokenBuffer = new SplitTokenBuffer();
    activeReqRef.current = reqId;
    setAnswer('');
    setSources([]);
    setErrorMsg(null);
    setActiveReqId(reqId);

    await askStream(reqId, prompt, (event) => {
      if (event.type === 'sources') setSources(event.chunks);
      else if (event.type === 'token') setAnswer((prev) => prev + tokenBuffer.processToken(event.text));
      else if (event.type === 'done') {
        setAnswer((prev) => prev + tokenBuffer.flush());
        activeReqRef.current = null;
        setActiveReqId(null);
      } else if (event.type === 'error') {
        setErrorMsg(event.message);
        activeReqRef.current = null;
        setActiveReqId(null);
      }
    });
  };

  useEffect(() => {
    if (submitSeq !== lastSeqRef.current) {
      lastSeqRef.current = submitSeq;
      void handleAsk();
    }
  }, [submitSeq]);

  useEffect(() => {
    if ((query.trim() || pinnedHit) && !answer && !activeReqRef.current) {
      void handleAsk();
    }
  }, []);

  return (
    <div style={{ flex: 1, display: 'flex', flexDirection: 'column', gap: '12px', padding: '16px 20px', overflowY: 'auto' }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '12px' }}>
        <span style={{ fontSize: '12px', color: '#5A606D' }}>
          {pinnedHit
            ? `Focused on ${pinnedHit.fileName}`
            : 'Answers use only your local files with citations'}
        </span>
        {activeReqId ? (
          <button
            type="button"
            onClick={() => {
              void cancelAsk(activeReqId);
              setActiveReqId(null);
            }}
            style={{ padding: '5px 14px', borderRadius: '999px', border: 'none', background: '#DC2626', color: '#fff', fontSize: '12px', fontWeight: 500, cursor: 'pointer' }}
          >
            Stop
          </button>
        ) : (
          <button
            type="button"
            disabled={!query.trim() && !pinnedHit}
            onClick={() => void handleAsk()}
            style={{
              padding: '5px 14px',
              borderRadius: '999px',
              border: 'none',
              background: query.trim() || pinnedHit ? '#111317' : 'rgba(17, 19, 23, 0.12)',
              color: query.trim() || pinnedHit ? '#FFFFFF' : '#7C8392',
              fontSize: '12px',
              fontWeight: 500,
              cursor: query.trim() || pinnedHit ? 'pointer' : 'not-allowed',
            }}
          >
            Ask AI
          </button>
        )}
      </div>

      {errorMsg && (
        <div style={{ padding: '10px 14px', borderRadius: '14px', background: '#FEE2E2', color: '#DC2626', fontSize: '12px' }}>
          {errorMsg}
        </div>
      )}

      {answer ? (
        <div className="hud-glass-card" style={{ padding: '14px 16px', fontSize: '13px', lineHeight: 1.6, color: '#111317' }}>
          <MarkdownContent
            text={isRefusalResponse(answer) ? stripOrphanCitations(answer) : answer}
            sources={isRefusalResponse(answer) ? [] : sources}
            onOpenSource={openSourceFile}
            onHoverChunk={() => {}}
          />
        </div>
      ) : (
        <div style={{ fontSize: '12.5px', color: '#5A606D', padding: '18px 0', display: 'flex', alignItems: 'center', gap: '10px' }}>
          {activeReqId ? (
            <>
              <span style={{ width: '14px', height: '14px', borderRadius: '50%', border: '2px solid rgba(56, 178, 154, 0.25)', borderTopColor: '#177A65', display: 'inline-block', animation: 'spin 0.8s linear infinite' }} />
              <span style={{ fontWeight: 500 }}>Thinking…</span>
            </>
          ) : (
            <span>Type a question above and click Ask AI (or press Esc to close).</span>
          )}
        </div>
      )}

      {!activeReqId && !isRefusalResponse(answer) && sources.length > 0 && (
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px', paddingTop: '8px', borderTop: '1px solid rgba(17, 19, 23, 0.06)' }}>
          {sources.slice(0, 6).map((src, idx) => (
            <button
              key={src.chunkId}
              type="button"
              title={src.excerpt}
              onClick={() => void openSourceFile(src.filePath)}
              style={{ fontSize: '11px', padding: '4px 10px', borderRadius: '999px', background: '#FFFFFF', color: '#111317', border: '1px solid rgba(17, 19, 23, 0.08)', cursor: 'pointer', display: 'inline-flex', alignItems: 'center', gap: '4px' }}
            >
              <span style={{ color: '#177A65', fontWeight: 600 }}>[{idx + 1}]</span>
              <span>{src.displayName}</span>
              {src.pageNumber ? <span style={{ color: '#5A606D' }}>p.{src.pageNumber}</span> : null}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};
