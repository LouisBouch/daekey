//! Available capabilities for the daemon.

use enumset::EnumSetType;
use serde::{Deserialize, Serialize};

/// A capability the daemon can implement.
#[derive(EnumSetType, Serialize, Deserialize, Debug)]
pub enum Capability {
    /// Sending absolute mouse position to the compositor.
    SendAbsoluteMotion,
    /// Get the cursor position on the screen.
    GetCursorPos,
}



