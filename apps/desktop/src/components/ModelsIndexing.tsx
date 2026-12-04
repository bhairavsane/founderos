import React, { useState, useEffect, useCallback } from 'react';
import {
  fetchModelStatus,
  listInstalledModels,
  downloadModel,
  cancelDownload,
  importOfflineModel,
  deleteInstalledModel,
  listenToDownloadProgress,
  InstalledModelInfo,
} from '../services/api';
import { downloadSttModel, listSttModels } from '../services/meetingApi';
import { fetchProjectorStatus, pickModelFile, ProjectorInfo } from '../services/libraryApi';
import { getHardwareProfile, setHardwareProfile } from '../services/memoryApi';
import { ModelConfigState } from '../types';
import { EngineStatusCard } from './models/EngineStatusCard';
import { ModelWeightsCard } from './models/ModelWeightsCard';
import { HardwareProfileSelector, HardwareProfile } from './models/HardwareProfileSelector';
import { ShortcutStatusCard } from './models/ShortcutStatusCard';
import { TechnicalDetailsDisclosure } from './models/TechnicalDetailsDisclosure';
import { getModelCategory, getFriendlyModelName } from './models/ModelDownloadRow';
import { Button, Dialog, Toast } from './ui';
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
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [confirmDeleteModel, setConfirmDeleteModel] = useState<InstalledModelInfo | null>(null);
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
      setToastMsg({ text: `Performance mode set to ${saved}.`, variant: 'success' });
    } catch (e) {
      setToastMsg({ text: `Failed to update mode: ${e instanceof Error ? e.message : String(e)}`, variant: 'warning' });
    }
  };

  const refreshAll = useCallback(() => {
    Promise.all([listInstalledModels(), listSttModels()])
      .then(([base, stt]) => setModels([...base, ...stt]))
      .catch(() => {});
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
      if (tot === 0 && p.status && p.status !== 'downloading' && p.status !== 'complete') {
        setProgressText(p.status);
      } else {
        setProgressText(`${dlMb} / ${totalMb} MB (${pct.toFixed(0)}%${spd})`);
      }
      if (pct >= 100 || p.status === 'complete') refreshAll();
    }).then((fn) => { unlistenFn = fn; });

    return () => { if (unlistenFn) unlistenFn(); };
  }, [refreshAll]);

  const handleDownload = async (modelName: string) => {
    setDownloading(modelName);
    setDownloadError(null);
    setProgress(0);
    setProgressText('Checking disk space & connecting...');
    try {
      if (getModelCategory(modelName) === 'transcription') {
        await downloadSttModel(modelName);
      } else {
        await downloadModel(modelName);
      }
      setProgress(100);
      setProgressText('Complete');
      setTimeout(() => {
        setDownloading(null);
        setProgress(0);
        setProgressText('');
        refreshAll();
      }, 450);
    } catch (err) {
      setDownloading(null);
      setProgress(0);
      setProgressText('');
      const msg = err instanceof Error ? err.message : String(err);
      if (!msg.toLowerCase().includes('cancel')) {
        setDownloadError(msg);
        setToastMsg({ text: msg, variant: 'warning' });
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
      setToastMsg({ text: `Imported offline model ${modelName}.`, variant: 'success' });
      refreshAll();
    } catch (e) {
      setToastMsg({ text: `Import failed: ${e instanceof Error ? e.message : String(e)}`, variant: 'warning' });
    }
  };

  const requestDelete = (modelName: string) => {
    const found = models.find((m) => m.name === modelName) ?? null;
    if (found) setConfirmDeleteModel(found);
  };

  const handleConfirmDelete = async () => {
    if (!confirmDeleteModel) return;
    const target = confirmDeleteModel;
    const label = getFriendlyModelName(target.name);
    setConfirmDeleteModel(null);
    try {
      await deleteInstalledModel(target.name);
      setToastMsg({ text: `${label} was removed from your local disk.`, variant: 'success' });
      refreshAll();
    } catch (e) {
      setToastMsg({ text: `Failed to remove ${label}: ${e instanceof Error ? e.message : String(e)}`, variant: 'warning' });
    }
  };

  const chatReady = Boolean(modelStatus?.ollamaConnected && modelStatus.availableChatModels.length > 0);
  const embedMissing = Boolean(modelStatus?.embeddingModel?.includes('not installed'));

  return (
    <div style={{ padding: '36px 44px', maxWidth: '1080px', margin: '0 auto', width: '100%' }}>
      <div style={{ marginBottom: '24px' }}>
        <h1 style={{ fontSize: '34px', fontWeight: 400, color: 'var(--color-text)', letterSpacing: '-0.03em', margin: 0 }}>
          <span style={{ fontWeight: 300, color: 'var(--color-secondary)' }}>Models &amp;</span>{' '}
          <span style={{ fontWeight: 500 }}>settings</span>
        </h1>
        <p style={{ color: 'var(--color-secondary)', fontSize: 'var(--text-sm)', marginTop: '6px' }}>
          Manage your offline indexing, chat, and transcription models. Downloaded once, stored on your computer.
        </p>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(320px, 1fr))', gap: '16px', marginBottom: '20px' }}>
        <EngineStatusCard
          category="Search engine"
          modelName={modelStatus?.embeddingModel || 'EmbeddingGemma 2'}
          status={projector.is_installed ? 'Ready' : (modelStatus?.ollamaConnected ? 'Ready' : 'Text search only')}
          description="Powers instant search across your documents, screenshots, voice notes, and videos."
          action={
            embedMissing ? (
              <Button variant="primary" size="sm" onClick={() => handleDownload('embeddinggemma-2-740m-q8_0')}>
                Download EmbeddingGemma 2 (295 MB)
              </Button>
            ) : !projector.is_installed ? (
              <Button variant="primary" size="sm" onClick={() => handleDownload('mmproj-embeddinggemma-2-740m-f16')}>
                Enable image, audio &amp; video search (529 MB)
              </Button>
            ) : undefined
          }
        />
        <EngineStatusCard
          category="Answer engine"
          modelName={modelStatus?.chatModel || 'Checking local AI...'}
          status={chatReady ? 'Ready' : 'Setup needed'}
          description="Summarizes and answers questions using only your own files and call notes."
          action={<ChatHealthPill modelStatus={modelStatus} allowSelect onModelChanged={refreshAll} />}
        />
      </div>

      <div style={{ marginBottom: '20px' }}>
        <ShortcutStatusCard />
      </div>

      <div style={{ marginBottom: '20px' }}>
        <ModelWeightsCard
          models={models}
          downloading={downloading}
          progress={progress}
          progressText={progressText}
          downloadError={downloadError}
          onDismissError={() => setDownloadError(null)}
          onDownload={handleDownload}
          onCancel={handleCancel}
          onImport={handleImport}
          onDelete={requestDelete}
        />
      </div>

      <div style={{ marginBottom: '20px' }}>
        <HardwareProfileSelector profile={profile} onChange={setProfile} />
      </div>

      <TechnicalDetailsDisclosure
        projectorInstalled={projector.is_installed}
        projectorPath={projector.expected_path}
        initialOpen={typeof window !== 'undefined' && new URLSearchParams(window.location.search).get('details') === 'open'}
      />
      <Dialog
        isOpen={Boolean(confirmDeleteModel)}
        onClose={() => setConfirmDeleteModel(null)}
        title={confirmDeleteModel ? `Remove ${getFriendlyModelName(confirmDeleteModel.name)}?` : 'Remove model?'}
        description={confirmDeleteModel
          ? `This will permanently delete this model (~${(confirmDeleteModel.sizeBytes / (1024 * 1024)).toFixed(0)} MB) from your local disk. This cannot be undone, though you can re-download it anytime.`
          : ''}
        confirmLabel="Yes, remove"
        cancelLabel="Cancel"
        isDestructive
        onConfirm={() => void handleConfirmDelete()}
      />
      {toastMsg && <Toast message={toastMsg.text} variant={toastMsg.variant} onDismiss={() => setToastMsg(null)} />}
    </div>
  );
};
