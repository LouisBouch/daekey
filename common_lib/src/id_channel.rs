//! Define channels that wrap ids when sending messages.

use std::fmt::Debug;

use crossbeam_channel::{Receiver, SendError, Sender};

/// Enforces the generation of ids.
pub trait IdGenerator {
    type Id: Copy + Eq + PartialEq + Debug;
    fn next_id(&mut self) -> Self::Id;
}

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
    /// Sender channel.
    sender: Sender<WrappedMessage<G::Id, M>>,
}
impl<G: IdGenerator + Default, M> TxMaker<G, M> {
    fn new(sender: Sender<WrappedMessage<G::Id, M>>) -> Self {
        Self {
            sender,
            id_gen: Default::default(),
        }
    }
    /// Generate a new sender and increment the id for the next sender.
    pub fn generate_tx(&mut self) -> TxWrap<G::Id, M> {
        TxWrap::new(self.id_gen.next_id(), self.sender.clone())
    }
}
/// Createa a receiver with a maker that creates senders. The sender wraps every message in a unique
/// id that only itself possesses.
pub fn make_id_channel<G: IdGenerator + Default, M>()
-> (TxMaker<G, M>, Receiver<WrappedMessage<G::Id, M>>) {
    let (tx, rx) = crossbeam_channel::unbounded();
    (TxMaker::new(tx), rx)
}
