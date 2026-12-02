//! Messages between the Bluetooth worker and the UI.

use bluer::Address;
use chrono::NaiveDateTime;

use crate::ancs::{Action, Category, EventFlags};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneInfo {
    pub address: Address,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub uid: u32,
    pub category: Category,
    pub flags: EventFlags,
    pub app_id: String,
    pub title: String,
    pub subtitle: String,
    pub message: String,
    pub date: Option<NaiveDateTime>,
    pub positive_label: String,
    pub negative_label: String,
}

#[derive(Debug, Clone)]
pub enum Event {
    /// Advertising started on the named adapter.
    Ready {
        adapter: String,
    },
    Failed(String),
    /// A recoverable problem worth telling the user about.
    Notice(String),
    Phone(PhoneInfo),
    PhoneRemoved(Address),
    /// Passkey shown while pairing; `None` once pairing finishes.
    Passkey(Option<u32>),
    SessionStarted {
        address: Address,
        name: String,
    },
    SessionEnded {
        address: Address,
    },
    Notification(Notification),
    NotificationRemoved(u32),
    AppName {
        app_id: String,
        name: String,
    },
}

#[derive(Debug, Clone)]
pub enum Command {
    Connect(Address),
    Disconnect(Address),
    Forget(Address),
    Perform {
        uid: u32,
        action: Action,
    },
    /// Restore the adapter's name and visibility, then acknowledge.
    Shutdown(std::sync::mpsc::Sender<()>),
}
