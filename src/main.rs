mod cli;
mod cmd;
mod cost_model;
mod curve;
mod indexer;
mod model;
mod profiler;
mod source;
mod store;
mod worker;

use clap::Parser;

fn main() {
    tracing_subscriber::fmt().json().init();

    let cli = cli::Cli::parse();

    match cli.command {
        cli::Command::Sync(args) => cmd::sync::run(args),
        cli::Command::Predict(args) => cmd::predict::run(args),
        cli::Command::ExportCurve(args) => cmd::export_curve::run(args),
    }
}
