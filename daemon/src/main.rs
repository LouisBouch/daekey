use common_lib::format_error::print_err;
use std::{
    error::Error,
    fmt::{Display, write},
    process::ExitCode,
};

use crate::{core::RuntimeError, fd_transfer::FdTransferError};

mod client_gateway;
pub mod compositor_interface;
mod core;
mod device_interface;
mod fd_transfer;
pub mod ipc;
pub mod logical_device;
pub mod watcher;

/// Errors that can occur when launching the daemon.
#[derive(Debug)]
pub enum RunError {
    /// Arguments given to binary are invalid.
    WrongArguments(String),
    /// Error while the daemon was running.
    DaemonError(RuntimeError),
    /// Error when transferring the fd.
    FdHelperError(FdTransferError),
}
impl Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::WrongArguments(args) => {
                write!(
                    f,
                    "invalid flag/subcommand `{}` - either run daemon without arguments or with the `helper` subcommand to obtain a socket connection from stdout",
                    args
                )
            }
            RunError::DaemonError(_) => write!(f, "unexpected termination of the daemon"),
            RunError::FdHelperError(_) => {
                write!(f, "failed to connect to daemon and create new socket")
            }
        }
    }
}
impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RunError::WrongArguments(_) => None,
            RunError::DaemonError(runtime_error) => Some(runtime_error),
            RunError::FdHelperError(fd_transfer_error) => Some(fd_transfer_error),
        }
    }
}
fn main() -> ExitCode {
    // Reached by running cargo run --bin daemon -- helper/NONE
    let res = run();
    if let Err(e) = res {
        print_err(&e);
        return ExitCode::FAILURE;
    };
    ExitCode::SUCCESS
}
/// Run the daemon.
fn run() -> Result<(), RunError> {
    let arg = std::env::args().nth(1);
    let helper_subcommand = "helper";
    match arg {
        None => {
            // Should never return. If it does, it means an error occured.
            Err(RunError::DaemonError(core::launch_daemon()))
        }
        Some(arg) => {
            if arg == helper_subcommand {
                fd_transfer::run_fd_transferer().map_err(RunError::FdHelperError)
            } else {
                Err(RunError::WrongArguments(arg))
            }
        }
    }
}

// TODO: For all errors, use named struct instead of tuple?
// Also, rephrase expect messages.
