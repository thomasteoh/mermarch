//! Files and arguments. Everything else is in the libraries.

mod args;
mod commands;
mod draw;
mod files;
mod format;
mod http;
mod names;
mod outline;
mod output;
mod project;
mod report;
mod rpc;
mod tokens;
mod walk;
mod words;

use std::process::ExitCode;

#[cfg(target_env = "musl")]
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// 0 is fine, 1 means the source has problems, 2 means the command or a file
/// was wrong.
fn main() -> ExitCode {
    quiet();
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    match commands::run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("mermarch: {e}");
            ExitCode::from(2)
        }
    }
}

/// The layout engine gives up on some drawings by panicking. That's caught,
/// and another way of placing them is used, so there's nothing to report.
fn quiet() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if !p.location().is_some_and(|l| l.file().contains("eclipse-elk")) {
            usual(p);
        }
    }));
}
