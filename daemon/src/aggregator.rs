//! Aggregates sets of values from different publishers.

use std::{collections::HashMap, hash::Hash, marker::PhantomData};

use enumset::EnumSet;

//TODO: NEXT Implement the aggregator.

// pub struct SourceId(u64);
// pub struct SourceIdGen {
//     next: SourceId,
// }
// impl SourceIdGen {
//     pub fn next(&mut self) -> SourceId {
//         let next = SourceId(self.next.0);
//         self.next = SourceId(self.next.0 + 1);
//         next
//     }
// }

// /// Gives a way to generate ids.
// pub trait IdGen<T: Id> {
//     fn next(&mut self) -> T;
// }

// impl SourceId {
//     /// Generates the [`SourceId`] that comes after the current one and increment the.
//     pub fn next(&mut self) -> SourceId;
// }
//
// /// Holds the aggregated values.
// pub struct Aggregator<T> {
//     sources: HashMap<EnumSet<>>
// }
//
//
// /// Allows sending information back to the [`Aggregator`].
// pub struct Publisher<T, U: Into<T>> {
// }


