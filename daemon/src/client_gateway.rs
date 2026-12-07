//! The hub of communication. Routes messages from uinpu/input to the necessary connected process.
//! Also handles the creation of the client connections in order to keep the routing list up to date.

use common_lib::format_error::{ErrorContext, print_err};
use common_lib::ipc::channel::rx::ReceiveError;
use common_lib::ipc::{
    channel::{rx::Rx, tx::Tx},
    message,
};
use crossbeam_channel::{Receiver, RecvError};
use nix::libc::write;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::Display;
use std::os::unix::net::UnixStream;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::ipc::client_listener::ClientListener;
use crate::logical_device::router::{SimulatedId, SimulatedTxMaker};
use crate::watcher::{ThreadExit, ThreadStatus, Watcher};

const WRITE_TIMEOUT: Duration = Duration::from_millis(50);

/// The reason the [`ClientListener`] terminated its loop.
#[derive(Debug)]
pub enum ClientListenerError {
    /// Failed to receive message from client, receiver now unusable.
    SocketReceive(ReceiveError),
    /// Channel to logical device is disconnected.
    SendChannel,
}
impl Display for ClientListenerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientListenerError::SocketReceive(_) => {
                write!(
                    f,
                    "failed to receive message from client, receiver is now unusable"
                )
            }
            ClientListenerError::SendChannel => {
                write!(f, "channel to logical device is disconnected")
            }
        }
    }
}
impl Error for ClientListenerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ClientListenerError::SocketReceive(receive_error) => Some(receive_error),
            ClientListenerError::SendChannel => None,
        }
    }
}

/// Errors when trying to launch a new client from a socket connection to the process.
#[derive(Debug)]
enum ClientLaunchError {
    /// Failed to clone a socket.
    SocketClone(std::io::Error),
    /// Failed to set the write timeout for the socket.
    SetWriteTimeout(std::io::Error),
}
impl Display for ClientLaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClientLaunchError::SocketClone(_) => {
                write!(f, "failed to clone socket for client connection")
            }
            ClientLaunchError::SetWriteTimeout(_) => {
                write!(f, "failed to set the write timeout for the socket")
            }
        }
    }
}
impl Error for ClientLaunchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ClientLaunchError::SocketClone(error) => Some(error),
            ClientLaunchError::SetWriteTimeout(error) => Some(error),
        }
    }
}

/// Fatal error during excution of the gatway.
#[derive(Debug)]
pub enum GatewayError {
    /// Failed to read from logical device, it is closed.
    ClosedLogicalDevice,
    /// Failed to read from watcher, it is closed.
    ClosedWatcher,
    /// Failed to read from client connector, it is closed.
    ClosedConnector,
}
impl Display for GatewayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "shutting down gateway, ")?;
        match self {
            GatewayError::ClosedLogicalDevice => write!(f, "logical device has disconnected"),
            GatewayError::ClosedWatcher => write!(f, "client watcher has disconnected"),
            GatewayError::ClosedConnector => write!(f, "client connector has disconnected"),
        }
    }
}
impl Error for GatewayError {}

/// Message received from the logical device.
#[derive(Clone, Debug)]
pub enum FromLogicalDevice {}

/// Holds necesary maps to properly pass messages along.
pub struct Gateway {
    /// Stores the [`Tx`] for each active client.
    client_map: HashMap<SimulatedId, Tx<message::FromDaemon>>,
    /// Watches threads and reports their death.
    watcher: Watcher<SimulatedId, Result<(), ClientListenerError>>,

    /// Creates a new sender that each new [`ClientListener`] will use.
    simulated_tx_maker: SimulatedTxMaker,
    /// Receives message from the logical device.
    logical_device_rx: Receiver<FromLogicalDevice>,

    /// Receives new connections from [`crate::ipc::connector::listen_socket_server`].
    connector_rx: Receiver<UnixStream>,
}

impl Gateway {
    pub fn new(
        logical_device_rx: Receiver<FromLogicalDevice>,
        connector_rx: Receiver<UnixStream>,
        simulated_tx_maker: SimulatedTxMaker,
    ) -> Self {
        Self {
            simulated_tx_maker,
            client_map: HashMap::new(),
            logical_device_rx,
            connector_rx,
            watcher: Watcher::new(),
        }
    }
    /// Launch the routing thread of the app, which mostly handles message passing.
    pub fn launch(mut self) -> JoinHandle<GatewayError> {
        std::thread::spawn(move || -> GatewayError {
            loop {
                crossbeam_channel::select_biased! {
                    recv(self.logical_device_rx) -> c_mes => {
                        match c_mes {
                            Ok(m) => self.handle_logical_device_message(m),
                            Err(_) => return GatewayError::ClosedLogicalDevice,
                        }
                    },
                    recv(self.watcher.rx()) -> c_mes => {
                        match c_mes {
                            Ok(m) => self.handle_client_watcher_message(m),
                            Err(_) => return GatewayError::ClosedWatcher,
                        }
                    },
                    recv(self.connector_rx) -> c_mes => {
                        match c_mes {
                            Ok(m) => if let Err(e) = self.launch_new_client(m) {
                                print_err(&e);
                            },
                            Err(_) => return GatewayError::ClosedConnector,
                        }
                    },
                }
            }
        })
    }
    fn handle_logical_device_message(&self, msg: FromLogicalDevice) {
        todo!()
    }
    fn handle_client_watcher_message(
        &mut self,
        msg: ThreadExit<SimulatedId, Result<(), ClientListenerError>>,
    ) {
        let ThreadExit { key, status } = msg;
        match status {
            ThreadStatus::Returned(client_listener_res) => match client_listener_res {
                Ok(_) => (),
                Err(e) => print_err(&ErrorContext::new("client closed unexpectedly".into(), &e)),
            },
            ThreadStatus::Panicked(e) => {
                eprintln!("client '{key:?}' panicked:");
                eprintln!("{e}");
            }
        }
        // Clean up device from map.
        self.client_map.remove(&key);
    }
    /// Createa a new client connection given a socket to a client.
    fn launch_new_client(&mut self, stream: UnixStream) -> Result<(), ClientLaunchError> {
        stream
            .set_write_timeout(Some(WRITE_TIMEOUT))
            .map_err(ClientLaunchError::SetWriteTimeout)?;
        let tx = self.simulated_tx_maker.generate_tx();
        let id = tx.id();
        let handle = ClientListener::new(
            Rx::new(stream.try_clone().map_err(ClientLaunchError::SocketClone)?),
            tx,
        )
        .launch();

        let client_tx = Tx::<message::FromDaemon>::new(stream);
        self.client_map.insert(id, client_tx);

        self.watcher.watch_thread(id, handle);
        Ok(())
    }
}
