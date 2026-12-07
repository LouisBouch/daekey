//! Handles listening of a connected process.

use std::thread::JoinHandle;

use crate::{client_gateway::ClientListenerError, logical_device::router::SimulatedTx};

use common_lib::format_error::{ContextualizedError, ErrorContext, print_err};
use common_lib::ipc::channel::rx::Rx;
use common_lib::ipc::message::FromClient;

/// Notifies router when dropped.
struct DropGuard {
    /// Channel to transmit to the logical device.
    device_tx: SimulatedTx,
}
impl DropGuard {
    fn new(device_tx: SimulatedTx) -> Self {
        Self { device_tx }
    }
}
impl Drop for DropGuard {
    /// Make sure the logical device knows the device closed so that it can
    /// drop values it stored about it.
    fn drop(&mut self) {
        let _ = self.device_tx.send(FromClient::Close);
    }
}

/// Info and logic about the receiving side of a connection with a process.
pub struct ClientListener {
    /// Receives messages from the client through a [`Rx`].
    connection_rx: Rx<FromClient>,
    /// Channel to transmit to the logical device.
    device_tx: SimulatedTx,
}

impl ClientListener {
    pub fn new(connection_rx: Rx<FromClient>, device_tx: SimulatedTx) -> Self {
        Self {
            connection_rx,
            device_tx,
        }
    }
    /// Launch the connection, which will start listening to the socket.
    pub fn launch(mut self) -> JoinHandle<Result<(), ClientListenerError>> {
        std::thread::spawn(move || -> Result<(), ClientListenerError> {
            let _guard = DropGuard::new(self.device_tx.clone());
            loop {
                match self
                    .connection_rx
                    .recv()
                    .map_err(ClientListenerError::SocketReceive)?
                {
                    Ok(m) => {
                        let exit = matches!(m, FromClient::Close);
                        self.device_tx
                            .send(m)
                            .map_err(|_| ClientListenerError::SendChannel)?;
                        if exit {
                            break;
                        }
                    }
                    Err(e) => {
                        let ctx = "failed to serialize message from client, skipping";
                        print_err(&e.with_context(|| ctx.into()));
                    }
                }
            }
            Ok(())
        })
    }
}
