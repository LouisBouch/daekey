//! Handles the link to the app's API.

use std::{error::Error, fmt::Display};

use common_lib::ipc::{channel::tx::Tx, message::FromClient};
use common_lib::{
    format_error::{ErrorContext, print_err},
    ipc::channel::tx::{SendError, SerializeError},
};

/// Error when executing a request to the daemon.
#[derive(Debug)]
pub enum RequestError {
    /// Failed to serialzie the message to send.
    Serialize(SerializeError),
    /// Failed to send the message.
    Send(SendError),
}
impl Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestError::Serialize(_) => {
                write!(f, "could not serialize message before sending")
            }
            RequestError::Send(_) => write!(f, "failed to send request to the daemon"),
        }
    }
}
impl Error for RequestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RequestError::Serialize(serialize_error) => Some(serialize_error),
            RequestError::Send(send_error) => Some(send_error),
        }
    }
}

/// Used as an API for the app's functionalities.
pub struct DaemonHandle {
    /// Outgoing connection to the daemon.
    daemon_connection: Tx<FromClient>,
}
impl DaemonHandle {
    pub(crate) fn new(daemon_connection: Tx<FromClient>) -> Self {
        DaemonHandle {
            daemon_connection: daemon_connection,
        }
    }
    /// Closes the connection with the daemon.
    pub fn exit(&mut self) {
        if let Err(e) = self.daemon_connection.send(&FromClient::Close) {
            print_err(&e.with_context(|| "failed to request disconnection".into()));
        }
    }
    //TODO: Implement api functions
}
