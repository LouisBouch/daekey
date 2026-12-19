//! Define channels that wrap ids when sending messages.

use std::fmt::Debug;

use crossbeam_channel::{Receiver, SendError, Sender};

/// Enforces the generation of ids.
pub trait IdGenerator {
    type Id: Copy + Eq + PartialEq + Debug;
    fn next_id(&mut self) -> Self::Id;
}
// TODO: Add a macro_rule to automatically generate an Id and IdGenerator for a type that only holds
// a u64.

/// Wrapper around a message to include sender id.
pub struct WrappedMessage<I, M> {
    /// Id of the device sending the message.
    pub id: I,
    /// Message to send.
    pub message: M,
}
/// Sender of wrapped messages.
pub struct TxWrap<I, M> {
    /// Id of the device that uses the sender.
    id: I,
    /// Sender channel.
    sender: Sender<WrappedMessage<I, M>>,
}
impl<I: Copy, M> TxWrap<I, M> {
    fn new(id: I, sender: Sender<WrappedMessage<I, M>>) -> Self {
        Self { id, sender }
    }
    pub fn send(&self, message: M) -> Result<(), SendError<WrappedMessage<I, M>>> {
        self.sender.send(WrappedMessage {
            id: self.id,
            message,
        })
    }
    /// Obtain the id of the sender.
    pub fn id(&self) -> I {
        self.id
    }
}
/// Creates senders with increasing ids.
pub struct TxMaker<G: IdGenerator, M> {
    /// Generator of ids for the devices.
    id_gen: G,
    /// Sender channel to copy when creating [`TxWrap`].
    sender: Sender<WrappedMessage<G::Id, M>>,
}
impl<G: IdGenerator + Default, M> TxMaker<G, M> {
    /// Create new [`TxMaker`] and return alongside it the [`Receiver`] that will receiver messages
    /// from the created [`TxWrap`].
    pub fn new() -> (Self, Receiver<WrappedMessage<G::Id, M>>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        (
            Self {
                sender: tx,
                id_gen: Default::default(),
            },
            rx,
        )
    }
    /// Generate a new sender and increment the id for the next sender.
    pub fn generate_tx(&mut self) -> TxWrap<G::Id, M> {
        TxWrap::new(self.id_gen.next_id(), self.sender.clone())
    }
}
