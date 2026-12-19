//! Aggregates sets of values from different publishers.

use std::{
    collections::HashMap, error::Error, fmt::Display, hash::Hash, marker::PhantomData,
    thread::JoinHandle,
};

use common_lib::id_channel::{self, IdGenerator, TxMaker, TxWrap, WrappedMessage};
use crossbeam_channel::Receiver;
use enumset::{EnumSet, EnumSetType};

//TODO: NEXT Implement the aggregator.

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
/// Allows sending information back to the [`Aggregator`].
pub struct Publisher<T: EnumSetType, U> {
    /// Channel to send update to [`Aggregator`].
    tx: TxWrap<SourceId, EnumSet<T>>,
    _t: PhantomData<(fn() -> T, fn() -> U)>,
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
/// Holds the aggregated values.
pub struct Aggregator<T: EnumSetType> {
    /// A set of values for each source the [`Aggregator`] is watching over.
    sources: HashMap<SourceId, EnumSet<T>>,
    /// Makes sender for the sources..
    tx_maker: TxMaker<SourceIdGen, EnumSet<T>>,
    /// Receives the update from the sources.
    update_recv: Receiver<WrappedMessage<SourceId, EnumSet<T>>>,
}

impl<T: EnumSetType> Aggregator<T> {
    pub fn new() -> Self {
        let (tx_maker, update_recv) = id_channel::TxMaker::new();
        Self {
            sources: HashMap::new(),
            tx_maker,
            update_recv,
        }
    }
    /// Create [`Publisher`] that will send updated sets of values.
    pub fn make_publisher<U: Into<T> + EnumSetType>(&mut self) -> Publisher<T, U> {
        Publisher::new(self.tx_maker.generate_tx())
    }
    /// Obtain the current union of all sets the [`Aggregator`] is keeping track of.
    pub fn aggregate(&self) -> EnumSet<T> {
        self.sources
            .values()
            .fold(EnumSet::empty(), |acc, v| acc.union(*v))
    }
    /// Start listening for updates from [`Publisher`]s.
    pub fn listen(mut self) -> JoinHandle<()> {
        // TODO: Make return value of handle Result<(), AggregatorError> where it errors out if a
        // publisher disconnects.
        // Also, find a way to request the aggregate somehow.
        todo!()
    }
}
