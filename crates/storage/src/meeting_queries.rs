use crate::error::StorageError;
use crate::sqlite::SqliteStorage;
use founderos_domain::{
    ActionProofBundle, BrainLoadFlashcard, CommitmentDirection, CommitmentStatus, MeetingDossier,
    MeetingPlatform, MeetingSegment, MeetingStatus, MeetingSummaryRow, SpeakerChannel,
};
use rusqlite::params;
use uuid::Uuid;

fn parse_segment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MeetingSegment> {
    let adv_str: Option<String> = row.get(9)?;
    Ok(MeetingSegment {
        id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
        meeting_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
        chunk_id: Uuid::parse_str(&row.get::<_, String>(2)?).unwrap_or_default(),
        speaker_channel: SpeakerChannel::from_db_str(&row.get::<_, String>(3)?),
        speaker_label: row.get(4)?,
        start_sec: row.get(5)?,
        end_sec: row.get(6)?,
        transcript: row.get(7)?,
        turn_latency_ms: row.get::<_, Option<i64>>(8)?.map(|v| v.max(0) as u32),
        rms_energy_ratio: row.get(10)?,
        advisory: adv_str.and_then(|s| serde_json::from_str(&s).ok()),
        keyframe_path: row.get(11)?,
    })
}

fn parse_commitment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ActionProofBundle> {
    let asset_ids_str: String = row.get(8)?;
    let file_names_str: String = row.get(9)?;
    let adv_str: Option<String> = row.get(13)?;
    Ok(ActionProofBundle {
        id: Uuid::parse_str(&row.get::<_, String>(0)?).unwrap_or_default(),
        meeting_id: Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
        direction: CommitmentDirection::from_db_str(&row.get::<_, String>(2)?),
        owner_label: row.get(3)?,
        action_text: row.get(4)?,
        due_hint: row.get(5)?,
        status: CommitmentStatus::from_db_str(&row.get::<_, String>(6)?),
        slip_count: row.get::<_, i64>(7)?.max(0) as u32,
        attached_asset_ids: serde_json::from_str(&asset_ids_str).unwrap_or_default(),
        attached_file_names: serde_json::from_str(&file_names_str).unwrap_or_default(),
        staged_draft: row.get(10)?,
        evidence_start_sec: row.get(11)?,
        evidence_end_sec: row.get(12)?,
        advisory: adv_str.and_then(|s| serde_json::from_str(&s).ok()),
        created_at: row.get(14)?,
    })
}

impl SqliteStorage {
    pub fn list_meetings(&self, limit: usize) -> Result<Vec<MeetingSummaryRow>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(
                "SELECT m.id, m.asset_id, m.title, m.platform, m.started_at, m.ended_at, m.status,
                        m.contradictions_json,
                        (SELECT COUNT(*) FROM meeting_commitments c WHERE c.meeting_id = m.id) as c_count
                 FROM meetings m ORDER BY m.started_at DESC LIMIT ?1",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![limit as i64], |r| {
                let c_json: String = r.get(7)?;
                let cont_count = serde_json::from_str::<Vec<serde_json::Value>>(&c_json).map(|v| v.len()).unwrap_or(0);
                Ok(MeetingSummaryRow {
                    id: Uuid::parse_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                    asset_id: Uuid::parse_str(&r.get::<_, String>(1)?).unwrap_or_default(),
                    title: r.get(2)?,
                    platform: MeetingPlatform::from_db_str(&r.get::<_, String>(3)?),
                    started_at: r.get(4)?,
                    ended_at: r.get(5)?,
                    status: MeetingStatus::from_db_str(&r.get::<_, String>(6)?),
                    commitment_count: r.get::<_, i64>(8)?.max(0) as usize,
                    contradiction_count: cont_count,
                })
            }).map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }

    pub fn get_meeting_dossier(&self, meeting_id: Uuid) -> Result<Option<MeetingDossier>, StorageError> {
        self.with_reader(|conn| {
            let mid = meeting_id.to_string();
            let row_res = conn.query_row(
                "SELECT id, asset_id, title, platform, started_at, ended_at, status,
                        private_dossier_md, external_recap_md, contradictions_json, unresolved_questions_json
                 FROM meetings WHERE id = ?1",
                params![&mid],
                |r| Ok((
                    r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<i64>>(5)?,
                    r.get::<_, String>(6)?, r.get::<_, Option<String>>(7)?, r.get::<_, Option<String>>(8)?,
                    r.get::<_, String>(9)?, r.get::<_, String>(10)?,
                )),
            );
            let Ok(m) = row_res else { return Ok(None); };
            let mut seg_stmt = conn.prepare(
                "SELECT id, meeting_id, chunk_id, speaker_channel, speaker_label, start_sec, end_sec,
                        transcript, turn_latency_ms, advisory_json, rms_energy_ratio, keyframe_path
                 FROM meeting_segments WHERE meeting_id = ?1 ORDER BY start_sec ASC",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let segments = seg_stmt.query_map(params![&mid], parse_segment_row)
                .map_err(|e| StorageError::Database(e.to_string()))?.filter_map(Result::ok).collect();
            let mut comm_stmt = conn.prepare(
                "SELECT id, meeting_id, direction, owner_label, action_text, due_hint, status, slip_count,
                        attached_asset_ids_json, attached_file_names_json, staged_draft, evidence_start_sec,
                        evidence_end_sec, advisory_json, created_at
                 FROM meeting_commitments WHERE meeting_id = ?1 ORDER BY created_at ASC",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let commitments = comm_stmt.query_map(params![&mid], parse_commitment_row)
                .map_err(|e| StorageError::Database(e.to_string()))?.filter_map(Result::ok).collect();
            Ok(Some(MeetingDossier {
                id: Uuid::parse_str(&m.0).unwrap_or_default(),
                asset_id: Uuid::parse_str(&m.1).unwrap_or_default(),
                title: m.2,
                platform: MeetingPlatform::from_db_str(&m.3),
                started_at: m.4, ended_at: m.5,
                status: MeetingStatus::from_db_str(&m.6),
                private_dossier_md: m.7, external_recap_md: m.8,
                segments,
                contradictions: serde_json::from_str(&m.9).unwrap_or_default(),
                commitments,
                unresolved_questions: serde_json::from_str(&m.10).unwrap_or_default(),
            }))
        })
    }

    pub fn list_open_commitments(&self, limit: usize) -> Result<Vec<ActionProofBundle>, StorageError> {
        self.with_reader(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, meeting_id, direction, owner_label, action_text, due_hint, status, slip_count,
                        attached_asset_ids_json, attached_file_names_json, staged_draft, evidence_start_sec,
                        evidence_end_sec, advisory_json, created_at
                 FROM meeting_commitments WHERE status IN ('open', 'drifted')
                 ORDER BY slip_count DESC, created_at DESC LIMIT ?1",
            ).map_err(|e| StorageError::Database(e.to_string()))?;
            let rows = stmt.query_map(params![limit as i64], parse_commitment_row)
                .map_err(|e| StorageError::Database(e.to_string()))?;
            Ok(rows.filter_map(Result::ok).collect())
        })
    }

    pub fn build_precall_brain_load(&self, title_hint: &str, now_epoch: i64) -> Result<BrainLoadFlashcard, StorageError> {
        let meetings = self.list_meetings(12)?;
        let open = self.list_open_commitments(32)?;
        let prev_sealed_note = meetings.first().and_then(|m| {
            m.ended_at.filter(|end| now_epoch.saturating_sub(*end) <= 300).map(|_| {
                format!("Previous call '{}' sealed ({} action proofs ready)", m.title, m.commitment_count)
            })
        });
        let hint_low = title_hint.to_ascii_lowercase();
        let matched = meetings.iter().find(|m| !hint_low.is_empty() && m.title.to_ascii_lowercase().contains(&hint_low))
            .or_else(|| meetings.first());
        let mut last_outcome = matched.and_then(|m| self.get_meeting_dossier(m.id).ok().flatten())
            .and_then(|d| d.external_recap_md)
            .map(|md| md.lines().find(|l| !l.trim().is_empty() && !l.starts_with('#')).unwrap_or("").chars().take(120).collect::<String>())
            .filter(|s| !s.is_empty());
        if !title_hint.trim().is_empty() {
            if let Ok(hits) = self.search_fts(title_hint, 2) {
                if let Some((_, _, _, snip)) = hits.into_iter().next() {
                    let clean: String = snip.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect();
                    if !clean.is_empty() {
                        last_outcome = Some(match last_outcome {
                            Some(prev) => format!("{prev} · Vault: {clean}"),
                            None => format!("Vault context: {clean}"),
                        });
                    }
                }
            }
        }
        let open_by_me = open.iter().filter(|c| c.direction == CommitmentDirection::OutboundByMe).count();
        let open_to_me = open.iter().filter(|c| c.direction == CommitmentDirection::InboundToMe).count();
        let drifted: Vec<String> = open.iter()
            .filter(|c| c.status == CommitmentStatus::Drifted || c.slip_count > 0)
            .take(3).map(|c| format!("{} ({}x slipped)", c.action_text, c.slip_count.max(1))).collect();
        Ok(BrainLoadFlashcard {
            previous_sealed_note: prev_sealed_note,
            last_meeting_title: matched.map(|m| m.title.clone()),
            last_outcome,
            open_by_me, open_to_me,
            drifted_count: open.iter().filter(|c| c.status == CommitmentStatus::Drifted || c.slip_count > 0).count(),
            top_drifted_items: drifted,
        })
    }
}
