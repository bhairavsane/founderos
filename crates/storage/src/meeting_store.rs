use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use chrono::{TimeZone, Utc};
use founderos_domain::{
    ActionProofBundle, Asset, AssetStatus, CommitmentStatus, ContradictionAlert, MeetingPlatform,
    MeetingSegment, MeetingStatus, TrackedQuestion,
};
use rusqlite::{params, Connection};
use uuid::Uuid;

pub struct FinalizeMeetingInput<'a> {
    pub meeting_id: Uuid,
    pub ended_at: i64,
    pub status: MeetingStatus,
    pub private_md: &'a str,
    pub external_md: &'a str,
    pub contradictions: &'a [ContradictionAlert],
    pub unresolved: &'a [TrackedQuestion],
}

pub fn init_meeting_schema(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS meetings (
            id TEXT PRIMARY KEY, asset_id TEXT NOT NULL, title TEXT NOT NULL,
            platform TEXT NOT NULL, started_at INTEGER NOT NULL, ended_at INTEGER,
            status TEXT NOT NULL, private_dossier_md TEXT, external_recap_md TEXT,
            contradictions_json TEXT NOT NULL DEFAULT '[]',
            unresolved_questions_json TEXT NOT NULL DEFAULT '[]',
            FOREIGN KEY(asset_id) REFERENCES assets(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS meeting_segments (
            id TEXT PRIMARY KEY, meeting_id TEXT NOT NULL, chunk_id TEXT NOT NULL,
            speaker_channel TEXT NOT NULL, speaker_label TEXT NOT NULL,
            start_sec REAL NOT NULL, end_sec REAL NOT NULL, transcript TEXT NOT NULL,
            turn_latency_ms INTEGER, rms_energy_ratio REAL, advisory_json TEXT, keyframe_path TEXT,
            FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
         );
         CREATE TABLE IF NOT EXISTS meeting_commitments (
            id TEXT PRIMARY KEY, meeting_id TEXT NOT NULL, direction TEXT NOT NULL,
            owner_label TEXT NOT NULL, action_text TEXT NOT NULL, due_hint TEXT,
            status TEXT NOT NULL, slip_count INTEGER NOT NULL DEFAULT 0,
            attached_asset_ids_json TEXT NOT NULL DEFAULT '[]',
            attached_file_names_json TEXT NOT NULL DEFAULT '[]',
            staged_draft TEXT NOT NULL DEFAULT '',
            evidence_start_sec REAL NOT NULL, evidence_end_sec REAL NOT NULL,
            advisory_json TEXT, created_at INTEGER NOT NULL,
            FOREIGN KEY(meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
         );
         CREATE INDEX IF NOT EXISTS idx_meetings_started ON meetings(started_at DESC);
         CREATE INDEX IF NOT EXISTS idx_meeting_segs_mid ON meeting_segments(meeting_id, start_sec);
         CREATE INDEX IF NOT EXISTS idx_meeting_comm_mid ON meeting_commitments(meeting_id);
         CREATE INDEX IF NOT EXISTS idx_meeting_comm_status ON meeting_commitments(status);",
    )
    .map_err(|e| StorageError::Database(e.to_string()))
}

impl SqliteStorage {
    pub fn upsert_meeting_session(
        &self,
        meeting_id: Uuid,
        asset_id: Uuid,
        title: &str,
        platform: MeetingPlatform,
        started_at: i64,
        status: MeetingStatus,
    ) -> Result<(), StorageError> {
        let virtual_path = format!("founderos://meetings/{meeting_id}");
        let ts = Utc.timestamp_opt(started_at, 0).single().unwrap_or_else(Utc::now);
        let asset = Asset {
            id: asset_id,
            file_path: virtual_path,
            file_name: format!("{title}.meeting.md"),
            mime_type: "audio/wav".to_string(),
            file_size: 0,
            sha256: meeting_id.to_string(),
            created_at: ts,
            modified_at: ts,
            indexed_at: Some(ts),
            status: AssetStatus::Indexed,
            metadata: serde_json::json!({ "kind": "meeting", "platform": platform.as_str() }),
        };
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        Self::insert_asset_with(&tx, &asset)?;
        tx.execute(
            "INSERT INTO meetings (id, asset_id, title, platform, started_at, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET title=excluded.title, status=excluded.status",
            params![
                meeting_id.to_string(), asset_id.to_string(), title,
                platform.as_str(), started_at, status.as_str()
            ],
        )
        .map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
    }

    pub fn append_meeting_segment(
        &self,
        asset_id: Uuid,
        seg: &MeetingSegment,
        chunk_index: u32,
    ) -> Result<(), StorageError> {
        let adv_json = seg.advisory.as_ref().and_then(|a| serde_json::to_string(a).ok());
        let meta = serde_json::json!({
            "meeting_id": seg.meeting_id,
            "speaker": seg.speaker_label,
            "channel": seg.speaker_channel.as_str()
        });
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute(
            "INSERT INTO chunks (id, asset_id, chunk_index, modality, text_content, page_number, timestamp_start, timestamp_end, metadata, embed_status)
             VALUES (?1, ?2, ?3, 'audio', ?4, NULL, ?5, ?6, ?7, 'pending_embed')
             ON CONFLICT(id) DO UPDATE SET text_content=excluded.text_content, metadata=excluded.metadata",
            params![
                seg.chunk_id.to_string(), asset_id.to_string(), chunk_index,
                seg.transcript, seg.start_sec, seg.end_sec, meta.to_string()
            ],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute(
            "INSERT INTO chunks_fts (chunk_id, asset_id, content) VALUES (?1, ?2, ?3)",
            params![seg.chunk_id.to_string(), asset_id.to_string(), &seg.transcript],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.execute(
            "INSERT INTO meeting_segments (id, meeting_id, chunk_id, speaker_channel, speaker_label, start_sec, end_sec, transcript, turn_latency_ms, rms_energy_ratio, advisory_json, keyframe_path)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET transcript=excluded.transcript, advisory_json=excluded.advisory_json, keyframe_path=excluded.keyframe_path",
            params![
                seg.id.to_string(), seg.meeting_id.to_string(), seg.chunk_id.to_string(),
                seg.speaker_channel.as_str(), seg.speaker_label, seg.start_sec, seg.end_sec,
                seg.transcript, seg.turn_latency_ms.map(|v| v as i64), seg.rms_energy_ratio,
                adv_json, seg.keyframe_path
            ],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
    }

    pub fn finalize_meeting(&self, input: FinalizeMeetingInput<'_>) -> Result<(), StorageError> {
        let c_json = serde_json::to_string(input.contradictions).unwrap_or_else(|_| "[]".into());
        let q_json = serde_json::to_string(input.unresolved).unwrap_or_else(|_| "[]".into());
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        conn.execute(
            "UPDATE meetings SET ended_at=?2, status=?3, private_dossier_md=?4, external_recap_md=?5,
             contradictions_json=?6, unresolved_questions_json=?7 WHERE id=?1",
            params![
                input.meeting_id.to_string(), input.ended_at, input.status.as_str(),
                input.private_md, input.external_md, c_json, q_json
            ],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn upsert_meeting_commitments(&self, items: &[ActionProofBundle]) -> Result<(), StorageError> {
        if items.is_empty() { return Ok(()); }
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        for item in items {
            let asset_ids = serde_json::to_string(&item.attached_asset_ids).unwrap_or_else(|_| "[]".into());
            let file_names = serde_json::to_string(&item.attached_file_names).unwrap_or_else(|_| "[]".into());
            let adv = item.advisory.as_ref().and_then(|a| serde_json::to_string(a).ok());
            tx.execute(
                "INSERT INTO meeting_commitments (id, meeting_id, direction, owner_label, action_text, due_hint, status, slip_count, attached_asset_ids_json, attached_file_names_json, staged_draft, evidence_start_sec, evidence_end_sec, advisory_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET status=excluded.status, slip_count=excluded.slip_count,
                 attached_asset_ids_json=excluded.attached_asset_ids_json, attached_file_names_json=excluded.attached_file_names_json,
                 staged_draft=excluded.staged_draft, advisory_json=excluded.advisory_json",
                params![
                    item.id.to_string(), item.meeting_id.to_string(), item.direction.as_str(),
                    item.owner_label, item.action_text, item.due_hint, item.status.as_str(),
                    item.slip_count as i64, asset_ids, file_names, item.staged_draft,
                    item.evidence_start_sec, item.evidence_end_sec, adv, item.created_at
                ],
            ).map_err(|e| StorageError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))
    }

    pub fn resolve_commitment_status(&self, id: Uuid, status: CommitmentStatus) -> Result<bool, StorageError> {
        let conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let changed = conn.execute(
            "UPDATE meeting_commitments SET status = ?2 WHERE id = ?1",
            params![id.to_string(), status.as_str()],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(changed > 0)
    }

    pub fn incinerate_meeting_window(&self, meeting_id: Uuid, cutoff_start_sec: f64, now_sec: f64) -> Result<Vec<Uuid>, StorageError> {
        let mut conn = self.conn.lock().map_err(|e| StorageError::Database(e.to_string()))?;
        let tx = conn.transaction().map_err(|e| StorageError::Database(e.to_string()))?;
        let chunk_ids: Vec<String> = {
            let mut stmt = tx.prepare("SELECT chunk_id FROM meeting_segments WHERE meeting_id = ?1 AND end_sec >= ?2")
                .map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![meeting_id.to_string(), cutoff_start_sec], |r| r.get(0))
                .map_err(|e| StorageError::Database(e.to_string()))?;
            rows.filter_map(Result::ok).collect()
        };
        tx.execute("DELETE FROM meeting_segments WHERE meeting_id = ?1 AND end_sec >= ?2", params![meeting_id.to_string(), cutoff_start_sec])
            .map_err(|e| StorageError::Database(e.to_string()))?;
        for cid in &chunk_ids {
            tx.execute("DELETE FROM chunks_fts WHERE chunk_id = ?1", params![cid]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("DELETE FROM vectors WHERE chunk_id = ?1", params![cid]).map_err(|e| StorageError::Database(e.to_string()))?;
            tx.execute("DELETE FROM chunks WHERE id = ?1", params![cid]).map_err(|e| StorageError::Database(e.to_string()))?;
        }
        tx.execute(
            "INSERT INTO meeting_segments (id, meeting_id, chunk_id, speaker_channel, speaker_label, start_sec, end_sec, transcript)
             VALUES (?1, ?2, ?3, 'you', 'Redacted', ?4, ?5, '[Off-the-record segment incinerated by user]')",
            params![Uuid::new_v4().to_string(), meeting_id.to_string(), Uuid::new_v4().to_string(), cutoff_start_sec.max(0.0), now_sec.max(cutoff_start_sec)],
        ).map_err(|e| StorageError::Database(e.to_string()))?;
        tx.commit().map_err(|e| StorageError::Database(e.to_string()))?;
        Ok(chunk_ids.into_iter().filter_map(|s| Uuid::parse_str(&s).ok()).collect())
    }
}
