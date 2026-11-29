//! Named-pipe transport shared by the daemon and the app (P1.1).
//!
//! - [`home`]: svapna home resolution as a pure function (K31), its files, and
//!   the per-user, per-home pipe name (S1, K14).
//! - [`framing`]: newline-delimited JSON with the 16 MiB line limit (W1, W2).
//! - [`server`]: the daemon's listener (S2 to S4, L6).
//! - [`owner`]: the client's injectable pipe-owner check (C0, K18).
//! - [`client`]: `connect_or_start`, the version rule and the client
//!   connection (C1 to C4).
//!
//! Neither side logs params or results (L5, C4); IPC log lines hold the
//! direction, method name and request id only.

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
