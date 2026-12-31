use clap::Parser;
use etac_driver::Config;
use std::{path::PathBuf, process::ExitCode};

/// A compiler for the Eta programming language.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Where to find `.eti` interface files
    #[arg(short, long, value_name = "dir", default_value = ".")]
    libpath: PathBuf,

    /// The `.eta` programs and `.eti` interfaces to compile
    #[arg(required = true)]
    files: Vec<PathBuf>,
}

fn main() -> ExitCode {
    let Args { libpath, files } = Args::parse();
    let config = Config { lib_root: libpath, files };

    let has_errors = etac_driver::run(config, &mut std::io::stderr());
    if has_errors {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
