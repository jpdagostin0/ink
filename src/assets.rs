//! Bundled icons (Lucide) and fonts (Inter).

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

pub const FONT_FAMILY: &str = "Inter";

gpui_kit::assets::icon_assets!(
    pub ExtraIcons,
    [
        Bell,
        BellOff,
        BellRing,
        Bluetooth,
        BluetoothSearching,
        BriefcaseBusiness,
        CalendarDays,
        Check,
        Clapperboard,
        Feather,
        HeartPulse,
        Link,
        Mail,
        MapPin,
        MessageCircle,
        Newspaper,
        PhoneIncoming,
        PhoneMissed,
        Pointer,
        Settings,
        ShieldCheck,
        Smartphone,
        TriangleAlert,
        Unlink,
        Voicemail,
        X,
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")),
        Cow::Borrowed(include_bytes!("../assets/fonts/Inter-Bold.ttf")),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        tracing::warn!("could not load Inter: {error:#}");
    }
}
