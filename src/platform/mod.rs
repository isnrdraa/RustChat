use crate::CliOptions;
use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "windows")]
mod windows;

pub fn run(opts: CliOptions, program_arg: &str) -> ExitCode {
    #[cfg(target_os = "linux")]
    {
        linux::run(opts, program_arg)
    }

    #[cfg(target_os = "windows")]
    {
        let _ = program_arg;
        windows::run(opts)
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (opts, program_arg);
        eprintln!("Unsupported operating system.");
        ExitCode::FAILURE
    }
}
