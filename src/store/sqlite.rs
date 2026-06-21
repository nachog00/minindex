use std::path::Path;

use rusqlite::{params, Connection};

use super::{IndexStore, ReadError, WriteError};
use crate::model::{BlockProfile, RangeProfile};

pub struct SqliteStore {
    conn: Connection,
}

impl SqliteStore {
    pub fn open(path: &Path) -> Result<Self, WriteError> {
        let conn =
            Connection::open(path).map_err(|e| WriteError(format!("open {}: {e}", path.display())))?;

        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             PRAGMA cache_size=-64000;",
        )
        .map_err(|e| WriteError(format!("pragmas: {e}")))?;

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
        .map_err(|e| WriteError(format!("create table: {e}")))?;

        Ok(Self { conn })
    }
}

impl IndexStore for SqliteStore {
    fn last_height(&self) -> Result<Option<u32>, ReadError> {
        self.conn
            .query_row("SELECT MAX(height) FROM blocks", [], |row| row.get(0))
            .map_err(|e| ReadError(e.to_string()))
    }

    fn block_count(&self) -> Result<u64, ReadError> {
        self.conn
            .query_row("SELECT COUNT(*) FROM blocks", [], |row| row.get(0))
            .map_err(|e| ReadError(e.to_string()))
    }

    fn insert_batch(&mut self, profiles: &[BlockProfile]) -> Result<(), WriteError> {
        let tx = self
            .conn
            .transaction()
            .map_err(|e| WriteError(format!("begin: {e}")))?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO blocks VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                )
                .map_err(|e| WriteError(format!("prepare: {e}")))?;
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
                .map_err(|e| WriteError(format!("insert height {}: {e}", bp.height)))?;
            }
        }
        tx.commit().map_err(|e| WriteError(format!("commit: {e}")))
    }

    fn for_each_block(&self, f: &mut dyn FnMut(&BlockProfile)) -> Result<(), ReadError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT height, txs, transparent_txs, vins, vouts,
                        vin_scriptsig_bytes, vout_script_bytes,
                        sprout_txs, sprout_joinsplits,
                        sapling_txs, sapling_spends, sapling_outputs,
                        orchard_txs, orchard_actions
                 FROM blocks ORDER BY height",
            )
            .map_err(|e| ReadError(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(BlockProfile {
                    height: row.get(0)?,
                    txs: row.get(1)?,
                    transparent_txs: row.get(2)?,
                    vins: row.get(3)?,
                    vouts: row.get(4)?,
                    vin_scriptsig_bytes: row.get(5)?,
                    vout_script_bytes: row.get(6)?,
                    sprout_txs: row.get(7)?,
                    sprout_joinsplits: row.get(8)?,
                    sapling_txs: row.get(9)?,
                    sapling_spends: row.get(10)?,
                    sapling_outputs: row.get(11)?,
                    orchard_txs: row.get(12)?,
                    orchard_actions: row.get(13)?,
                })
            })
            .map_err(|e| ReadError(e.to_string()))?;

        for row in rows {
            let bp = row.map_err(|e| ReadError(e.to_string()))?;
            f(&bp);
        }
        Ok(())
    }

    fn range_profile(&self, start: u32, end: u32) -> Result<RangeProfile, ReadError> {
        self.conn
            .query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(txs), 0),
                    COALESCE(SUM(transparent_txs), 0),
                    COALESCE(SUM(vins), 0),
                    COALESCE(SUM(vouts), 0),
                    COALESCE(SUM(vin_scriptsig_bytes), 0),
                    COALESCE(SUM(vout_script_bytes), 0),
                    COALESCE(SUM(sprout_txs), 0),
                    COALESCE(SUM(sprout_joinsplits), 0),
                    COALESCE(SUM(sapling_txs), 0),
                    COALESCE(SUM(sapling_spends), 0),
                    COALESCE(SUM(sapling_outputs), 0),
                    COALESCE(SUM(orchard_txs), 0),
                    COALESCE(SUM(orchard_actions), 0)
                FROM blocks WHERE height BETWEEN ?1 AND ?2",
                params![start, end],
                |row| {
                    Ok(RangeProfile {
                        blocks: row.get(0)?,
                        txs: row.get(1)?,
                        transparent_txs: row.get(2)?,
                        vins: row.get(3)?,
                        vouts: row.get(4)?,
                        vin_scriptsig_bytes: row.get(5)?,
                        vout_script_bytes: row.get(6)?,
                        sprout_txs: row.get(7)?,
                        sprout_joinsplits: row.get(8)?,
                        sapling_txs: row.get(9)?,
                        sapling_spends: row.get(10)?,
                        sapling_outputs: row.get(11)?,
                        orchard_txs: row.get(12)?,
                        orchard_actions: row.get(13)?,
                    })
                },
            )
            .map_err(|e| ReadError(e.to_string()))
    }
}
