//! Named-pipe transport shared by the daemon and the app (P1.1); neither side logs params or results (L5, C4).

pub mod client;
pub mod framing;
pub mod home;
pub mod owner;
pub mod queue;
pub mod server;

pub use client::{
    CallError, Client, ClientConfig, ConnectError, ConnectNotice, Connection, Notifications,
    connect_existing, connect_or_start, quit_mismatched,
};
pub use owner::{CurrentUserOwnerCheck, OwnerCheckError, PipeOwnerCheck};
pub use queue::{NOTIFICATION_BOUND, NotificationQueue};
