use crate::CliOptions;
use std::process::ExitCode;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod wry_shell;

pub fn run(opts: CliOptions, program_arg: &str) -> ExitCode {
    #[cfg(target_os = "linux")]
    {
        linux::run(opts, program_arg)
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let _ = program_arg;
        wry_shell::run(opts)
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = (opts, program_arg);
        eprintln!("Unsupported operating system.");
        ExitCode::FAILURE
    }
}
