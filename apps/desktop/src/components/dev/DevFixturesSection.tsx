import React, { useState } from 'react';
import { Card, Button, SegmentedControl, ListRow, Chip } from '../ui';
import { IndexingStatusPill } from '../IndexingStatusPill';
import {
  indexingRunningFixture, indexingPausedFixture, indexingErrorFixture, indexingIdleFixture,
  standardSearchResults, longTextSearchResults, standardAssets, errorAssets,
  generateSyntheticAssets, connectedModelConfig, disconnectedModelConfig,
  missingProjectorStatus, installedProjectorStatus,
} from '../../fixtures';

export const DevFixturesSection: React.FC = () => {
  const [indexState, setIndexState] = useState<'running' | 'paused' | 'error' | 'idle'>('running');
  const [searchState, setSearchState] = useState<'empty' | 'standard' | 'longText'>('standard');
  const [libState, setLibState] = useState<'empty' | 'standard' | 'error' | '17k'>('standard');
  const [modelConnected, setModelConnected] = useState(true);
  const [hasProjector, setHasProjector] = useState(false);
  const [syntheticCount, setSyntheticCount] = useState<number | null>(null);

  const activeProgress = indexState === 'running' ? indexingRunningFixture
    : indexState === 'paused' ? indexingPausedFixture
    : indexState === 'error' ? indexingErrorFixture
    : indexingIdleFixture;

  const currentSearchResults = searchState === 'empty' ? []
    : searchState === 'standard' ? standardSearchResults
    : longTextSearchResults;

  const handleGenerate17k = () => {
    setLibState('17k');
    const items = generateSyntheticAssets(17420, 820);
    setSyntheticCount(items.length);
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '24px' }}>
      <Card title="Indexing States Fixture">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <SegmentedControl
            options={[
              { value: 'running', label: 'Running (49%)' },
              { value: 'paused', label: 'Paused' },
              { value: 'error', label: 'Needs attention (3)' },
              { value: 'idle', label: 'Idle' },
            ]}
            value={indexState}
            onChange={(val) => setIndexState(val as typeof indexState)}
          />
          <div style={{ maxWidth: '280px', padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius-sm)' }}>
            <IndexingStatusPill fixtureProgress={activeProgress} initialOpen={false} />
          </div>
        </div>
      </Card>

      <Card title="Search Results Fixture (Modality & Long Text)">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <SegmentedControl
            options={[
              { value: 'empty', label: 'Empty' },
              { value: 'standard', label: 'Standard (3)' },
              { value: 'longText', label: 'Long Text & Unicode' },
            ]}
            value={searchState}
            onChange={(val) => setSearchState(val as typeof searchState)}
          />
          <div style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}>
            {currentSearchResults.length === 0 ? (
              <div style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-xs)', padding: '12px 0' }}>No results returned.</div>
            ) : (
              currentSearchResults.map((res) => (
                <ListRow
                  key={res.id}
                  title={res.fileName}
                  subtitle={res.snippet}
                  rightContent={<Chip>{res.modality}</Chip>}
                />
              ))
            )}
          </div>
        </div>
      </Card>

      <Card title="Library Virtualization & 17k Rows Stress Fixture">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <div style={{ display: 'flex', gap: '10px', alignItems: 'center' }}>
            <Button size="sm" variant={libState === 'standard' ? 'primary' : 'secondary'} onClick={() => { setLibState('standard'); setSyntheticCount(null); }}>Standard (5 files)</Button>
            <Button size="sm" variant={libState === 'empty' ? 'primary' : 'secondary'} onClick={() => { setLibState('empty'); setSyntheticCount(null); }}>Empty (0 files)</Button>
            <Button size="sm" variant={libState === 'error' ? 'primary' : 'secondary'} onClick={() => { setLibState('error'); setSyntheticCount(null); }}>Failed files</Button>
            <Button size="sm" variant={libState === '17k' ? 'primary' : 'secondary'} onClick={handleGenerate17k}>Generate 17,420 rows</Button>
          </div>
          {syntheticCount !== null && (
            <div style={{ color: 'var(--color-success)', fontSize: 'var(--text-xs)' }}>
              Successfully generated {syntheticCount.toLocaleString()} synthetic records across 820 directories.
            </div>
          )}
          <div style={{ maxHeight: '180px', overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: '4px' }}>
            {(libState === 'empty' ? [] : libState === 'error' ? errorAssets : standardAssets).map((asset) => (
              <ListRow
                key={asset.id}
                title={asset.fileName}
                subtitle={asset.filePath}
                rightContent={<span className="tabular" style={{ color: asset.status === 'failed' ? 'var(--color-warning)' : undefined }}>{asset.status}</span>}
              />
            ))}
          </div>
        </div>
      </Card>

      <Card title="Model & Multimodal Projector State Fixture">
        <div style={{ display: 'flex', flexDirection: 'column', gap: '12px' }}>
          <div style={{ display: 'flex', gap: '16px' }}>
            <Button size="sm" variant={modelConnected ? 'primary' : 'secondary'} onClick={() => setModelConnected(!modelConnected)}>
              Ollama: {modelConnected ? 'Connected' : 'Disconnected'}
            </Button>
            <Button size="sm" variant={hasProjector ? 'primary' : 'secondary'} onClick={() => setHasProjector(!hasProjector)}>
              Vision/Audio Projector: {hasProjector ? 'Installed' : 'Missing'}
            </Button>
          </div>
          <div style={{ fontSize: 'var(--text-xs)', color: 'var(--color-secondary)' }}>
            Active model: {(modelConnected ? connectedModelConfig : disconnectedModelConfig).embeddingModel} · Projector file: {(hasProjector ? installedProjectorStatus : missingProjectorStatus).fileName}
          </div>
        </div>
      </Card>
    </div>
  );
};
