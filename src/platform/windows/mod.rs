mod app;
mod topbar;
mod tray;

use crate::CliOptions;
use std::process::ExitCode;

pub fn run(opts: CliOptions) -> ExitCode {
    app::run(opts)
}
