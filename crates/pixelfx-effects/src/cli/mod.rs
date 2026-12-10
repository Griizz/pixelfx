//! Subcommands of the `pixelfx` binary, one module per tool (ports of tools/*.mjs).

pub mod act;
pub mod build_gallery;
pub mod check;
pub mod compare;
pub mod fxlib;
pub mod index;
pub mod list;
pub mod montage;
pub mod new;
pub mod png;
pub mod render;
pub mod review;
pub mod serve;
pub mod sheets;

use std::io::Write;

const USAGE: &str = "usage: pixelfx <render|check|act|list|compare|sheets|index|new|montage|review|serve|build-gallery> [args...]";

/// Run `pixelfx <tool> <args...>`; returns the exit code. A panic is the JS tools' uncaught exception: its
/// message goes to stderr and the exit code is 1.
pub fn main(args: &[String]) -> i32 {
    if std::env::var_os("RUST_BACKTRACE").is_none() {
        std::panic::set_hook(Box::new(|_| {}));
    }
    let Some(tool) = args.first() else {
        eprintln!("{USAGE}");
        return 1;
    };
    let run: fn(&[String]) -> i32 = match tool.as_str() {
        "render" => render::run,
        "check" => check::run,
        "act" => act::run,
        "list" => list::run,
        "compare" => compare::run,
        "sheets" => sheets::run,
        "index" => index::run,
        "new" => new::run,
        "montage" => montage::run,
        "review" => review::run,
        "serve" => serve::run,
        "build-gallery" => build_gallery::run,
        _ => {
            eprintln!("{USAGE}");
            return 1;
        }
    };
    let rest = &args[1..];
    let code = match std::panic::catch_unwind(|| run(rest)) {
        Ok(code) => code,
        Err(e) => {
            let _ = std::io::stdout().flush();
            eprintln!("{}", fxlib::panic_text(&*e));
            1
        }
    };
    let _ = std::io::stdout().flush();
    code
}
