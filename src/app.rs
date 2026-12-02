//! Window state: the pairing screen until an ANCS session starts, then the stream.

use std::collections::HashMap;

use bluer::Address;
use futures::{StreamExt as _, channel::mpsc::UnboundedReceiver};
use gpui_kit::*;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    ancs::Action,
    assets::FONT_FAMILY,
    model::{Command, Event, Notification, PhoneInfo},
    style,
};

pub struct Session {
    pub address: Address,
    pub name: SharedString,
}

pub struct Ink {
    commands: UnboundedSender<Command>,
    pub adapter: Option<SharedString>,
    pub failure: Option<SharedString>,
    pub notice: Option<SharedString>,
    pub phones: Vec<PhoneInfo>,
    pub passkey: Option<u32>,
    pub session: Option<Session>,
    /// Newest first.
    pub notifications: Vec<Notification>,
    pub app_names: HashMap<String, SharedString>,
}

impl Ink {
    pub fn new(
        commands: UnboundedSender<Command>,
        mut events: UnboundedReceiver<Event>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this.update(cx, |this, cx| this.apply(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            commands,
            adapter: None,
            failure: None,
            notice: None,
            phones: Vec::new(),
            passkey: None,
            session: None,
            notifications: Vec::new(),
            app_names: HashMap::new(),
        }
    }

    fn apply(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Ready { adapter } => self.adapter = Some(adapter.into()),
            Event::Failed(message) => self.failure = Some(message.into()),
            Event::Notice(message) => self.notice = Some(message.into()),
            Event::Phone(phone) => {
                match self.phones.iter_mut().find(|p| p.address == phone.address) {
                    Some(existing) => *existing = phone,
                    None => self.phones.push(phone),
                }
                self.phones
                    .sort_by_key(|p| (!p.connected, !p.paired, p.name.clone()));
            }
            Event::PhoneRemoved(address) => self.phones.retain(|p| p.address != address),
            Event::Passkey(passkey) => self.passkey = passkey,
            Event::SessionStarted { address, name } => {
                self.passkey = None;
                self.notice = None;
                self.notifications.clear();
                self.session = Some(Session {
                    address,
                    name: name.into(),
                });
            }
            Event::SessionEnded { address } => {
                if self.session.as_ref().is_some_and(|s| s.address == address) {
                    self.session = None;
                    self.notifications.clear();
                    self.app_names.clear();
                }
            }
            Event::Notification(notification) => {
                self.notifications.retain(|n| n.uid != notification.uid);
                let at = self
                    .notifications
                    .iter()
                    .position(|n| n.date < notification.date)
                    .unwrap_or(self.notifications.len());
                self.notifications.insert(at, notification);
            }
            Event::NotificationRemoved(uid) => self.notifications.retain(|n| n.uid != uid),
            Event::AppName { app_id, name } => {
                if !name.is_empty() {
                    self.app_names.insert(app_id, name.into());
                }
            }
        }
        cx.notify();
    }

    pub fn send(&mut self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn perform(&mut self, uid: u32, action: Action, cx: &mut Context<Self>) {
        self.send(Command::Perform { uid, action });
        if action == Action::Negative {
            // Optimistic: the phone confirms with a Removed event.
            self.notifications.retain(|n| n.uid != uid);
            cx.notify();
        }
    }

    pub fn app_name(&self, notification: &Notification) -> SharedString {
        if let Some(name) = self.app_names.get(&notification.app_id) {
            return name.clone();
        }
        let id = &notification.app_id;
        id.rsplit('.')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Notification")
            .to_owned()
            .into()
    }
}

impl Render for Ink {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = if self.session.is_some() {
            self.render_stream(window, cx)
        } else {
            self.render_pairing(window, cx)
        };
        div()
            .size_full()
            .font_family(FONT_FAMILY)
            .bg(style::background())
            .text_color(style::text())
            .child(screen)
    }
}
