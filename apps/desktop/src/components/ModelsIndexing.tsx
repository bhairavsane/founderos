import React, { useState, useEffect, useCallback } from 'react';
import {
  fetchModelStatus,
  listInstalledModels,
  downloadModel,
  cancelDownload,
  importOfflineModel,
  listenToDownloadProgress,
  InstalledModelInfo,
} from '../services/api';
import { fetchProjectorStatus, pickModelFile, ProjectorInfo } from '../services/libraryApi';
import { getHardwareProfile, setHardwareProfile } from '../services/memoryApi';
import { ModelConfigState } from '../types';
import { EngineStatusCard } from './models/EngineStatusCard';
import { ModelWeightsCard } from './models/ModelWeightsCard';
import { HardwareProfileSelector, HardwareProfile } from './models/HardwareProfileSelector';
import { TechnicalDetailsDisclosure } from './models/TechnicalDetailsDisclosure';
import { Button, Toast } from './ui';
import { ChatHealthPill } from './ui/ChatHealthPill';

interface ModelsIndexingProps {
  onModelConfigChanged?: () => void;
}

export const ModelsIndexing: React.FC<ModelsIndexingProps> = ({ onModelConfigChanged }) => {
  const [models, setModels] = useState<InstalledModelInfo[]>([]);
  const [modelStatus, setModelStatus] = useState<ModelConfigState | null>(null);
  const [downloading, setDownloading] = useState<string | null>(null);
  const [progress, setProgress] = useState<number>(0);
  const [progressText, setProgressText] = useState<string>('');
  const [toastMsg, setToastMsg] = useState<{ text: string; variant: 'info' | 'success' | 'warning' } | null>(null);
  const [projector, setProjector] = useState<ProjectorInfo>({
    file_name: 'mmproj-embeddinggemma-2-q8_0.gguf',
    is_installed: false,
    expected_path: 'models/mmproj-embeddinggemma-2-q8_0.gguf',
  });
  const [profile, setProfileState] = useState<HardwareProfile>('standard');

  const setProfile = async (p: HardwareProfile) => {
    setProfileState(p);
    try {
      const saved = await setHardwareProfile(p);
      setProfileState(saved);
      setToastMsg({ text: `Performance profile set to ${saved}.`, variant: 'success' });
    } catch (e) {
      setToastMsg({ text: `Failed to update profile: ${e instanceof Error ? e.message : String(e)}`, variant: 'warning' });
    }
  };

  const refreshAll = useCallback(() => {
    listInstalledModels().then(setModels).catch(() => {});
    fetchModelStatus().then(setModelStatus).catch(() => {});
    fetchProjectorStatus().then(setProjector).catch(() => {});
    getHardwareProfile().then(setProfileState).catch(() => {});
    onModelConfigChanged?.();
  }, [onModelConfigChanged]);

  useEffect(() => {
    refreshAll();
    let unlistenFn: (() => void) | null = null;
    listenToDownloadProgress((p) => {
      const pct = typeof p.percentage === 'number' && !isNaN(p.percentage) ? p.percentage : 0;
      setProgress(pct);
      const dl = typeof p.downloadedBytes === 'number' && !isNaN(p.downloadedBytes) ? p.downloadedBytes : 0;
      const tot = typeof p.totalBytes === 'number' && !isNaN(p.totalBytes) ? p.totalBytes : 0;
      const dlMb = (dl / (1024 * 1024)).toFixed(0);
      const totalMb = (tot / (1024 * 1024)).toFixed(0);
      const spd = typeof p.speedMbps === 'number' && !isNaN(p.speedMbps) && p.speedMbps > 0 ? ` · ${p.speedMbps.toFixed(1)} MB/s` : '';
      setProgressText(`${dlMb} / ${totalMb} MB (${pct.toFixed(0)}%${spd})`);
      if (pct >= 100 || p.status === 'complete') refreshAll();
    }).then((fn) => { unlistenFn = fn; });

    return () => { if (unlistenFn) unlistenFn(); };
  }, [refreshAll]);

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
        refreshAll();
      }, 500);
    } catch (err) {
      setDownloading(null);
      setProgress(0);
      setProgressText('');
      const msg = err instanceof Error ? err.message : String(err);
      if (!msg.toLowerCase().includes('cancel')) {
        setToastMsg({ text: `Model download failed: ${msg}`, variant: 'warning' });
      }
      refreshAll();
    }
  };

  const handleCancel = async (modelName: string) => {
    try {
      await cancelDownload(modelName);
    } finally {
      setDownloading(null);
      setProgress(0);
      setProgressText('');
      refreshAll();
    }
  };

  const handleImport = async (modelName: string) => {
    const chosen = await pickModelFile();
    if (!chosen) return;
    try {
      await importOfflineModel(chosen, modelName);
      setToastMsg({ text: `Imported offline weights for ${modelName}.`, variant: 'success' });
      refreshAll();
    } catch (e) {
      setToastMsg({ text: `Import failed: ${e instanceof Error ? e.message : String(e)}`, variant: 'warning' });
    }
  };

  const chatReady = Boolean(modelStatus?.ollamaConnected && modelStatus.availableChatModels.length > 0);

  return (
    <div style={{ padding: 'var(--space-8)', maxWidth: '1100px', margin: '0 auto', width: '100%' }}>
      <div style={{ marginBottom: 'var(--space-6)' }}>
        <h1 style={{ fontSize: '28px', fontWeight: 600, color: 'var(--color-text)', letterSpacing: '-0.02em', margin: 0 }}>
          Models and settings
        </h1>
        <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', marginTop: '4px' }}>
          Local AI runtimes, weights, and inference configuration.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(320px, 1fr))', gap: 'var(--space-4)', marginBottom: 'var(--space-6)' }}>
        <EngineStatusCard
          category="Embedding engine"
          modelName={modelStatus?.embeddingModel || 'EmbeddingGemma 2'}
          status={projector.is_installed ? 'Ready' : (modelStatus?.ollamaConnected ? 'Ready' : 'Text search only')}
          description="Generates private vectors for semantic document, image, audio, and video search."
          action={
            !projector.is_installed ? (
              <Button variant="primary" size="sm" onClick={() => handleDownload('mmproj-embeddinggemma-2-740m-f16')}>
                Add image, audio & video search (529 MB)
              </Button>
            ) : undefined
          }
        />
        <EngineStatusCard
          category="Chat engine"
          modelName={modelStatus?.chatModel || 'Checking Ollama...'}
          status={chatReady ? 'Ready' : 'Setup needed'}
          description="Conversational answers and summaries grounded in indexed files."
          action={<ChatHealthPill modelStatus={modelStatus} allowSelect onModelChanged={refreshAll} />}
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
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
