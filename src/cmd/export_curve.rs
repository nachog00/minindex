use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use clap::ValueEnum;

use crate::cost_model::zaino_v1::ZainoV1;
use crate::curve;
use crate::store::sqlite::SqliteStore;

#[derive(clap::Args)]
pub struct Args {
    /// SQLite database path
    #[arg(long, default_value = "minindex.db")]
    pub db: PathBuf,

    /// Emit a data point every N blocks
    #[arg(long, default_value_t = 1000)]
    pub step: u32,

    /// Output file (default: stdout)
    #[arg(long)]
    pub output: Option<PathBuf>,

    /// Output format
    #[arg(long, default_value = "csv")]
    pub format: OutputFormat,
}

#[derive(Clone, ValueEnum)]
pub enum OutputFormat {
    Csv,
    Json,
}

pub fn run(args: Args) {
    let store = SqliteStore::open(&args.db).expect("failed to open database");
    let model = ZainoV1;

    let points = curve::compute(&store, &model, args.step).expect("failed to compute curve");

    let mut out: Box<dyn Write> = match &args.output {
        Some(path) => Box::new(BufWriter::new(
            File::create(path).expect("failed to create output file"),
        )),
        None => Box::new(BufWriter::new(io::stdout().lock())),
    };

    match args.format {
        OutputFormat::Csv => write_csv(&mut out, &points),
        OutputFormat::Json => write_json(&mut out, &points),
    }
}

fn write_csv(out: &mut dyn Write, points: &[curve::CurvePoint]) {
    writeln!(out, "height,predicted_bytes").unwrap();
    for p in points {
        writeln!(out, "{},{}", p.height, p.predicted_bytes).unwrap();
    }
}

fn write_json(out: &mut dyn Write, points: &[curve::CurvePoint]) {
    writeln!(out, "[").unwrap();
    for (i, p) in points.iter().enumerate() {
        let comma = if i + 1 < points.len() { "," } else { "" };
        writeln!(
            out,
            "  {{\"height\":{},\"predicted_bytes\":{}}}{}",
            p.height, p.predicted_bytes, comma
        )
        .unwrap();
    }
    writeln!(out, "]").unwrap();
}
