//! `ink --demo`: fake events for previewing the UI without a phone.

use chrono::{Duration, Local};
use futures::channel::mpsc::UnboundedSender;

use crate::{
    ancs::{Category, EventFlags},
    model::{Event, Notification},
};

pub fn send(events: &UnboundedSender<Event>) {
    let now = Local::now().naive_local();
    let address = "11:22:33:44:55:66".parse().unwrap();
    let mut all = vec![
        Event::Ready {
            adapter: "hci0".into(),
        },
        Event::SessionStarted {
            address,
            name: "JP’s iPhone".into(),
        },
    ];
    let items = [
        (
            Category::Social,
            0,
            "com.apple.MobileSMS",
            "Messages",
            "Ada Lovelace",
            "",
            "Are we still on for dinner at 7? I found a place near the station.",
            "Reply",
            "Clear",
        ),
        (
            Category::IncomingCall,
            2 | 8 | 16,
            "com.apple.mobilephone",
            "Phone",
            "Grace Hopper",
            "Incoming call",
            "",
            "Accept",
            "Decline",
        ),
        (
            Category::Email,
            0,
            "com.google.Gmail",
            "Gmail",
            "GitHub",
            "[jbisfun/ferry] CI passed",
            "All checks have passed on main · 4 successful checks",
            "",
            "",
        ),
        (
            Category::Schedule,
            2,
            "com.apple.mobilecal",
            "Calendar",
            "Standup",
            "in 10 minutes",
            "Zoom · 9:30 – 9:45 AM",
            "",
            "",
        ),
        (
            Category::Entertainment,
            0,
            "com.spotify.client",
            "Spotify",
            "New release",
            "",
            "Your Release Radar has been updated.",
            "",
            "",
        ),
    ];
    for (i, (category, flags, app_id, app, title, subtitle, message, pos, neg)) in
        items.into_iter().enumerate()
    {
        all.push(Event::AppName {
            app_id: app_id.into(),
            name: app.into(),
        });
        all.push(Event::Notification(Notification {
            uid: i as u32,
            category,
            flags: EventFlags(flags | if pos.is_empty() { 0 } else { 8 | 16 }),
            app_id: app_id.into(),
            title: title.into(),
            subtitle: subtitle.into(),
            message: message.into(),
            date: Some(now - Duration::minutes(i as i64 * 47)),
            positive_label: pos.into(),
            negative_label: neg.into(),
        }));
    }
    for event in all {
        let _ = events.unbounded_send(event);
    }
}
