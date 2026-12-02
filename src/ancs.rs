//! Apple Notification Center Service wire format.
//!
//! Spec: developer.apple.com/library/archive/documentation/CoreBluetooth/
//! Reference/AppleNotificationCenterServiceSpecification

use chrono::NaiveDateTime;
use uuid::{Uuid, uuid};

pub const SERVICE: Uuid = uuid!("7905F431-B5CE-4E99-A40F-4B1E122D00D0");
pub const NOTIFICATION_SOURCE: Uuid = uuid!("9FBF120D-6301-42D9-8C58-25E699A21DBD");
pub const CONTROL_POINT: Uuid = uuid!("69D1D8F3-45E1-49A8-9821-9BBDFDAAD9D9");
pub const DATA_SOURCE: Uuid = uuid!("22EAC6E9-24D6-4BB5-BE44-B36ACE7C7BFB");

const COMMAND_GET_NOTIFICATION_ATTRIBUTES: u8 = 0;
const COMMAND_GET_APP_ATTRIBUTES: u8 = 1;
const COMMAND_PERFORM_NOTIFICATION_ACTION: u8 = 2;

const ATTR_APP_IDENTIFIER: u8 = 0;
const ATTR_TITLE: u8 = 1;
const ATTR_SUBTITLE: u8 = 2;
const ATTR_MESSAGE: u8 = 3;
const ATTR_DATE: u8 = 5;
const ATTR_POSITIVE_ACTION_LABEL: u8 = 6;
const ATTR_NEGATIVE_ACTION_LABEL: u8 = 7;
const APP_ATTR_DISPLAY_NAME: u8 = 0;

/// Attributes requested for every notification, in response order.
const NOTIFICATION_ATTRIBUTES: [(u8, Option<u16>); 7] = [
    (ATTR_APP_IDENTIFIER, None),
    (ATTR_TITLE, Some(128)),
    (ATTR_SUBTITLE, Some(128)),
    (ATTR_MESSAGE, Some(1024)),
    (ATTR_DATE, None),
    (ATTR_POSITIVE_ACTION_LABEL, None),
    (ATTR_NEGATIVE_ACTION_LABEL, None),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventId {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Category {
    #[default]
    Other,
    IncomingCall,
    MissedCall,
    Voicemail,
    Social,
    Schedule,
    Email,
    News,
    HealthAndFitness,
    BusinessAndFinance,
    Location,
    Entertainment,
}

impl Category {
    fn from_id(id: u8) -> Self {
        use Category::*;
        match id {
            1 => IncomingCall,
            2 => MissedCall,
            3 => Voicemail,
            4 => Social,
            5 => Schedule,
            6 => Email,
            7 => News,
            8 => HealthAndFitness,
            9 => BusinessAndFinance,
            10 => Location,
            11 => Entertainment,
            _ => Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EventFlags(pub u8);

impl EventFlags {
    pub fn important(self) -> bool {
        self.0 & (1 << 1) != 0
    }
    pub fn positive_action(self) -> bool {
        self.0 & (1 << 3) != 0
    }
    pub fn negative_action(self) -> bool {
        self.0 & (1 << 4) != 0
    }
}

/// A GATT notification from the Notification Source characteristic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceEvent {
    pub event: EventId,
    pub flags: EventFlags,
    pub category: Category,
    pub category_count: u8,
    pub uid: u32,
}

impl SourceEvent {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let data: &[u8; 8] = data.get(..8)?.try_into().ok()?;
        let event = match data[0] {
            0 => EventId::Added,
            1 => EventId::Modified,
            2 => EventId::Removed,
            _ => return None,
        };
        Some(Self {
            event,
            flags: EventFlags(data[1]),
            category: Category::from_id(data[2]),
            category_count: data[3],
            uid: u32::from_le_bytes([data[4], data[5], data[6], data[7]]),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Positive,
    Negative,
}

pub fn get_notification_attributes(uid: u32) -> Vec<u8> {
    let mut command = vec![COMMAND_GET_NOTIFICATION_ATTRIBUTES];
    command.extend_from_slice(&uid.to_le_bytes());
    for (id, max_len) in NOTIFICATION_ATTRIBUTES {
        command.push(id);
        if let Some(max_len) = max_len {
            command.extend_from_slice(&max_len.to_le_bytes());
        }
    }
    command
}

pub fn get_app_attributes(app_id: &str) -> Vec<u8> {
    let mut command = vec![COMMAND_GET_APP_ATTRIBUTES];
    command.extend_from_slice(app_id.as_bytes());
    command.push(0);
    command.push(APP_ATTR_DISPLAY_NAME);
    command
}

pub fn perform_action(uid: u32, action: Action) -> Vec<u8> {
    let mut command = vec![COMMAND_PERFORM_NOTIFICATION_ACTION];
    command.extend_from_slice(&uid.to_le_bytes());
    command.push(match action {
        Action::Positive => 0,
        Action::Negative => 1,
    });
    command
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotificationAttributes {
    pub uid: u32,
    pub app_id: String,
    pub title: String,
    pub subtitle: String,
    pub message: String,
    pub date: Option<NaiveDateTime>,
    pub positive_label: String,
    pub negative_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    Notification(NotificationAttributes),
    App {
        app_id: String,
        display_name: String,
    },
}

/// Reassembles Data Source fragments into complete responses.
#[derive(Default)]
pub struct DataSource {
    buffer: Vec<u8>,
}

impl DataSource {
    pub fn push(&mut self, fragment: &[u8]) -> Vec<Response> {
        self.buffer.extend_from_slice(fragment);
        let mut responses = Vec::new();
        loop {
            match parse_response(&self.buffer) {
                Parsed::Complete(response, used) => {
                    self.buffer.drain(..used);
                    responses.push(response);
                }
                Parsed::Incomplete => break,
                Parsed::Invalid => {
                    tracing::warn!(
                        "dropping {} unparseable data source bytes",
                        self.buffer.len()
                    );
                    self.buffer.clear();
                    break;
                }
            }
        }
        responses
    }
}

enum Parsed {
    Complete(Response, usize),
    Incomplete,
    Invalid,
}

fn parse_response(data: &[u8]) -> Parsed {
    let Some(&command) = data.first() else {
        return Parsed::Incomplete;
    };
    match command {
        COMMAND_GET_NOTIFICATION_ATTRIBUTES => {
            let Some(uid) = data.get(1..5) else {
                return Parsed::Incomplete;
            };
            let uid = u32::from_le_bytes(uid.try_into().unwrap());
            let Some((values, used)) = parse_tuples(&data[5..], NOTIFICATION_ATTRIBUTES.len())
            else {
                return Parsed::Incomplete;
            };
            let mut attributes = NotificationAttributes {
                uid,
                ..Default::default()
            };
            for (id, value) in values {
                match id {
                    ATTR_APP_IDENTIFIER => attributes.app_id = value,
                    ATTR_TITLE => attributes.title = value,
                    ATTR_SUBTITLE => attributes.subtitle = value,
                    ATTR_MESSAGE => attributes.message = value,
                    ATTR_DATE => {
                        attributes.date =
                            NaiveDateTime::parse_from_str(&value, "%Y%m%dT%H%M%S").ok()
                    }
                    ATTR_POSITIVE_ACTION_LABEL => attributes.positive_label = value,
                    ATTR_NEGATIVE_ACTION_LABEL => attributes.negative_label = value,
                    _ => {}
                }
            }
            Parsed::Complete(Response::Notification(attributes), 5 + used)
        }
        COMMAND_GET_APP_ATTRIBUTES => {
            let Some(nul) = data[1..].iter().position(|&b| b == 0) else {
                return Parsed::Incomplete;
            };
            let app_id = String::from_utf8_lossy(&data[1..1 + nul]).into_owned();
            let start = 2 + nul;
            let Some((values, used)) = parse_tuples(&data[start..], 1) else {
                return Parsed::Incomplete;
            };
            let display_name = values
                .into_iter()
                .next()
                .map(|(_, v)| v)
                .unwrap_or_default();
            Parsed::Complete(
                Response::App {
                    app_id,
                    display_name,
                },
                start + used,
            )
        }
        _ => Parsed::Invalid,
    }
}

/// Parses `count` AttributeID/u16 length/value tuples.
fn parse_tuples(data: &[u8], count: usize) -> Option<(Vec<(u8, String)>, usize)> {
    let mut offset = 0;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let header = data.get(offset..offset + 3)?;
        let len = u16::from_le_bytes([header[1], header[2]]) as usize;
        let value = data.get(offset + 3..offset + 3 + len)?;
        values.push((header[0], String::from_utf8_lossy(value).into_owned()));
        offset += 3 + len;
    }
    Some((values, offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuple(id: u8, value: &str) -> Vec<u8> {
        let mut out = vec![id];
        out.extend_from_slice(&(value.len() as u16).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
        out
    }

    #[test]
    fn parses_source_event() {
        let event = SourceEvent::parse(&[0, 0b11010, 4, 3, 0x78, 0x56, 0x34, 0x12]).unwrap();
        assert_eq!(event.event, EventId::Added);
        assert_eq!(event.category, Category::Social);
        assert_eq!(event.category_count, 3);
        assert_eq!(event.uid, 0x12345678);
        assert!(event.flags.important());
        assert!(event.flags.positive_action());
        assert!(event.flags.negative_action());
    }

    #[test]
    fn encodes_commands() {
        assert_eq!(
            get_notification_attributes(1),
            vec![0, 1, 0, 0, 0, 0, 1, 128, 0, 2, 128, 0, 3, 0, 4, 5, 6, 7]
        );
        assert_eq!(get_app_attributes("a.b"), vec![1, b'a', b'.', b'b', 0, 0]);
        assert_eq!(perform_action(2, Action::Negative), vec![2, 2, 0, 0, 0, 1]);
    }

    #[test]
    fn reassembles_fragments() {
        let mut response = vec![0, 7, 0, 0, 0];
        for (id, value) in [
            (0, "com.apple.MobileSMS"),
            (1, "Ada"),
            (2, ""),
            (3, "See you at 6"),
            (5, "20261202T181500"),
            (6, "Reply"),
            (7, "Clear"),
        ] {
            response.extend(tuple(id, value));
        }
        response.extend([1, b'x', 0]);
        response.extend(tuple(0, "Messages"));

        let mut source = DataSource::default();
        let mut parsed = Vec::new();
        for chunk in response.chunks(20) {
            parsed.extend(source.push(chunk));
        }
        assert_eq!(parsed.len(), 2);
        let Response::Notification(n) = &parsed[0] else {
            panic!()
        };
        assert_eq!(n.uid, 7);
        assert_eq!(n.app_id, "com.apple.MobileSMS");
        assert_eq!(n.message, "See you at 6");
        assert_eq!(n.negative_label, "Clear");
        assert_eq!(n.date.unwrap().to_string(), "2026-12-02 18:15:00");
        assert_eq!(
            parsed[1],
            Response::App {
                app_id: "x".into(),
                display_name: "Messages".into()
            }
        );
    }
}
