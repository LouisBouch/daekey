//! Handles connecting to the compositor and retrieving/sending data from/to it.

mod client;
mod request;

/// The user interface to the compositor.
use smithay_client_toolkit::{
    delegate_registry,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{Capability, SeatHandler, SeatState},
};
use wayland_client::{Connection, QueueHandle, globals::registry_queue_init, protocol::wl_seat};

// TODO: Actually implement interface to the compositor. Reference old daekey project.
// Capability-wise,store it in the interface.

/// Interfaces with the compositor.
pub struct Interface {}

impl Interface {
    // TODO: Return the Interface+some struct that allows the creation of update channels. That is,
    // you can call updater.subscribe_output() to get a channel that will receive output updates.
    fn init() {
        let conn = Connection::connect_to_env().unwrap();

        let (globals, mut event_queue) = registry_queue_init(&conn).unwrap();
        let qh = event_queue.handle();

        let mut list_seats = ListSeats {
            registry_state: RegistryState::new(&globals),
            seat_state: SeatState::new(&globals, &qh),
        };

        event_queue.blocking_dispatch(&mut list_seats).unwrap();

        println!("Available seats:");

        for seat in list_seats.seat_state.seats() {
            if let Some(info) = list_seats.seat_state.info(&seat) {
                println!("{info}");
            }
        }
    }
}

struct ListSeats {
    seat_state: SeatState,
    registry_state: RegistryState,
}

impl SeatHandler for ListSeats {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {
        // Not applicable
    }

    fn new_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
        // Not applicable
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
        // Not applicable
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {
        // Not applicable
    }
}

delegate_registry!(ListSeats);

impl ProvidesRegistryState for ListSeats {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    registry_handlers!(SeatState);
}

smithay_client_toolkit::delegate_dispatch2!(ListSeats);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn main_test() {}
}
// cargo test compositor_interface -- --show-output
