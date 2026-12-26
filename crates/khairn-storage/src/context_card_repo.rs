use khairn_domain::{
    CardId, Citation, CitationId, CitationOwnerKind, CitationSourceKind, ContextCard,
    ContextCardRepository, MeetingId, StorageError,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::db::StorageDb;

fn parse_source_kind(raw: &str) -> CitationSourceKind {
    match raw {
        "transcriptSegment" => CitationSourceKind::TranscriptSegment,
        _ => CitationSourceKind::KnowledgeChunk,
    }
}

fn source_kind_str(kind: CitationSourceKind) -> &'static str {
    match kind {
        CitationSourceKind::TranscriptSegment => "transcriptSegment",
        CitationSourceKind::KnowledgeChunk => "knowledgeChunk",
    }
}

fn load_citations_for_card(
    conn: &Connection,
    card_id: &str,
) -> Result<Vec<Citation>, StorageError> {
    let mut stmt = conn
        .prepare(
            "SELECT id, source_kind, source_id, span, quote_excerpt
             FROM citations
             WHERE owner_kind = ?1 AND owner_id = ?2
             ORDER BY id",
        )
        .map_err(|err| StorageError::Database(format!("prepare card citations: {err}")))?;

    let rows = stmt
        .query_map(
            params![CitationOwnerKind::ContextCard.as_str(), card_id],
            |row| {
                let id_raw: String = row.get(0)?;
                let kind_raw: String = row.get(1)?;
                Ok(Citation {
                    id: CitationId::try_from_str(&id_raw).unwrap_or_default(),
                    source_kind: parse_source_kind(&kind_raw),
                    source_id: row.get(2)?,
                    span: row.get(3)?,
                    quote_excerpt: row.get(4)?,
                })
            },
        )
        .map_err(|err| StorageError::Database(format!("query card citations: {err}")))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|err| StorageError::Database(format!("map card citation: {err}")))
}

impl ContextCardRepository for StorageDb {
    fn save_context_card(&self, card: &ContextCard) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let tx = conn
                .transaction()
                .map_err(|err| StorageError::Database(format!("begin save card tx: {err}")))?;

            tx.execute(
                "INSERT INTO context_cards
                 (id, meeting_id, title, summary, pinned, dismissed, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   title = excluded.title,
                   summary = excluded.summary,
                   pinned = excluded.pinned,
                   dismissed = excluded.dismissed",
                params![
                    card.id.as_str(),
                    card.meeting_id.as_str(),
                    card.title,
                    card.summary,
                    i64::from(card.pinned),
                    i64::from(card.dismissed),
                    card.created_at_ms,
                ],
            )
            .map_err(|err| StorageError::Database(format!("save context card: {err}")))?;

            tx.execute(
                "DELETE FROM citations WHERE owner_kind = ?1 AND owner_id = ?2",
                params![CitationOwnerKind::ContextCard.as_str(), card.id.as_str()],
            )
            .map_err(|err| StorageError::Database(format!("clear card citations: {err}")))?;

            for citation in &card.citations {
                tx.execute(
                    "INSERT INTO citations
                     (id, owner_kind, owner_id, source_kind, source_id, span, quote_excerpt)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        citation.id.as_str(),
                        CitationOwnerKind::ContextCard.as_str(),
                        card.id.as_str(),
                        source_kind_str(citation.source_kind),
                        citation.source_id,
                        citation.span,
                        citation.quote_excerpt,
                    ],
                )
                .map_err(|err| StorageError::Database(format!("save card citation: {err}")))?;
            }

            tx.commit()
                .map_err(|err| StorageError::Database(format!("commit save card tx: {err}")))?;
            Ok(())
        })
    }

    fn list_context_cards(&self, meeting_id: &MeetingId) -> Result<Vec<ContextCard>, StorageError> {
        self.with_conn(|conn| {
            let raw_cards: Vec<(String, String, String, String, bool, bool, i64)> = {
                let mut stmt = conn
                    .prepare(
                        "SELECT id, meeting_id, title, summary, pinned, dismissed, created_at_ms
                         FROM context_cards
                         WHERE meeting_id = ?1
                         ORDER BY pinned DESC, created_at_ms DESC",
                    )
                    .map_err(|err| StorageError::Database(format!("prepare list cards: {err}")))?;

                let rows = stmt
                    .query_map(params![meeting_id.as_str()], |row| {
                        let pinned_i64: i64 = row.get(4)?;
                        let dismissed_i64: i64 = row.get(5)?;
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            pinned_i64 != 0,
                            dismissed_i64 != 0,
                            row.get(6)?,
                        ))
                    })
                    .map_err(|err| StorageError::Database(format!("query list cards: {err}")))?;

                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|err| StorageError::Database(format!("map context card: {err}")))?
            };

            let mut out = Vec::with_capacity(raw_cards.len());
            for (id_raw, mid_raw, title, summary, pinned, dismissed, created_at_ms) in raw_cards {
                let citations = load_citations_for_card(conn, &id_raw)?;
                out.push(ContextCard {
                    id: CardId::try_from_str(&id_raw).unwrap_or_default(),
                    meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                    title,
                    summary,
                    citations,
                    pinned,
                    dismissed,
                    created_at_ms,
                });
            }
            Ok(out)
        })
    }

    fn dismiss_context_card(&self, card_id: &CardId) -> Result<(), StorageError> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE context_cards SET dismissed = 1 WHERE id = ?1",
                    params![card_id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("dismiss context card: {err}")))?;
            if changed == 0 {
                return Err(StorageError::NotFound(format!(
                    "context card {}",
                    card_id.as_str()
                )));
            }
            Ok(())
        })
    }

    fn pin_context_card(
        &self,
        card_id: &CardId,
        pinned: bool,
    ) -> Result<ContextCard, StorageError> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE context_cards SET pinned = ?1 WHERE id = ?2",
                    params![i64::from(pinned), card_id.as_str()],
                )
                .map_err(|err| StorageError::Database(format!("pin context card: {err}")))?;
            if changed == 0 {
                return Err(StorageError::NotFound(format!(
                    "context card {}",
                    card_id.as_str()
                )));
            }

            let row: Option<(String, String, String, String, bool, bool, i64)> = conn
                .query_row(
                    "SELECT id, meeting_id, title, summary, pinned, dismissed, created_at_ms
                     FROM context_cards
                     WHERE id = ?1",
                    params![card_id.as_str()],
                    |r| {
                        let pinned_i64: i64 = r.get(4)?;
                        let dismissed_i64: i64 = r.get(5)?;
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            pinned_i64 != 0,
                            dismissed_i64 != 0,
                            r.get(6)?,
                        ))
                    },
                )
                .optional()
                .map_err(|err| StorageError::Database(format!("reload context card: {err}")))?;

            let Some((id_raw, mid_raw, title, summary, is_pinned, dismissed, created_at_ms)) = row
            else {
                return Err(StorageError::NotFound(format!(
                    "context card {}",
                    card_id.as_str()
                )));
            };

            let citations = load_citations_for_card(conn, &id_raw)?;
            Ok(ContextCard {
                id: CardId::try_from_str(&id_raw).unwrap_or_default(),
                meeting_id: MeetingId::try_from_str(&mid_raw).unwrap_or_default(),
                title,
                summary,
                citations,
                pinned: is_pinned,
                dismissed,
                created_at_ms,
            })
        })
    }
}
