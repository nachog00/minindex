use std::path::Path;

use rusqlite::{params, Connection};

use super::IndexStore;
use crate::model::BlockProfile;

pub struct SqliteStore {
    conn: Connection,
}

impl SqliteStore {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("sqlite open: {e}"))?;

        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA cache_size=-64000;",
        )
        .map_err(|e| format!("sqlite pragmas: {e}"))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS blocks (
                height              INTEGER PRIMARY KEY,
                txs                 INTEGER NOT NULL,
                transparent_txs     INTEGER NOT NULL,
                vins                INTEGER NOT NULL,
                vouts               INTEGER NOT NULL,
                vin_scriptsig_bytes INTEGER NOT NULL,
                vout_script_bytes   INTEGER NOT NULL,
                sprout_txs          INTEGER NOT NULL,
                sprout_joinsplits   INTEGER NOT NULL,
                sapling_txs         INTEGER NOT NULL,
                sapling_spends      INTEGER NOT NULL,
                sapling_outputs     INTEGER NOT NULL,
                orchard_txs         INTEGER NOT NULL,
                orchard_actions     INTEGER NOT NULL
            );",
        )
        .map_err(|e| format!("sqlite create table: {e}"))?;

        Ok(Self { conn })
    }
}

impl IndexStore for SqliteStore {
    fn last_height(&self) -> Result<Option<u32>, String> {
        self.conn
            .query_row("SELECT MAX(height) FROM blocks", [], |row| row.get(0))
            .map_err(|e| format!("sqlite last_height: {e}"))
    }

    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), String> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| format!("sqlite begin: {e}"))?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO blocks VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                )
                .map_err(|e| format!("sqlite prepare: {e}"))?;
            for bp in profiles {
                stmt.execute(params![
                    bp.height,
                    bp.txs,
                    bp.transparent_txs,
                    bp.vins,
                    bp.vouts,
                    bp.vin_scriptsig_bytes,
                    bp.vout_script_bytes,
                    bp.sprout_txs,
                    bp.sprout_joinsplits,
                    bp.sapling_txs,
                    bp.sapling_spends,
                    bp.sapling_outputs,
                    bp.orchard_txs,
                    bp.orchard_actions,
                ])
                .map_err(|e| format!("sqlite insert height {}: {e}", bp.height))?;
            }
        }
        tx.commit().map_err(|e| format!("sqlite commit: {e}"))
    }
}
