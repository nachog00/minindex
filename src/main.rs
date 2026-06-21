use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::time::Instant;

mod parser;
mod rpc;

#[derive(Default)]
struct CumulativeProfile {
    txs: u64,
    transparent_txs: u64,
    vins: u64,
    vouts: u64,
    vin_scriptsig_bytes: u64,
    vout_script_bytes: u64,
    sprout_txs: u64,
    sprout_joinsplits: u64,
    sapling_txs: u64,
    sapling_spends: u64,
    sapling_outputs: u64,
    orchard_txs: u64,
    orchard_actions: u64,
}

const CSV_COLUMNS: usize = 14;

impl CumulativeProfile {
    fn add(&mut self, bp: &parser::BlockProfile) {
        self.txs += bp.txs as u64;
        self.transparent_txs += bp.transparent_txs as u64;
        self.vins += bp.vins as u64;
        self.vouts += bp.vouts as u64;
        self.vin_scriptsig_bytes += bp.vin_scriptsig_bytes;
        self.vout_script_bytes += bp.vout_script_bytes;
        self.sprout_txs += bp.sprout_txs as u64;
        self.sprout_joinsplits += bp.sprout_joinsplits as u64;
        self.sapling_txs += bp.sapling_txs as u64;
        self.sapling_spends += bp.sapling_spends as u64;
        self.sapling_outputs += bp.sapling_outputs as u64;
        self.orchard_txs += bp.orchard_txs as u64;
        self.orchard_actions += bp.orchard_actions as u64;
    }

    fn write_header(w: &mut impl Write) -> std::io::Result<()> {
        writeln!(
            w,
            "height,txs,transparent_txs,vins,vouts,\
             vin_scriptsig_bytes,vout_script_bytes,\
             sprout_txs,sprout_joinsplits,\
             sapling_txs,sapling_spends,sapling_outputs,\
             orchard_txs,orchard_actions"
        )
    }

    fn write_row(&self, w: &mut impl Write, height: u32) -> std::io::Result<()> {
        writeln!(
            w,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            height,
            self.txs,
            self.transparent_txs,
            self.vins,
            self.vouts,
            self.vin_scriptsig_bytes,
            self.vout_script_bytes,
            self.sprout_txs,
            self.sprout_joinsplits,
            self.sapling_txs,
            self.sapling_spends,
            self.sapling_outputs,
            self.orchard_txs,
            self.orchard_actions,
        )
    }
}

/// Read the last data line of an existing output CSV to resume from.
fn try_resume(path: &str) -> Option<(u32, CumulativeProfile)> {
    let content = std::fs::read_to_string(path).ok()?;
    let last_line = content
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with("height,"))
        .last()?;
    let f: Vec<&str> = last_line.split(',').collect();
    if f.len() != CSV_COLUMNS {
        return None;
    }
    Some((
        f[0].parse().ok()?,
        CumulativeProfile {
            txs: f[1].parse().ok()?,
            transparent_txs: f[2].parse().ok()?,
            vins: f[3].parse().ok()?,
            vouts: f[4].parse().ok()?,
            vin_scriptsig_bytes: f[5].parse().ok()?,
            vout_script_bytes: f[6].parse().ok()?,
            sprout_txs: f[7].parse().ok()?,
            sprout_joinsplits: f[8].parse().ok()?,
            sapling_txs: f[9].parse().ok()?,
            sapling_spends: f[10].parse().ok()?,
            sapling_outputs: f[11].parse().ok()?,
            orchard_txs: f[12].parse().ok()?,
            orchard_actions: f[13].parse().ok()?,
        },
    ))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("minindex - Zcash chain object inventory");
        eprintln!();
        eprintln!("Usage: minindex [RPC_URL] [OUTPUT_FILE] [CHECKPOINT_INTERVAL]");
        eprintln!();
        eprintln!("  RPC_URL              Zebra JSON-RPC endpoint (default: http://127.0.0.1:8232)");
        eprintln!("  OUTPUT_FILE          CSV output path (default: chain-profile.csv)");
        eprintln!("  CHECKPOINT_INTERVAL  Write a row every N blocks (default: 1000)");
        eprintln!();
        eprintln!("Automatically resumes from the last checkpoint in an existing output file.");
        std::process::exit(0);
    }

    let rpc_url = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("http://127.0.0.1:8232");
    let output_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("chain-profile.csv");
    let checkpoint_interval: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1000);

    // Resume from existing output if possible
    let (start_height, mut cumulative) = try_resume(output_path)
        .map(|(h, p)| {
            eprintln!("Resuming from height {}", h + 1);
            (h + 1, p)
        })
        .unwrap_or_default();

    let client = rpc::Client::new(rpc_url);
    let tip = client.get_block_count().expect("failed to get block count");

    if start_height > tip {
        eprintln!("Already at tip ({tip}). Nothing to do.");
        return;
    }

    eprintln!("Chain tip: {tip}");
    eprintln!("Output: {output_path} (checkpoint every {checkpoint_interval} blocks)");
    eprintln!(
        "Scanning {start_height}..={tip} ({} blocks)",
        tip - start_height + 1
    );

    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(output_path)
        .expect("failed to open output");
    let needs_header = file.metadata().map(|m| m.len() == 0).unwrap_or(true);
    let mut w = BufWriter::new(file);
    if needs_header {
        CumulativeProfile::write_header(&mut w).unwrap();
    }

    let start = Instant::now();
    for height in start_height..=tip {
        let raw = client
            .get_raw_block(height)
            .unwrap_or_else(|e| panic!("block {height}: {e}"));
        let bp = parser::parse_block(&raw, height)
            .unwrap_or_else(|e| panic!("parse block {height}: {e}"));
        cumulative.add(&bp);

        if height % checkpoint_interval == 0 || height == tip {
            cumulative.write_row(&mut w, height).unwrap();
            w.flush().unwrap();
        }

        if height % 10_000 == 0 && height > start_height {
            let elapsed = start.elapsed().as_secs_f64();
            let done = (height - start_height) as f64;
            let rate = done / elapsed;
            let eta_secs = (tip - height) as f64 / rate;
            eprintln!(
                "  {height}/{tip} ({:.1}%) {:.0} blk/s ETA {:.0}m",
                height as f64 / tip as f64 * 100.0,
                rate,
                eta_secs / 60.0,
            );
        }
    }

    w.flush().unwrap();
    let elapsed = start.elapsed();
    eprintln!(
        "Done. {} blocks in {}m{:.0}s",
        tip - start_height + 1,
        elapsed.as_secs() / 60,
        elapsed.as_secs() % 60,
    );
}
