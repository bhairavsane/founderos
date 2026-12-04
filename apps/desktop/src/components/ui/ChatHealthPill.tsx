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
        padding: '5px 12px',
        borderRadius: 'var(--radius-full)',
        background: 'var(--color-surface)',
        border: '1px solid var(--color-hairline)',
        boxShadow: '0 2px 8px rgba(17, 19, 23, 0.03)',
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
          background: isReady ? 'var(--color-success-dot)' : connected ? 'var(--color-warning)' : 'var(--color-danger)',
          flexShrink: 0,
        }}
      />
      <span style={{ color: 'var(--color-text)', fontWeight: 500 }}>
        {isReady ? 'Chat ready' : connected ? 'No chat model' : 'Local AI offline'}
      </span>
      {allowSelect && isReady && models.length > 0 ? (
        <select
          aria-label="Active chat model"
          value={models.includes(active) ? active : models[0]}
          onChange={(e) => handleSelect(e.target.value)}
          style={{
            background: 'var(--color-panel)',
            color: 'var(--color-text)',
            border: 'none',
            borderRadius: 'var(--radius-full)',
            padding: '2px 8px',
            fontSize: '11px',
            cursor: 'pointer',
            outline: 'none',
          }}
        >
          {models.map((m) => (
            <option key={m} value={m} style={{ background: 'var(--color-surface)', color: 'var(--color-text)' }}>
              {m}
            </option>
          ))}
        </select>
      ) : (
        <span style={{ fontSize: '11px', color: 'var(--color-secondary)' }}>
          {modelStatus ? active : 'connecting...'}
        </span>
      )}
    </div>
  );
};
