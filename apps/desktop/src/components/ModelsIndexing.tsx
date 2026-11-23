import React, { useState, useEffect } from 'react';
import { ModelConfigState } from '../types';
import {
  fetchModelStatus,
  listInstalledModels,
  downloadModel,
  cancelDownload,
  importOfflineModel,
  listenToDownloadProgress,
  InstalledModelInfo,
} from '../services/api';
import { fetchProjectorStatus, ProjectorInfo } from '../services/libraryApi';
import { EngineStatusCard } from './models/EngineStatusCard';
import { ModelWeightsCard } from './models/ModelWeightsCard';
import { HardwareProfileSelector, HardwareProfile } from './models/HardwareProfileSelector';
import { TechnicalDetailsDisclosure } from './models/TechnicalDetailsDisclosure';
import { Button } from './ui/Button';

export const ModelsIndexing: React.FC = () => {
  const [config, setConfig] = useState<ModelConfigState>({
    ollamaConnected: false,
    embeddingModel: 'Checking...',
    dimension: 768,
    chatModel: 'Checking...',
    isChatMultimodal: false,
    storageBudgetGb: 10.0,
    storageUsedGb: 0.0,
  });

  const [models, setModels] = useState<InstalledModelInfo[]>([]);
  const [downloading, setDownloading] = useState<string | null>(null);
  const [progress, setProgress] = useState<number>(0);
  const [progressText, setProgressText] = useState<string>('');
  const [projector, setProjector] = useState<ProjectorInfo>({
    file_name: 'mmproj-embeddinggemma-2-q8_0.gguf',
    is_installed: false,
    expected_path: 'models/mmproj-embeddinggemma-2-q8_0.gguf',
  });
  const [profile, setProfileState] = useState<HardwareProfile>(() => {
    return (localStorage.getItem('founderos_profile') as HardwareProfile) || 'standard';
  });

  const setProfile = (p: HardwareProfile) => {
    setProfileState(p);
    localStorage.setItem('founderos_profile', p);
  };

  useEffect(() => {
    fetchModelStatus().then(setConfig);
    listInstalledModels().then(setModels);
    fetchProjectorStatus().then(setProjector);

    let unlistenFn: (() => void) | null = null;
    listenToDownloadProgress((p) => {
      const pct = typeof p.percentage === 'number' && !isNaN(p.percentage) ? p.percentage : 0;
      setProgress(pct);
      const dl = typeof p.downloadedBytes === 'number' && !isNaN(p.downloadedBytes) ? p.downloadedBytes : 0;
      const tot = typeof p.totalBytes === 'number' && !isNaN(p.totalBytes) ? p.totalBytes : 0;
      const dlMb = (dl / (1024 * 1024)).toFixed(0);
      const totalMb = (tot / (1024 * 1024)).toFixed(0);
      const spd = typeof p.speedMbps === 'number' && !isNaN(p.speedMbps) && p.speedMbps > 0
        ? ` · ${p.speedMbps.toFixed(1)} MB/s`
        : '';
      setProgressText(`${dlMb} / ${totalMb} MB (${pct.toFixed(0)}%${spd})`);
      if (pct >= 100 || p.status === 'complete') {
        listInstalledModels().then(setModels);
      }
    }).then((fn) => {
      unlistenFn = fn;
    });

    return () => {
      if (unlistenFn) unlistenFn();
    };
  }, []);

  const handleDownload = async (modelName: string) => {
    setDownloading(modelName);
    setProgress(0);
    setProgressText('Connecting...');
    try {
      await downloadModel(modelName);
      setProgress(100);
      setProgressText('Complete');
      setTimeout(() => {
        setDownloading(null);
        setProgress(0);
        setProgressText('');
        listInstalledModels().then(setModels);
      }, 500);
    } catch (err) {
      setDownloading(null);
      setProgress(0);
      setProgressText('');
      const msg = err instanceof Error ? err.message : String(err);
      if (!msg.toLowerCase().includes('cancel')) {
        alert(`Model download failed: ${msg}`);
      }
      listInstalledModels().then(setModels);
    }
  };

  const handleCancel = async (modelName: string) => {
    try {
      await cancelDownload(modelName);
    } finally {
      setDownloading(null);
      setProgress(0);
      setProgressText('');
      listInstalledModels().then(setModels);
    }
  };

  const handleImport = async (modelName: string) => {
    const p = prompt(`Enter local file path to ${modelName} .gguf file:`);
    if (!p) return;
    try {
      await importOfflineModel(p, modelName);
      alert('Offline weights verified and imported.');
      listInstalledModels().then(setModels);
    } catch (e) {
      alert(`Import failed: ${e}`);
    }
  };

  const embeddingModalities = projector.is_installed
    ? 'Text, vision, and audio supported'
    : 'Text only (vision & audio projector not installed)';

  return (
    <div style={{ padding: 'var(--space-8)', maxWidth: '1100px', margin: '0 auto', width: '100%' }}>
      <div style={{ marginBottom: 'var(--space-6)' }}>
        <h1
          style={{
            fontSize: '28px',
            fontWeight: 600,
            color: 'var(--color-text)',
            letterSpacing: '-0.02em',
            margin: 0,
          }}
        >
          Models and settings
        </h1>
        <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', marginTop: '4px' }}>
          Local AI runtimes, weights, and inference configuration.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(320px, 1fr))', gap: 'var(--space-4)', marginBottom: 'var(--space-6)' }}>
        <EngineStatusCard
          category="Embedding engine"
          modelName="EmbeddingGemma 2"
          status={projector.is_installed ? 'Ready' : 'Text search only'}
          description="Generates private vectors for semantic document search."
          action={
            !projector.is_installed ? (
              <Button
                variant="primary"
                size="sm"
                onClick={() => handleDownload('mmproj-embeddinggemma-2-740m-f16')}
              >
                Add image and audio search (529 MB)
              </Button>
            ) : undefined
          }
        />
        <EngineStatusCard
          category="Chat engine"
          modelName="Llama 3.2 3B"
          status={models.some((m) => m.name.includes('llama') && m.installed) ? 'Ready' : 'Setup needed'}
          description="Conversational answers grounded in indexed files with citations."
          action={
            <Button
              variant="secondary"
              size="sm"
              onClick={() => alert('Chat engine is managed automatically on-demand.')}
            >
              Configure
            </Button>
          }
        />
      </div>

      <div style={{ marginBottom: 'var(--space-6)' }}>
        <ModelWeightsCard
          models={models}
          downloading={downloading}
          progress={progress}
          progressText={progressText}
          onDownload={handleDownload}
          onCancel={handleCancel}
          onImport={handleImport}
        />
      </div>

      <div style={{ marginBottom: 'var(--space-6)' }}>
        <HardwareProfileSelector profile={profile} onChange={setProfile} />
      </div>

      <TechnicalDetailsDisclosure
        projectorInstalled={projector.is_installed}
        projectorPath={projector.expected_path}
        initialOpen={typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('details') === 'open'}
      />
    </div>
  );
};
