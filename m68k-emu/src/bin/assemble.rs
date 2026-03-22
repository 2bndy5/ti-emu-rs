use std::{fs, path::PathBuf, process};

use clap::{Parser, ValueHint};
use m68k_emu::assembler::{
    AssemblerError, assemble_program, flatten_sparse_image, parse_origin_arg,
};
use thiserror::Error;

const AFTER_HELP: &str = "Supported statements:
  ORG <addr>
  DC.B <b0>, <b1>, ...
  NOP
  TRAP #<0-15>
  BRA <label|disp>
  MOVE.B #<imm8>, <abs_long>.L
  CLR.B <abs_long>.L

Comments: ';' and '//' are supported.";

fn main() {
    if let Err(error) = run() {
        eprintln!("assemble: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), CliError> {
    let options = Cli::parse();

    let source = fs::read_to_string(&options.input).map_err(|source| CliError::ReadInput {
        path: options.input.clone(),
        source,
    })?;

    let assembled = assemble_program(&source, options.origin)?;
    if assembled.is_empty() {
        return Err(CliError::Assembly(AssemblerError::EmptyOutput));
    }

    let binary = flatten_sparse_image(&assembled)?;

    if let Some(output) = options.output {
        fs::write(&output, &binary).map_err(|source| CliError::WriteOutput {
            path: output.clone(),
            source,
        })?;
        println!("wrote {} bytes to {}", binary.len(), output.display());
    } else {
        print_hex_bytes(&binary);
    }

    Ok(())
}

#[derive(Debug, Parser)]
#[command(name = "assemble")]
#[command(about = "Tiny M68k test assembler")]
#[command(after_help = AFTER_HELP)]
struct Cli {
    #[arg(value_name = "INPUT", value_hint = ValueHint::FilePath)]
    input: PathBuf,

    #[arg(short, long, value_name = "OUTPUT", value_hint = ValueHint::FilePath)]
    output: Option<PathBuf>,

    #[arg(long, default_value_t = 0, value_parser = parse_origin_arg, value_name = "ADDR")]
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
    Assembly(#[from] AssemblerError),
}

fn print_hex_bytes(bytes: &[u8]) {
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 {
            print!(" ");
        }
        print!("{byte:02x}");
    }
    println!();
}
