//! Palette and per-category presentation.

use gpui_kit::{Hsla, assets::IconName, rgb};

use crate::ancs::Category;

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn background() -> Hsla {
    color(0x0d0d11)
}
pub fn surface() -> Hsla {
    color(0x16161c)
}
pub fn surface_raised() -> Hsla {
    color(0x1e1e26)
}
pub fn border() -> Hsla {
    color(0x262630)
}
pub fn text() -> Hsla {
    color(0xededf2)
}
pub fn muted() -> Hsla {
    color(0x9d9daa)
}
pub fn subtle() -> Hsla {
    color(0x737382)
}
pub fn accent() -> Hsla {
    color(0x8b7cf8)
}
pub fn success() -> Hsla {
    color(0x3ecf8e)
}
pub fn danger() -> Hsla {
    color(0xf2555a)
}

pub fn category_icon(category: Category) -> IconName {
    match category {
        Category::IncomingCall => IconName::PhoneIncoming,
        Category::MissedCall => IconName::PhoneMissed,
        Category::Voicemail => IconName::Voicemail,
        Category::Social => IconName::MessageCircle,
        Category::Schedule => IconName::CalendarDays,
        Category::Email => IconName::Mail,
        Category::News => IconName::Newspaper,
        Category::HealthAndFitness => IconName::HeartPulse,
        Category::BusinessAndFinance => IconName::BriefcaseBusiness,
        Category::Location => IconName::MapPin,
        Category::Entertainment => IconName::Clapperboard,
        Category::Other => IconName::Bell,
    }
}

pub fn category_color(category: Category) -> Hsla {
    color(match category {
        Category::IncomingCall => 0x3ecf8e,
        Category::MissedCall => 0xf2555a,
        Category::Voicemail => 0xf59e42,
        Category::Social => 0x4f9dfb,
        Category::Schedule => 0xf25c7a,
        Category::Email => 0x5b8def,
        Category::News => 0xe8615a,
        Category::HealthAndFitness => 0xff5f8f,
        Category::BusinessAndFinance => 0x2fbf9a,
        Category::Location => 0x34b4eb,
        Category::Entertainment => 0xb57cf8,
        Category::Other => 0x8b7cf8,
    })
}
