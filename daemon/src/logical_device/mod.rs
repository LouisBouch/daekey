//! Receives device events and handles them.

use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fmt::{Debug, Display},
    hash::Hash,
    thread::JoinHandle,
};

use common_lib::{
    bindings::{ActionId, BindingPolicy, Bindings}, daemon_capability::Capability, id_channel::{IdGenerator, TxMaker, TxWrap, WrappedMessage}, input::KeyCode
};
use crossbeam_channel::{Receiver, Sender};
use enumset::EnumSetType;

use crate::{aggregator::Publisher, client_gateway::FromLogicalDevice, device_interface::uinput::UInput};

use common_lib::ipc::message::Request;

mod state;

/// List of extra capabilities the logical device offers.
#[derive(EnumSetType)]
pub enum LogicalDeviceCapability {
    /// Sending absolute mouse position to the compositor.
    SendAbsoluteMotion,
}

/// A message to the logical device from a physical one.
#[derive(Clone, Debug)]
pub enum FromPhysicalDevice {
    /// Request actions from the logical device.
    Request(Vec<Request>),
    /// Close the connection.
    Close,
    /// Resync a device by setting the currently held keys for the device.
    Sync(HashSet<KeyCode>),
}
/// Message from a simulated device.
#[derive(Clone, Debug)]
pub enum FromSimulatedDevice {
    /// Request actions from the logical device.
    Request(Vec<Request>),
    /// Set bindings for the client.
    SetBindings(Bindings),
    /// If `true`, it essentially unbinds every key.
    SetPause(bool),
    /// Close the connection.
    Close,
}

/// A simulated device's id. Comes from client requests.
/// A device of this type will WILL NOT trigger bindings.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct SimulatedId(u64);
pub struct SimulatedIdGen {
    next_id: SimulatedId,
}
impl Default for SimulatedIdGen {
    fn default() -> Self {
        Self {
            next_id: SimulatedId(0),
        }
    }
}
impl IdGenerator for SimulatedIdGen {
    type Id = SimulatedId;

    fn next_id(&mut self) -> Self::Id {
        let next_id = self.next_id;
        self.next_id = SimulatedId(next_id.0 + 1);
        next_id
    }
}
/// Wraps a message for the logical device with the incoming simulated device's [`SimulatedId`].
pub type WrappedSimulatedMessage = WrappedMessage<SimulatedId, FromSimulatedDevice>;
/// Sender that ensures messages are wrapped with the simulated device's [`SimulatedId`].
pub type SimulatedTx = TxWrap<SimulatedId, FromSimulatedDevice>;
/// Creates simulated senders to the logical device with increasing ids.
pub type SimulatedTxMaker = TxMaker<SimulatedIdGen, FromSimulatedDevice>;

/// A physical device's id. Comes from an actual physical device.
/// A device of this type will WILL trigger bindings.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct PhysicalId(u64);
pub struct PhysicalIdGen {
    next_id: PhysicalId,
}
impl Default for PhysicalIdGen {
    fn default() -> Self {
        Self {
            next_id: PhysicalId(0),
        }
    }
}
impl IdGenerator for PhysicalIdGen {
    type Id = PhysicalId;

    fn next_id(&mut self) -> Self::Id {
        let next_id = self.next_id;
        self.next_id = PhysicalId(next_id.0 + 1);
        next_id
    }
}

/// Wraps a message for the logical device with the incoming physical device's [`PhysicalId`].
pub type WrappedPhysicalMessage = WrappedMessage<PhysicalId, FromPhysicalDevice>;
/// Sender that ensures messages are wrapped with the physical device's [`PhysicalId`].
pub type PhysicalTx = TxWrap<PhysicalId, FromPhysicalDevice>;
/// Creates physical senders to the logical device with increasing ids.
pub type PhysicalTxMaker = TxMaker<PhysicalIdGen, FromPhysicalDevice>;

/// What to execute when a key is released.
struct OnRelease {
    /// Whether to forward the key to the compositor or swallow it.
    policy: BindingPolicy,
    /// What [`ActionId`] need to be sent to what client with associated [`SimulatedId`].
    actions: HashMap<SimulatedId, Vec<ActionId>>,
}

/// Error while running the logical device.
#[derive(Debug)]
pub enum LogicalDeviceError {}
impl Display for LogicalDeviceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}
impl Error for LogicalDeviceError {}

/// Contents needed for the logical device runner to track and communicate with the logical device.
pub struct LogicalDeviceHandle {
    /// Handle for the running thread of the logical device.
    pub handle: JoinHandle<LogicalDeviceError>,
    /// A [`TxMaker`] for simulated devices.
    pub simulated_tx_maker: SimulatedTxMaker,
    /// A [`TxMaker`] for physical devices.
    pub physical_tx_maker: PhysicalTxMaker,
}

/// Acts as a singular device by managing all logical and physical requests.
pub struct LogicalDevice {
    /// Receiver for simulated device requests.
    simulated_rx: Receiver<WrappedSimulatedMessage>,
    /// Receiver for physical device requests.
    physical_rx: Receiver<WrappedPhysicalMessage>,
    /// Sender to the gateway.
    gateway_tx: Sender<FromLogicalDevice>,

    /// List of subscribed clients for each [`ModdedKey`].
    // TODO: Maybe turn it into a single [`Bindings`] map that returns a list of [`ActionId`] and
    // associated [`SimulatedId`] on match.
    client_bindings: HashMap<SimulatedId, Bindings>,
    /// Set of clients that are currently paused.
    paused_clients: HashSet<SimulatedId>,
    /// Stores info about what to do when key is released.
    release_map: HashMap<KeyCode, OnRelease>,

    /// Used to create virtual devices and send inputs to the compositor.
    uinput: UInput,

    /// Used to update the list of capabilities.
    capability_tx: Publisher<Capability, LogicalDeviceCapability>
}
impl LogicalDevice {
    // TODO: Get Rx from compositor to get output updates AND receive [`Publisher`] for aggregator.
    pub fn new(gateway_tx: Sender<FromLogicalDevice>) -> Self {
        todo!()
    }
    /// Start the logical device and return one [`TxMaker`] for each type of devices alongside the
    /// [`JoinHandle`] for the thread that will run.
    pub fn launch(self) -> LogicalDeviceHandle {
        todo!()
    }

    /// Handle message coming from simulated device.
    fn handle_physical_device_message(&mut self, message: WrappedPhysicalMessage) {
        todo!()
    }
    /// Handle message coming from simulated device.
    fn handle_simulated_device_message(&mut self, message: WrappedSimulatedMessage) {
        todo!()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn assert_send<T: Send + 'static>() {}
    #[test]
    // Ensure Send bounds are properly added.
    fn types_are_send() {
        assert_send::<PhysicalTx>();
        assert_send::<SimulatedTx>();
        assert_send::<PhysicalTxMaker>();
        assert_send::<SimulatedTxMaker>();
    }
}
