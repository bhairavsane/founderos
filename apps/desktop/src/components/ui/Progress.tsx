import React from 'react';

export interface ProgressProps {
  value: number; // 0 to 100
  max?: number;
  height?: number;
  variant?: 'default' | 'accent' | 'success';
}

export const Progress: React.FC<ProgressProps> = ({
  value,
  max = 100,
  height = 4,
  variant = 'accent',
}) => {
  const percentage = Math.min(100, Math.max(0, (value / max) * 100));

  const getBarColor = () => {
    switch (variant) {
      case 'success': return 'var(--color-success)';
      case 'default': return 'var(--color-text)';
      case 'accent':
      default:
        return 'var(--color-accent)';
    }
  };

  return (
    <div
      role="progressbar"
      aria-valuenow={value}
      aria-valuemin={0}
      aria-valuemax={max}
      style={{
        width: '100%',
        height: `${height}px`,
        background: 'var(--color-hairline)',
        borderRadius: `${height / 2}px`,
        overflow: 'hidden',
      }}
    >
      <div
        style={{
          width: `${percentage}%`,
          height: '100%',
          background: getBarColor(),
          borderRadius: `${height / 2}px`,
          transition: 'width var(--duration-ui) var(--ease-out)',
        }}
      />
    </div>
  );
};
