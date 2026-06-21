use clap::{Parser, Subcommand};

use crate::cmd;

#[derive(Parser)]
#[command(name = "minindex", about = "Zcash chain object inventory")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Build the chain index by syncing from a zebra node
    Sync(cmd::sync::Args),

    /// Predict DB size using a cost model against the index
    Predict(cmd::predict::Args),

    /// Export predicted DB size curve (height → bytes)
    ExportCurve(cmd::export_curve::Args),
}
