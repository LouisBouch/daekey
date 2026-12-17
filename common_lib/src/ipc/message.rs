//! Holds differents types of messages that can be sent across processes.

use std::error::Error;
use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::bindings::{ActionId, Bindings};
use crate::daemon_capability::Capability;
use crate::input::{AbsoluteAxisCode, KeyCode, KeyState, Modifiers, RelativeAxisCode};
use enumset::EnumSet;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
/// A request to the logical device.
pub enum Request {
    /// Send a key with a specific [`KeyState`].
    SendKey {
        key_code: KeyCode,
        key_state: KeyState,
    },
    /// Send a quick key press and then release.
    SendKeyTap {
        key_code: KeyCode,
        modifiers: Modifiers,
    },
    /// Send a relative value motion. (Ex. Mouse movement/scroll)
    SendRelativeMotion {
        relative_axis: RelativeAxisCode,
        value: i32,
    },
    /// Send an absolute value motion. (Ex. Mouse movement to specific point on screen)
    // TODO: value here is in pixel, but needs to be converted to screenspace coordinates.
    SendAbsoluteMotion {
        absolute_axis: AbsoluteAxisCode,
        value: i32,
    },
}
impl NeedsCapabilities for Request {
    fn required_capabilities(&self) -> EnumSet<Capability> {
        match self {
            Request::SendAbsoluteMotion { .. } => EnumSet::from(Capability::SendAbsoluteMotion),
            Request::SendRelativeMotion { .. }
            | Request::SendKey { .. }
            | Request::SendKeyTap { .. } => EnumSet::empty(),
        }
    }
}
/// Request to daemon that needs a reply.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Query {
    /// Get the mouse position on the screen.
    GetMousePos,
}
impl NeedsCapabilities for Query {
    fn required_capabilities(&self) -> EnumSet<Capability> {
        match self {
            Query::GetMousePos => EnumSet::from(Capability::GetCursorPos),
        }
    }
}
/// A message to the daemon from a connected client.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum FromClient {
    /// Send requests to daemon.
    Requests(Vec<Request>),
    /// Query to daemon that needs a reply.
    /// The id is unique per client connection.
    Query { id: QueryId, query: Query },
    /// If `true`, it essentially unbinds every key.
    SetPause(bool),
    /// Set bindings for the client.
    SetBindings(Bindings),
    /// Close the connection.
    Close,
}
impl NeedsCapabilities for FromClient {
    fn required_capabilities(&self) -> EnumSet<Capability> {
        match self {
            FromClient::Requests(requests) => requests.iter().fold(EnumSet::empty(), |all, cap| {
                all | cap.required_capabilities()
            }),
            FromClient::Query { query, .. } => query.required_capabilities(),
            FromClient::SetPause(_) | FromClient::SetBindings(_) | FromClient::Close => {
                EnumSet::empty()
            }
        }
    }
}

/// Thread safe id generator.
#[derive(Debug, Clone)]
pub struct NextQueryId(Arc<AtomicU64>);
impl NextQueryId {
    pub fn new() -> Self {
        NextQueryId(Arc::new(AtomicU64::new(0)))
    }
    /// Return the next query id and increment to the next one.
    pub fn next(&mut self) -> QueryId {
        QueryId(self.0.fetch_add(1, Ordering::Relaxed))
    }
}
/// Id for a query from the client.
#[derive(Serialize, Deserialize, Copy, Clone, Debug, Hash, PartialEq, Eq)]
pub struct QueryId(u64);
/// Position of the mouse on the screen.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MousePos {
    pub x: i32,
    pub y: i32,
}
/// Reply from client query.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum QueryReply {
    /// Mouse position with relative to 0,0.
    MousePos(MousePos),
    /// Available capabilities for the daemon.
    Capabilities(EnumSet<Capability>),
}
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum QueryError {
    /// Query failed because of missing daemon capabilities.
    /// Holds missing capabilities.
    MissingCapabilities(EnumSet<Capability>),
    /// Failed to execute query because of error.
    /// Contains the formatted error,
    UnexpectedFailure(String),
}
impl Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryError::MissingCapabilities(enum_set) => {
                write!(f, "daemon is missing capabilities: {enum_set:?}")
            }
            QueryError::UnexpectedFailure(error) => {
                write!(f, "query failed in the daemon: {error}")
            }
        }
    }
}
impl Error for QueryError {}
/// A message from the daemon.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum FromDaemon {
    /// Execute a specific action.
    Execute(ActionId),
    /// The reply to a query.
    QueryReply {
        id: QueryId,
        reply: Result<QueryReply, QueryError>,
    },
}

/// The implementor needs capabilities to function.
pub trait NeedsCapabilities {
    fn required_capabilities(&self) -> EnumSet<Capability>;
}
