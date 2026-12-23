//! Aggregates sets of values from different publishers.

use std::{
    collections::HashMap, error::Error, fmt::Display, hash::Hash, marker::PhantomData,
    thread::JoinHandle,
};

use common_lib::id_channel::{self, IdGenerator, TxMaker, TxWrap, WrappedMessage};
use crossbeam_channel::{Receiver, Sender};
use enumset::{EnumSet, EnumSetType};


#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourceId(u64);
pub struct SourceIdGen {
    next_id: SourceId,
}
impl Default for SourceIdGen {
    fn default() -> Self {
        Self {
            next_id: SourceId(0),
        }
    }
}
impl IdGenerator for SourceIdGen {
    type Id = SourceId;

    fn next_id(&mut self) -> Self::Id {
        let next_id = self.next_id;
        self.next_id = SourceId(next_id.0 + 1);
        next_id
    }
}

/// Error when sending update to [`Aggregator`].
#[derive(Debug)]
pub struct SendUpdateError;
impl Display for SendUpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "failed to send update to aggregator, receiver is closed")
    }
}
impl Error for SendUpdateError {}

#[derive(Debug)]
pub enum RequestError {
    /// Associated [`Aggregator`] is closed.
    Closed,
    /// Request timed out.
    Timeout,
}
impl Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RequestError::Closed => write!(
                f,
                "failed to send request to aggregator, receiver is closed"
            ),
            RequestError::Timeout => write!(f, "request failed, reply timed out"),
        }
    }
}
impl Error for RequestError {}
/// Allows sending information back to the [`Aggregator`].
///
/// * `T` - Type the [`Aggregator`] knows about.
/// * `U` - Type the user of the [`Publisher`] knows about.
pub struct Publisher<T: EnumSetType, U> {
    /// Channel to send update to [`Aggregator`].
    tx: TxWrap<SourceId, EnumSet<T>>,
    _t: PhantomData<fn() -> U>,
}
impl<T: EnumSetType, U: Into<T> + EnumSetType> Publisher<T, U> {
    fn new(tx: TxWrap<SourceId, EnumSet<T>>) -> Self {
        Publisher {
            tx,
            _t: PhantomData::default(),
        }
    }
    /// Send updated set to the [`Aggregator`].
    pub fn send_update(&self, update: EnumSet<U>) -> Result<(), SendUpdateError> {
        let set: EnumSet<T> = update.into_iter().map(|v| v.into()).collect();
        self.tx.send(set).map_err(|_| SendUpdateError)
    }
}
impl<T: EnumSetType, U> Drop for Publisher<T, U> {
    fn drop(&mut self) {
        let _ = self.tx.send(EnumSet::empty());
    }
}
/// Makes reuqests for aggregate to [`Aggregator`].
pub struct AggregatorHandle<T: EnumSetType> {
    /// Sends request with oneshot channel to the request receiver.
    tx: Sender<Sender<EnumSet<T>>>,
}
impl<T: EnumSetType> AggregatorHandle<T> {
    fn new(tx: Sender<Sender<EnumSet<T>>>) -> Self {
        AggregatorHandle { tx }
    }
    /// Get the aggregate from the [`Aggregator`].
    pub fn get_aggregate(&self) -> Result<EnumSet<T>, RequestError> {
        let (tx, rx) = crossbeam_channel::bounded(1);
        self.tx.send(tx).map_err(|_| RequestError::Closed)?;
        // TODO: Add timeout.
        rx.recv().map_err(|_| RequestError::Closed)
    }
}
/// Holds the aggregated values.
pub struct Aggregator<T: EnumSetType> {
    /// A set of values for each source the [`Aggregator`] is watching over.
    sources: HashMap<SourceId, EnumSet<T>>,
    /// Makes sender for the sources..
    tx_maker: TxMaker<SourceIdGen, EnumSet<T>>,
    /// Receives the update from the sources.
    update_rx: Receiver<WrappedMessage<SourceId, EnumSet<T>>>,

    /// Receives requests from handles and uses the oneshot to answer.
    request_rx: Receiver<Sender<EnumSet<T>>>,
    /// Sends request with oneshot channel to the request receiver.
    request_tx: Sender<Sender<EnumSet<T>>>,
}

impl<T: EnumSetType + 'static> Aggregator<T> {
    pub fn new() -> Self {
        let (tx_maker, update_rx) = id_channel::TxMaker::new();
        let (request_tx, request_rx) = crossbeam_channel::unbounded();
        Self {
            sources: HashMap::new(),
            tx_maker,
            update_rx,
            request_rx,
            request_tx,
        }
    }
    /// Create [`Publisher`] that will send updated sets of values.
    pub fn make_publisher<U: Into<T> + EnumSetType>(&mut self) -> Publisher<T, U> {
        Publisher::new(self.tx_maker.generate_tx())
    }
    pub fn make_handle(&self) -> AggregatorHandle<T> {
        AggregatorHandle::new(self.request_tx.clone())
    }
    /// Obtain the current union of all sets the [`Aggregator`] is keeping track of.
    fn aggregate(&self) -> EnumSet<T> {
        self.sources
            .values()
            .fold(EnumSet::empty(), |acc, v| acc.union(*v))
    }
    /// Start listening for updates from [`Publisher`]s.
    pub fn listen(mut self) -> JoinHandle<()> {
        std::thread::spawn(move || -> () {
            loop {
                crossbeam_channel::select_biased! {
                    recv(self.update_rx) -> c_mes => {
                        let WrappedMessage { id, message } = c_mes.expect("aggregator holds sender for its lifetime, channel shoud not close");
                        self.sources.insert(id, message);
                    },
                    recv(self.request_rx) -> c_mes => {
                        let sender = c_mes.expect("aggregator holds sender for its lifetime, channel shoud not close");
                        let _ = sender.send(self.aggregate()).is_err();
                    }
                }
            }
        })
    }
}
