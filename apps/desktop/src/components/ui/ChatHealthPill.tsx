import React from 'react';
import { ModelConfigState } from '../../types';
import { setPreferredChatModel } from '../../services/api';

interface ChatHealthPillProps {
  modelStatus: ModelConfigState | null;
  allowSelect?: boolean;
  onModelChanged?: () => void;
}

export const ChatHealthPill: React.FC<ChatHealthPillProps> = ({
  modelStatus,
  allowSelect = false,
  onModelChanged,
}) => {
  const connected = Boolean(modelStatus?.ollamaConnected);
  const models = modelStatus?.availableChatModels ?? [];
  const active = modelStatus?.chatModel || 'Checking...';
  const isReady = connected && models.length > 0;

  const handleSelect = async (val: string) => {
    await setPreferredChatModel(val || null);
    onModelChanged?.();
  };

  return (
    <div
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: '8px',
        padding: '4px 10px',
        borderRadius: 'var(--radius-full)',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        fontSize: '12px',
        color: 'var(--color-secondary)',
      }}
    >
      <span
        aria-hidden="true"
        style={{
          width: '7px',
          height: '7px',
          borderRadius: '50%',
          background: isReady ? 'var(--color-success)' : connected ? 'var(--color-warning)' : 'var(--color-danger)',
          boxShadow: isReady ? '0 0 6px rgba(16, 185, 129, 0.45)' : 'none',
          flexShrink: 0,
        }}
      />
      <span style={{ color: 'var(--color-text)', fontWeight: 500 }}>
        {isReady ? 'Chat ready' : connected ? 'No chat model' : 'Ollama offline'}
      </span>
      {allowSelect && isReady && models.length > 0 ? (
        <select
          aria-label="Active chat model"
          value={models.includes(active) ? active : models[0]}
          onChange={(e) => handleSelect(e.target.value)}
          style={{
            background: 'var(--color-panel)',
            color: 'var(--color-text)',
            border: '1px solid var(--color-hairline)',
            borderRadius: 'var(--radius-sm)',
            padding: '2px 6px',
            fontSize: '11px',
            fontFamily: 'var(--font-mono)',
            cursor: 'pointer',
            outline: 'none',
          }}
        >
          {models.map((m) => (
            <option key={m} value={m} style={{ background: 'var(--color-panel)', color: 'var(--color-text)' }}>
              {m}
            </option>
          ))}
        </select>
      ) : (
        <span style={{ fontFamily: 'var(--font-mono)', fontSize: '11px' }}>
          {modelStatus ? active : 'connecting...'}
        </span>
      )}
    </div>
  );
};
