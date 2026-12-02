import React, { useState, useEffect } from 'react';

export interface SkeletonProps {
  width?: string | number;
  height?: string | number;
  borderRadius?: string;
  delayMs?: number;
  className?: string;
  style?: React.CSSProperties;
}

export const Skeleton: React.FC<SkeletonProps> = ({
  width = '100%',
  height = '16px',
  borderRadius = 'var(--radius-sm)',
  delayMs = 180,
  style,
}) => {
  const [shouldRender, setShouldRender] = useState(delayMs === 0);

  useEffect(() => {
    if (delayMs === 0) return;
    const timer = setTimeout(() => setShouldRender(true), delayMs);
    return () => clearTimeout(timer);
  }, [delayMs]);

  if (!shouldRender) return null;

  return (
    <div
      aria-hidden="true"
      style={{
        width: typeof width === 'number' ? `${width}px` : width,
        height: typeof height === 'number' ? `${height}px` : height,
        borderRadius,
        background: 'rgba(255, 255, 255, 0.05)',
        animation: 'skeleton-pulse 1.8s ease-in-out infinite',
        ...style,
      }}
    />
  );
};
