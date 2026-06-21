//! Ad-hoc Zcash block parser — hand-rolled, no external dependencies.
//!
//! Handles transaction versions 1-5 (pre-Overwinter through NU5).
//! Counts chain objects by skipping over cryptographic data and only
//! tracking counts and sizes relevant to the block profile.
//!
//! This is a best-effort implementation based on the Zcash protocol spec.
//! For a trusted alternative, swap this adapter for one backed by
//! zebra-chain or zcash_primitives parsing.

use std::io::{self, Cursor, Read};

use super::{BlockProfiler, ParseError};
use crate::model::BlockProfile;

pub struct AdHocProfiler;

impl BlockProfiler for AdHocProfiler {
    fn profile(&self, raw: &[u8], height: u32) -> Result<BlockProfile, ParseError> {
        parse_block(raw, height).map_err(|detail| ParseError { height, detail })
    }
}

// Mainnet Equihash(200,9) block header:
//   version(4) + prev_block(32) + merkle_root(32) + block_commitments(32)
//   + time(4) + bits(4) + nonce(32) + CompactSize(1344)=3 + solution(1344)
//   = 1487 bytes
const BLOCK_HEADER_SIZE: u64 = 1487;

fn parse_block(raw: &[u8], height: u32) -> Result<BlockProfile, String> {
    let mut c = Cursor::new(raw);
    c.set_position(BLOCK_HEADER_SIZE);

    let tx_count = read_compact_size(&mut c).map_err(|e| err(height, "tx_count", e))?;

    let mut bp = BlockProfile {
        height,
        txs: tx_count as u32,
        transparent_txs: 0,
        vins: 0,
        vouts: 0,
        vin_scriptsig_bytes: 0,
        vout_script_bytes: 0,
        sprout_txs: 0,
        sprout_joinsplits: 0,
        sapling_txs: 0,
        sapling_spends: 0,
        sapling_outputs: 0,
        orchard_txs: 0,
        orchard_actions: 0,
    };

    for i in 0..tx_count {
        parse_tx(&mut c, &mut bp).map_err(|e| err(height, &format!("tx[{i}]"), e))?;
    }

    if c.position() != raw.len() as u64 {
        return Err(format!(
            "height {height}: consumed {} of {} bytes ({} trailing)",
            c.position(),
            raw.len(),
            raw.len() as u64 - c.position()
        ));
    }

    Ok(bp)
}

// --- Transaction dispatch ---

fn parse_tx(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    let header = read_u32(r)?;
    let overwinter = header & 0x8000_0000 != 0;
    let version = if overwinter { header & 0x7FFF_FFFF } else { header };

    if overwinter {
        skip(r, 4)?; // nVersionGroupId
    }

    match version {
        1 => parse_v1(r, bp),
        2 => parse_v2(r, bp),
        3 => parse_v3(r, bp),
        4 => parse_v4(r, bp),
        5 => parse_v5(r, bp),
        v => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("tx version {v}"),
        )),
    }
}

// --- Transaction version handlers ---

fn parse_v1(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    parse_transparent(r, bp)?;
    skip(r, 4) // lock_time
}

fn parse_v2(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    parse_transparent(r, bp)?;
    skip(r, 4)?; // lock_time
    parse_joinsplits(r, bp, 296) // PHGR13
}

fn parse_v3(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    parse_transparent(r, bp)?;
    skip(r, 4 + 4)?; // lock_time + expiryHeight
    parse_joinsplits(r, bp, 296) // PHGR13
}

fn parse_v4(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    parse_transparent(r, bp)?;
    skip(r, 4 + 4)?; // lock_time + expiryHeight
    skip(r, 8)?; // valueBalanceSapling (always present in v4)

    // SpendDescription: cv(32)+anchor(32)+nf(32)+rk(32)+proof(192)+sig(64) = 384
    let n_spends = read_compact_size(r)? as u32;
    skip(r, 384 * n_spends as usize)?;

    // OutputDescription: cv(32)+cmu(32)+epk(32)+enc(580)+out(80)+proof(192) = 948
    let n_outputs = read_compact_size(r)? as u32;
    skip(r, 948 * n_outputs as usize)?;

    if n_spends > 0 || n_outputs > 0 {
        bp.sapling_txs += 1;
        bp.sapling_spends += n_spends;
        bp.sapling_outputs += n_outputs;
    }

    parse_joinsplits(r, bp, 192)?; // Groth16 in v4

    if n_spends > 0 || n_outputs > 0 {
        skip(r, 64)?; // bindingSigSapling
    }

    Ok(())
}

fn parse_v5(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    skip(r, 4 + 4 + 4)?; // nConsensusBranchId + lock_time + expiryHeight

    parse_transparent(r, bp)?;

    // SpendDescriptionV5: cv(32)+nf(32)+rk(32) = 96
    let n_spends = read_compact_size(r)? as u32;
    skip(r, 96 * n_spends as usize)?;

    // OutputDescriptionV5: cv(32)+cmu(32)+epk(32)+enc(580)+out(80) = 756
    let n_outputs = read_compact_size(r)? as u32;
    skip(r, 756 * n_outputs as usize)?;

    let has_sapling = n_spends > 0 || n_outputs > 0;
    if has_sapling {
        bp.sapling_txs += 1;
        bp.sapling_spends += n_spends;
        bp.sapling_outputs += n_outputs;
        skip(r, 8)?; // valueBalanceSapling
    }
    if n_spends > 0 {
        skip(r, 32)?; // anchorSapling
    }
    skip(r, 192 * n_spends as usize)?; // spend proofs
    skip(r, 64 * n_spends as usize)?; // spend auth sigs
    skip(r, 192 * n_outputs as usize)?; // output proofs
    if has_sapling {
        skip(r, 64)?; // bindingSigSapling
    }

    // OrchardAction: cv(32)+nf(32)+rk(32)+cmx(32)+epk(32)+enc(580)+out(80) = 820
    let n_actions = read_compact_size(r)? as u32;
    skip(r, 820 * n_actions as usize)?;
    if n_actions > 0 {
        bp.orchard_txs += 1;
        bp.orchard_actions += n_actions;
        skip(r, 1 + 8 + 32)?; // flags + valueBalance + anchor
        let proofs_len = read_compact_size(r)? as usize;
        skip(r, proofs_len)?;
        skip(r, 64 * n_actions as usize)?; // spend auth sigs
        skip(r, 64)?; // bindingSigOrchard
    }

    Ok(())
}

// --- Shared component parsers ---

fn parse_transparent(r: &mut Cursor<&[u8]>, bp: &mut BlockProfile) -> io::Result<()> {
    let n_vin = read_compact_size(r)? as u32;
    let mut scriptsig_bytes = 0u64;
    for _ in 0..n_vin {
        skip(r, 36)?; // prevout: hash(32) + index(4)
        let slen = read_compact_size(r)?;
        scriptsig_bytes += slen;
        skip(r, slen as usize)?;
        skip(r, 4)?; // sequence
    }

    let n_vout = read_compact_size(r)? as u32;
    let mut script_bytes = 0u64;
    for _ in 0..n_vout {
        skip(r, 8)?; // value
        let slen = read_compact_size(r)?;
        script_bytes += slen;
        skip(r, slen as usize)?;
    }

    if n_vin > 0 || n_vout > 0 {
        bp.transparent_txs += 1;
    }
    bp.vins += n_vin;
    bp.vouts += n_vout;
    bp.vin_scriptsig_bytes += scriptsig_bytes;
    bp.vout_script_bytes += script_bytes;
    Ok(())
}

fn parse_joinsplits(
    r: &mut Cursor<&[u8]>,
    bp: &mut BlockProfile,
    proof_size: usize,
) -> io::Result<()> {
    let n = read_compact_size(r)? as u32;
    if n == 0 {
        return Ok(());
    }

    bp.sprout_txs += 1;
    bp.sprout_joinsplits += n;

    let per_js = 8 + 8 + 32 + 64 + 64 + 32 + 32 + 64 + proof_size + 1202;
    skip(r, per_js * n as usize)?;
    skip(r, 32 + 64)?; // joinSplitPubKey + joinSplitSig
    Ok(())
}

// --- Binary primitives ---

fn read_compact_size(r: &mut Cursor<&[u8]>) -> io::Result<u64> {
    let b = read_u8(r)?;
    match b {
        0..=252 => Ok(b as u64),
        253 => {
            let mut buf = [0u8; 2];
            r.read_exact(&mut buf)?;
            Ok(u16::from_le_bytes(buf) as u64)
        }
        254 => {
            let mut buf = [0u8; 4];
            r.read_exact(&mut buf)?;
            Ok(u32::from_le_bytes(buf) as u64)
        }
        255 => {
            let mut buf = [0u8; 8];
            r.read_exact(&mut buf)?;
            Ok(u64::from_le_bytes(buf))
        }
    }
}

fn read_u8(r: &mut Cursor<&[u8]>) -> io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

fn read_u32(r: &mut Cursor<&[u8]>) -> io::Result<u32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn skip(r: &mut Cursor<&[u8]>, n: usize) -> io::Result<()> {
    let end = r.position() + n as u64;
    if end > r.get_ref().len() as u64 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!(
                "need {n} bytes at offset {}, have {}",
                r.position(),
                r.get_ref().len() as u64 - r.position()
            ),
        ));
    }
    r.set_position(end);
    Ok(())
}

fn err(height: u32, ctx: &str, e: io::Error) -> String {
    format!("height {height} {ctx}: {e}")
}
