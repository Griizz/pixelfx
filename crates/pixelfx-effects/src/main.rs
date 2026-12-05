//! The `pixelfx` command line: render, check, act out, list, compare, export and scaffold effects.

mod cli;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(cli::main(&args));
}
