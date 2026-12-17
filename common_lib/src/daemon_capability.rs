//! Available capabilities for the daemon.

use enumset::EnumSetType;
use serde::{Deserialize, Serialize};

/// Additional capabilities the daemon can implement.
///
/// If not listed here, then the daemon can execute it by default.
#[derive(EnumSetType, Serialize, Deserialize, Debug)]
pub enum Capability {
    /// Sending absolute mouse position to the compositor.
    SendAbsoluteMotion,
    /// Get the cursor position on the screen.
    GetCursorPos,
}



