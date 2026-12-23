//! Logic for starting the daemon.

use std::{error::Error, fmt::Display};

use common_lib::daemon_capability::Capability;

use crate::{
    aggregator::{Aggregator, AggregatorHandle, Publisher},
    client_gateway::{Gateway, GatewayError},
    device_interface::input::{Input, InputError},
    ipc::connector::{self, ConnectorError, SocketServerError},
    logical_device::{
        LogicalDevice, LogicalDeviceCapability, LogicalDeviceError, LogicalDeviceHandle,
    },
    watcher::{ThreadExit, ThreadStatus, Watcher},
};

/// Different types of threads launched by the daemon.
#[derive(Debug, Clone)]
pub enum Thread {
    /// The router thread.
    ClientGateway,
    /// The input device interface thread.
    Input,
    /// The [`LogicalDevice`] thread.
    LogicalDevice,
    /// The socket server thread.
    SocketServer,
    /// The capability aggregator thread.
    Aggregator,
}
impl Display for Thread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Thread::ClientGateway => {
                write!(f, "router")
            }
            Thread::Input => {
                write!(f, "input interface")
            }
            Thread::LogicalDevice => {
                write!(f, "uinput interface")
            }
            Thread::SocketServer => {
                write!(f, "socket server")
            }
            Thread::Aggregator => {
                write!(f, "capability aggregator")
            }
        }
    }
}
/// Error during the daemon's runtime.
#[derive(Debug)]
pub enum RuntimeError {
    /// A thread terminated when it should not have.
    ClosedThread(ThreadError),
    /// Error when initializing the socket server.
    SocketServer(SocketServerError),
}
impl Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeError::ClosedThread(_) => {
                write!(f, "a thread quit when it should not have")
            }
            RuntimeError::SocketServer(_) => {
                write!(
                    f,
                    "failed to create the socket server, restarting the service might help"
                )
            }
        }
    }
}
impl Error for RuntimeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RuntimeError::ClosedThread(thread_error) => Some(thread_error),
            RuntimeError::SocketServer(socket_server_error) => Some(socket_server_error),
        }
    }
}

/// Launches the daemon.
///
/// # Return
///
/// This function should run forever, so it will only return on an error.
pub fn launch_daemon() -> RuntimeError {
    // Define channels.
    let (connector_to_gateway_tx, connector_to_gateway_rx) = crossbeam_channel::unbounded();
    let (logicaldevice_to_gateway_tx, logicaldevice_to_gateway_rx) = crossbeam_channel::unbounded();

    // Start socket server.
    let socket_server = match connector::create_socket_server() {
        Ok(s) => s,
        Err(e) => return RuntimeError::SocketServer(e),
    };
    let socket_server_handle =
        connector::listen_socket_server(socket_server, connector_to_gateway_tx);

    /// Start [`Aggregator`] that listens to capabilities.
    let mut aggregator = Aggregator::<Capability>::new();
    let logical_add = aggregator.make_publisher::<LogicalDeviceCapability>();
    let aggregator_handle = aggregator.listen();

    // Start UInput interface.
    let LogicalDeviceHandle {
        handle: logical_device_handle,
        simulated_tx_maker,
        physical_tx_maker,
    } = LogicalDevice::new(logicaldevice_to_gateway_tx).launch();

    // Start Input interface.
    let input_handle = Input::new(physical_tx_maker).launch();

    // Start Router.
    let gateway_handle = Gateway::new(
        logicaldevice_to_gateway_rx,
        connector_to_gateway_rx,
        simulated_tx_maker,
    )
    .launch();
    // Wait for a thread to exit. If it does, error out, the threads should run forever.
    let watcher: Watcher<Thread, ExitError> = Watcher::new();
    watcher.watch_thread_into(Thread::SocketServer, socket_server_handle);
    watcher.watch_thread_into(Thread::LogicalDevice, logical_device_handle);
    watcher.watch_thread_into(Thread::Input, input_handle);
    watcher.watch_thread_into(Thread::ClientGateway, gateway_handle);
    watcher.watch_thread_into(Thread::Aggregator, aggregator_handle);

    // TODO: Add some capability aggregator. Have the aggregator create some "senders<T: Into<Capabiltiy>>".
    // Give them to  the logical device and compositor interface so that when their capabilities
    // update, they can notifiy the aggregator. You can then ask the aggregator for the capabilities.
    // Define LogicalDeviceCapability and same for compositor in the respective subsystem, but implement the conversion to
    // Capabiltiy in the core.
    //
    // The aggregator then has copiable handles, a bit like how the compositor interface acts as the
    // handle to the compositor client, and those handles are given to the client endpoint.

    // Wait until a fatal error from a thread occur that is not caused by the death of another core
    // thread.
    let e = loop {
        let ThreadExit {
            key: thread,
            status,
        } = watcher
            .rx()
            .recv()
            .expect("watcher should be alive until the end of the scope");
        match status {
            ThreadStatus::Returned(ExitError::PeerCoreThreadDied) => continue,
            ThreadStatus::Returned(ExitError::Execution(error)) => {
                break ThreadError::UnexpectedExit { thread, error };
            }
            ThreadStatus::Panicked(formatted_panic) => {
                break ThreadError::Panic {
                    thread,
                    formatted_panic,
                };
            }
        }
    };
    RuntimeError::ClosedThread(e)
}

/// What type of error the thread encountered.
enum ExitError {
    /// The death of another thread from the core caused the error.
    PeerCoreThreadDied,
    /// An error that was not caused by the death of another core thread occured while running the thread.
    Execution(Box<dyn Error + Send + 'static>),
}
// Implement From trait for capability conversion to [`Capability`].
impl From<LogicalDeviceCapability> for Capability {
    fn from(value: LogicalDeviceCapability) -> Self {
        match value {
            LogicalDeviceCapability::SendAbsoluteMotion => Capability::SendAbsoluteMotion,
        }
    }
}
// Implement From trait for error conversion to [`ExitError`].
impl From<ConnectorError> for ExitError {
    fn from(value: ConnectorError) -> Self {
        match value {
            e @ ConnectorError::ClosedSocketReceiver => ExitError::Execution(Box::new(e)),
            e @ ConnectorError::ConsecutiveStreamErrors(_) => ExitError::Execution(Box::new(e)),
        }
    }
}
impl From<LogicalDeviceError> for ExitError {
    fn from(value: LogicalDeviceError) -> Self {
        match value {}
    }
}
impl From<InputError> for ExitError {
    fn from(value: InputError) -> Self {
        match value {
            InputError::ClosedLogicalDevice => ExitError::PeerCoreThreadDied,
        }
    }
}
impl From<GatewayError> for ExitError {
    fn from(value: GatewayError) -> Self {
        match value {
            GatewayError::ClosedLogicalDevice => ExitError::PeerCoreThreadDied,
            GatewayError::ClosedConnector => ExitError::PeerCoreThreadDied,
        }
    }
}
impl From<()> for ExitError {
    fn from(_: ()) -> Self {
        ExitError::PeerCoreThreadDied
    }
}

/// Error while running a thread.
#[derive(Debug)]
pub enum ThreadError {
    /// The thread panicked.
    Panic {
        thread: Thread,
        formatted_panic: String,
    },
    /// The thread exited unexpectedly. (This should be impossible, the thread loop only exits on panics)
    UnexpectedExit {
        thread: Thread,
        error: Box<dyn Error>,
    },
}
impl Display for ThreadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ThreadError::Panic {
                thread,
                formatted_panic,
            } => {
                write!(f, "{thread} panicked: {formatted_panic}")
            }
            ThreadError::UnexpectedExit { thread, error: _ } => {
                write!(f, "{thread} exited unexpectedly")
            }
        }
    }
}
impl Error for ThreadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ThreadError::Panic {
                thread: _,
                formatted_panic: _,
            } => None,
            ThreadError::UnexpectedExit { thread: _, error } => Some(error.as_ref()),
        }
    }
}
