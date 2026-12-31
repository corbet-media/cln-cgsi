//! The `cgsi` command line: `run` and `declaration` via `cgs::cli::run_generator`,
//! store/workflow commands via `cgs::cli::run_root`, and `schema` for the brief schemas.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use cgsi::generator::Images;

fn print_usage() {
    eprintln!(
        "usage: cgsi <command> [options]

generator commands:
  declaration
  run --order <file> --store <dir> --door <bundle> [--cai <folder> [--wait ...] [--cai-program <program>]] [--profiles <dir>]
  schema [--write | --check | <kind>]
  --version | -V

store & workflow commands (forwarded to cgs):
  info | read | list | find | parts | note | offer | pick | plan | heard | returns | send | approve | manifest | reasons | propose | conform"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] | ["-h"] | ["--help"] | ["help"] => {
            print_usage();
            ExitCode::SUCCESS
        }
        ["schema", what] => cgs::cli::schema_command(what, cgsi::brief::schema_files, |kind| {
            cgsi::brief::schema_for(kind).map_err(|r| serde_json::to_string(&r).unwrap_or(r.reason))
        }),
        [
            "info" | "read" | "list" | "find" | "parts" | "note" | "offer" | "pick" | "plan"
            | "heard" | "returns" | "send" | "approve" | "manifest" | "reasons" | "propose"
            | "conform",
            ..,
        ] => ExitCode::from(cgs::cli::run_root(
            &args,
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        )),
        [cmd, ..] if cgs::cli::is_generator_command(cmd) => cgs::cli::main(Images),
        _ => {
            eprintln!("unknown command");
            print_usage();
            ExitCode::from(2)
        }
    }
}
