//! `PageStore` on SQLite: `doc_pages`, one row per page, removed with its doc.

use super::{SqliteStore, store_failure};
use lexph_core::domain::pages::{PageRange, PageText};
use lexph_core::error::AppResult;
use lexph_core::ports::PageStore;
use rusqlite::params;

impl PageStore for SqliteStore {
    fn replace_pages(&self, doc_id: &str, texts: &[String]) -> AppResult<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM doc_pages WHERE doc_id = ?1", [doc_id])
                .map_err(|e| store_failure(&e))?;
            let sql = "INSERT INTO doc_pages (doc_id, page, text) VALUES (?1, ?2, ?3)";
            let mut insert = tx.prepare_cached(sql).map_err(|e| store_failure(&e))?;
            for (page, text) in (1u32..).zip(texts) {
                insert
                    .execute(params![doc_id, page, text])
                    .map_err(|e| store_failure(&e))?;
            }
            Ok(())
        })
    }

    fn page_total(&self, doc_id: &str) -> AppResult<u32> {
        let sql = "SELECT count(*) FROM doc_pages WHERE doc_id = ?1";
        self.read(|conn| {
            conn.query_row(sql, [doc_id], |r| r.get(0))
                .map_err(|e| store_failure(&e))
        })
    }

    fn read_pages(&self, doc_id: &str, range: PageRange) -> AppResult<Vec<PageText>> {
        let sql = "SELECT page, text FROM doc_pages WHERE doc_id = ?1 AND page BETWEEN ?2 AND ?3 \
                   ORDER BY page";
        self.read(|conn| {
            let mut stmt = conn.prepare_cached(sql).map_err(|e| store_failure(&e))?;
            let values = params![doc_id, range.start_page, range.end_page];
            stmt.query_map(values, |r| {
                Ok(PageText {
                    page: r.get(0)?,
                    text: r.get(1)?,
                })
            })
            .and_then(Iterator::collect)
            .map_err(|e| store_failure(&e))
        })
    }
}
