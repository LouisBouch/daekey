//! The stateful client that holds mappings and handles the connection to the daemon.

use std::{
    collections::HashMap,
    error::Error,
    fmt::Display,
    io,
    sync::{Arc, Mutex, atomic::AtomicU64},
};

use common_lib::{
    bindings::ActionId,
    format_error::{ErrorContext, print_err},
    ipc::{
        channel::{
            rx::{DeserializeError, ReceiveError, Rx},
            tx::{SendError, SerializeError, Tx},
        },
        message::{FromClient, FromDaemon, NextQueryId, QueryError, QueryId, QueryReply},
    },
};
use crossbeam_channel::Sender;

use crate::{
    action::Action,
    connection::{ConnectionError, socket_from_daemon},
    daemon_handle::DaemonHandle,
};
use crate::{builder::PreparedBindings, thread_pool::ThreadPoolBuildError};

#[derive(Debug)]
/// Possible errors when instantiating a new [`Client`].
pub enum InstantiationError {
    /// Failed to initiate the thread pool.
    ThreadPool(ThreadPoolBuildError),
    /// Failed to connect to the daemon.
    DaemonConnection(ConnectionError),
    /// Failed to duplicate the daemon's socket.
    SocketCloning(io::Error),
    /// Failed to send bindings.
    BindingSend(SendError),
    /// Failed to serialize binings.
    BindingSerialization(SerializeError),
    /// Failed to receive capabilities.
    CapabilitiesReceive(ReceiveError),
    /// Failed to deserialize capabilities.
    CapabilitiesDeserialization(DeserializeError),
    /// Did not receive capabilities from the daemon.
    NoCapabilities,
}
impl Display for InstantiationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstantiationError::ThreadPool(_) => {
                write!(f, "failed to create the thread pools")
            }
            InstantiationError::DaemonConnection(_) => {
                write!(f, "failed to connect to the daemon")
            }
            InstantiationError::SocketCloning(_) => {
                write!(f, "failed to clone the daemon's socket")
            }
            InstantiationError::BindingSend(_) => {
                write!(f, "failed to send the bindings to the daemon")
            }
            InstantiationError::BindingSerialization(_) => {
                write!(
                    f,
                    "failed to serialize the bindings before sending them over the socket"
                )
            }
            InstantiationError::NoCapabilities => {
                write!(f, "the daemon did not advertise its capabilities")
            }
            InstantiationError::CapabilitiesReceive(_) => {
                write!(f, "failed to receive capabilities from the daemon")
            }

            InstantiationError::CapabilitiesDeserialization(_) => {
                write!(f, "failed to deserialize the capabilities")
            }
        }
    }
}
impl Error for InstantiationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            InstantiationError::ThreadPool(thread_pool_build_error) => {
                Some(thread_pool_build_error)
            }
            InstantiationError::DaemonConnection(connection_error) => Some(connection_error),
            InstantiationError::SocketCloning(error) => Some(error),
            InstantiationError::BindingSend(send_error) => Some(send_error),
            InstantiationError::BindingSerialization(ser_error) => Some(ser_error),
            InstantiationError::NoCapabilities => None,
            InstantiationError::CapabilitiesReceive(receive_error) => Some(receive_error),
            InstantiationError::CapabilitiesDeserialization(serialize_error) => {
                Some(serialize_error)
            }
        }
    }
}
#[derive(Debug)]
/// Possible errors when running the [`Client`].
pub enum RunError {
    /// Failed to receive message from daemon, receiver now unusable.
    SocketReceive(ReceiveError),
    /// Failed to send message to daemon, sender now unusable.
    SocketSend(SendError),
}
impl Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::SocketReceive(_) => {
                write!(
                    f,
                    "fatal error when trying to receive message from daemon, receiver is now unusable"
                )
            }
            RunError::SocketSend(_) => {
                write!(
                    f,
                    "fatal error when trying to send message to daemon, receiver is now unusable"
                )
            }
        }
    }
}
impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RunError::SocketReceive(receive_error) => Some(receive_error),
            RunError::SocketSend(send_error) => Some(send_error),
        }
    }
}

/// Error while executing an [`Action`].
#[derive(Debug)]
pub enum ExecuteActionError {
    /// No threads left to run [`Action::Custom`].
    NoThread,
    /// Failed to Serialize beofre sending a message.
    Serialize(SerializeError),
    /// Error when sending to the daemon.
    Send(SendError),
}
impl Display for ExecuteActionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecuteActionError::NoThread => write!(f, "no thread available to run action"),
            ExecuteActionError::Serialize(_) => write!(f, "failed to serialize message to daemon"),
            ExecuteActionError::Send(_) => write!(f, "failed to send message to daemon"),
        }
    }
}
impl Error for ExecuteActionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ExecuteActionError::NoThread => None,
            ExecuteActionError::Serialize(serialize_error) => Some(serialize_error),
            ExecuteActionError::Send(send_error) => Some(send_error),
        }
    }
}

/// An instance of a connection to the daemon.
pub struct Client {
    /// The connection that will receive messages from the daemon.
    daemon_rx: Rx<FromDaemon>,
    /// The connection that will send messages to the daemon.
    daemon_tx: Tx<FromClient>,
    /// The list of [`Action`] the client can execute.
    actions: Vec<Action>,
    /// Pending queries made to the daemon.
    pending_queries: Arc<Mutex<HashMap<QueryId, Sender<Result<QueryReply, QueryError>>>>>,
}
impl Client {
    /// Creates a new [`Client`] and connects to the daemon.
    ///
    /// # Aguments
    ///
    /// * `bindings` - Prepared bindings with associated actions.
    pub fn connect(bindings: PreparedBindings) -> Result<Self, InstantiationError> {
        let daemon_socket = socket_from_daemon().map_err(InstantiationError::DaemonConnection)?;
        let mut daemon_rx = Rx::new(
            daemon_socket
                .try_clone()
                .map_err(InstantiationError::SocketCloning)?,
        );
        // TODO: Add timeout?
        let FromDaemon::Capabilities(capabilities) = daemon_rx
            .recv()
            .map_err(InstantiationError::CapabilitiesReceive)?
            .map_err(InstantiationError::CapabilitiesDeserialization)?
        else {
            return Err(InstantiationError::NoCapabilities);
        };

        // TODO: Request daemon capabilities now and make the DaemonHandle right away. Use the
        // handle to request new bindings and make DaemonHandle cloneable. In other words, clone
        // handle with capabilities instead of making handle with cloned daemon_tx.
        let next_query_id = NextQueryId::new();
        let pending_queries = Arc::new(Mutex::new(HashMap::new()));
        let mut daemon_tx = Tx::new(daemon_socket);
        let ctx_maker = || {
            DaemonHandle::new(
                daemon_tx.clone(),
                capabilities.clone(),
                next_query_id.clone(),
                pending_queries.clone(),
            )
        };

        let (bindings, prepared_actions) = bindings.deconstruct();
        let actions = prepared_actions
            .into_actions(ctx_maker)
            .map_err(InstantiationError::ThreadPool)?;

        daemon_tx
            .send(&FromClient::SetBindings(bindings))
            .map_err(InstantiationError::BindingSend)?
            .map_err(InstantiationError::BindingSerialization)?;

        Ok(Self {
            daemon_rx,
            daemon_tx,
            actions,
            pending_queries,
        })
    }
    /// Start the client.
    pub fn run(&mut self) -> Result<(), RunError> {
        loop {
            match self.daemon_rx.recv().map_err(RunError::SocketReceive)? {
                Ok(m) => match m {
                    FromDaemon::Execute(action_id) => match self.execute_action(action_id) {
                        Ok(_) => (),
                        Err(ExecuteActionError::Send(e)) => return Err(RunError::SocketSend(e)),
                        Err(e) => print_err(&e.with_context(|| "failed to execute action".into())),
                    },
                    FromDaemon::QueryReply { id, reply } => {
                        match self
                            .pending_queries
                            .lock()
                            .expect("should lock")
                            .remove(&id)
                        {
                            Some(sender) => {
                                if sender.send(reply).is_err() {
                                    eprintln!(
                                        "could not send query reply to thread, channel is closed"
                                    );
                                }
                            }
                            None => eprintln!("no channel to send the query reply to"),
                        }
                    }
                    FromDaemon::Capabilities(_) => (),
                },
                Err(e) => {
                    let ctx = "failed to serialize message from daemon, skipping";
                    print_err(&e.with_context(|| ctx.into()));
                }
            }
        }
    }
    /// Execute an action given its action_id
    fn execute_action(&mut self, action_id: ActionId) -> Result<(), ExecuteActionError> {
        let action = &self.actions[action_id.id() as usize];
        match action {
            Action::Custom(runnable) => runnable.run().map_err(|_| ExecuteActionError::NoThread),
            Action::Builtin(builtin_action) => match builtin_action {
                crate::action::BuiltinAction::SetPause(paused) => {
                    self.daemon_tx.send(&FromClient::SetPause(*paused))
                }
                crate::action::BuiltinAction::Close => self.daemon_tx.send(&FromClient::Close),
            }
            .map_err(ExecuteActionError::Send)?
            .map_err(ExecuteActionError::Serialize),
        }
    }
}
// TODO: Impl remaining functions.
