//! Holds different structure pertaining to action that can be excuted.

use std::sync::Arc;

use crate::{daemon_handle::DaemonHandle, thread_pool::{NoAvailableThread, ThreadPool}};

/// Action that can be executed directly on the thread.
#[derive(Clone, Copy, Debug)]
// TODO: Reexport for use by user.
pub enum BuiltinAction {
    /// If `true`, pauses the bindings.
    SetPause(bool),
    /// Disconnects the process from the daemon.
    Close,
}
/// The closure associated with the action.
pub struct Runnable {
    /// The closure that will run.
    // TODO: Find elegant way to handle DaemonHandle error. Maybe return type?
    pub closure: Arc<dyn Fn(&mut DaemonHandle) + Send + Sync>,
    /// Parked threads to be used by closures.
    pub thread_pool: ThreadPool<DaemonHandle>,
}
impl Runnable {
    /// Run the closure associated with the [`Runnable`] using its threadpool.
    pub fn run(&self) -> Result<(), NoAvailableThread>{
        let c = self.closure.clone();
        self.thread_pool.try_spawn(move |handle| c(handle))
    }
}
/// An action taken by the [`Client`].
pub enum Action {
    /// Run a custom action using a closure.
    Custom(Runnable),
    /// Action that can be executed directly on the thread.
    Builtin(BuiltinAction),
}
