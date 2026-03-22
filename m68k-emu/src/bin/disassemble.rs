use std::{fs, path::PathBuf, process};

use clap::{Parser, ValueHint};
use m68k_emu::disassembler::{DisassemblerError, disassemble_bytes};
use thiserror::Error;

fn main() {
    if let Err(error) = run() {
        eprintln!("disassemble: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), CliError> {
    let options = Cli::parse();

    let bytes = fs::read(&options.input).map_err(|source| CliError::ReadInput {
        path: options.input.clone(),
        source,
    })?;

    let assembly = disassemble_bytes(&bytes, options.origin)?;

    if let Some(output) = options.output {
        fs::write(&output, assembly.as_bytes()).map_err(|source| CliError::WriteOutput {
            path: output.clone(),
            source,
        })?;
        println!(
            "wrote {} lines to {}",
            assembly.lines().count(),
            output.display()
        );
    } else {
        print!("{assembly}");
    }

    Ok(())
}

#[derive(Debug, Parser)]
#[command(name = "disassemble")]
#[command(about = "Tiny M68k test disassembler")]
#[command(
    after_help = "Unknown bytes are emitted as DC.B lines so the output stays reassemblable."
)]
struct Cli {
    #[arg(value_name = "INPUT", value_hint = ValueHint::FilePath)]
    input: PathBuf,

    #[arg(short, long, value_name = "OUTPUT", value_hint = ValueHint::FilePath)]
    output: Option<PathBuf>,

    #[arg(long, default_value_t = 0, value_name = "ADDR")]
    origin: u32,
}

#[derive(Debug, Error)]
enum CliError {
    #[error("failed to read {path}: {source}")]
    ReadInput {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("failed to write {path}: {source}")]
    WriteOutput {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error(transparent)]
    Disassembly(#[from] DisassemblerError),
}
