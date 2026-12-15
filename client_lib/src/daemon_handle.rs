//! Handles the link to the app's API.

use std::collections::HashMap;
use std::ops::Sub;
use std::sync::{Arc, Mutex};
use std::{error::Error, fmt::Display};

use common_lib::daemon_capability::Capability;
use common_lib::ipc::channel::tx::{SendError, SerializeError};
use common_lib::ipc::message::{
    MousePos, NeedsCapabilities, NextQueryId, Query, QueryError, QueryId, QueryReply,
};
use common_lib::ipc::{channel::tx::Tx, message::FromClient};
use crossbeam_channel::{Receiver, Sender};
use enumset::EnumSet;

/// Error when trying to receive a query answer.
#[derive(Debug)]
pub enum QueryReplyError {
    /// Query timedout.
    Timedout,
    /// Channel to client has disconnected.
    Disconnected,
}
impl Display for QueryReplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QueryReplyError::Timedout => write!(f, "query has timed out"),
            QueryReplyError::Disconnected => write!(f, "channel to client is closed"),
        }
    }
}
impl Error for QueryReplyError {}
/// Error when executing a request to the daemon.
#[derive(Debug)]
pub enum RequestError {
    /// Daemon does not have the capabilities to answer the request.
    MissingCapabilities(EnumSet<Capability>),
    /// Failed to fulfill the querry.
    QueryError(QueryError),
    /// Received the wrong type of query reply.
    QueryReplyType(QueryReply),
    /// Failed to get reply
    QueryReply(QueryReplyError),
    /// Failed to serialzie the message to send.
    Serialize(SerializeError),
    /// Failed to send the message to the daemon.
    Send(SendError),
}
impl Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestError::Serialize(_) => {
                write!(f, "could not serialize message before sending")
            }
            RequestError::Send(_) => write!(f, "failed to send request to the daemon"),
            RequestError::QueryError(_) => write!(f, "daemon failed to execute the query"),
            RequestError::MissingCapabilities(enum_set) => write!(
                f,
                "missing the following capabilities to execute request: {enum_set:?}"
            ),
            RequestError::QueryReply(_) => write!(f, "failed to obtain the answer for the query"),
            RequestError::QueryReplyType(query_reply) => {
                write!(f, "wrong type of reply received: {query_reply:?}")
            }
        }
    }
}
impl Error for RequestError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RequestError::Serialize(serialize_error) => Some(serialize_error),
            RequestError::Send(send_error) => Some(send_error),
            RequestError::QueryError(query_error) => Some(query_error),
            RequestError::MissingCapabilities(_) => None,
            RequestError::QueryReply(query_reply_error) => Some(query_reply_error),
            RequestError::QueryReplyType(_) => None,
        }
    }
}

/// Used as an API for the app's functionalities.
// TODO: Store capabilities from the daemon as a HashSet. When a client calls a function that is not
// supported by the capabilities, return an error.
pub struct DaemonHandle {
    /// Outgoing connection to the daemon.
    connection: Tx<FromClient>,
    /// The daemon's capabilities.
    capabilities: EnumSet<Capability>,
    /// Next id value for daemon query.
    next_query_id: NextQueryId,
    /// One shot channel for pending queries made to the daemon.
    pending_queries: Arc<Mutex<HashMap<QueryId, Sender<Result<QueryReply, QueryError>>>>>,
}
impl DaemonHandle {
    pub(crate) fn new(
        connection: Tx<FromClient>,
        capabilities: EnumSet<Capability>,
        next_query_id: NextQueryId,
        pending_queries: Arc<Mutex<HashMap<QueryId, Sender<Result<QueryReply, QueryError>>>>>,
    ) -> Self {
        DaemonHandle {
            connection,
            capabilities,
            next_query_id,
            pending_queries,
        }
    }
    /// Get the mouse position on the screen.
    pub fn query_mouse_pos(&mut self) -> Result<MousePos, RequestError> {
        match self.inner_query_request(Query::GetMousePos)? {
            QueryReply::MousePos(mouse_pos) => Ok(mouse_pos),
            v @ _ => Err(RequestError::QueryReplyType(v)),
        }
    }
    /// Closes the connection with the daemon.
    pub fn exit(&mut self) -> Result<(), RequestError> {
        self.inner_request(FromClient::Close)
    }
    /// Create one shot return channel for the querry.
    fn create_one_shot(&mut self) -> (QueryId, Receiver<Result<QueryReply, QueryError>>) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        let id = self.next_query_id.next();
        self.pending_queries
            .lock()
            .expect("should lock")
            .insert(id, tx);
        (id, rx)
    }
    /// Query the daemon.
    fn inner_query_request(&mut self, query: Query) -> Result<QueryReply, RequestError> {
        let (id, rx) = self.create_one_shot();
        self.inner_request(FromClient::Query { id, query })?;
        // TODO: Add timeout.
        rx.recv()
            .map_err(|_| RequestError::QueryReply(QueryReplyError::Disconnected))?
            .map_err(RequestError::QueryError)
    }
    /// Send request to daemon.
    fn inner_request(&mut self, request: FromClient) -> Result<(), RequestError> {
        let required = request.required_capabilities();
        if !self.capabilities.is_superset(required) {
            return Err(RequestError::MissingCapabilities(
                self.capabilities.sub(required),
            ));
        }
        self.connection
            .send(&request)
            .map_err(RequestError::Send)?
            .map_err(RequestError::Serialize)?;
        Ok(())
    }
    //TODO: Implement api functions
}
