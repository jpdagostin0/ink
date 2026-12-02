//! The pairing screen: advertises "ink" and waits for the iPhone to connect.

use std::time::Duration;

use gpui_kit::{
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    prelude::FluentBuilder as _,
    *,
};

use crate::{
    app::Ink,
    ble::ADVERTISED_NAME,
    model::{Command, PhoneInfo},
    style,
};

impl Ink {
    pub fn render_pairing(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let failed = self.failure.is_some();
        let (title, subtitle): (SharedString, SharedString) = if let Some(failure) = &self.failure {
            ("Bluetooth is unavailable".into(), failure.clone())
        } else if self.passkey.is_some() {
            (
                "Confirm the code".into(),
                "Tap Pair on your iPhone if it shows the same number.".into(),
            )
        } else {
            (
                "Looking for your iPhone".into(),
                "Keep your phone nearby and unlocked.".into(),
            )
        };

        v_flex()
            .size_full()
            .child(header())
            .child(
                div()
                    .id("pairing")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .mx_auto()
                            .w_full()
                            .min_h_full()
                            .justify_center()
                            .max_w(px(440.))
                            .items_center()
                            .px_6()
                            .pb_6()
                            .gap_6()
                            .child(radar(failed, self.passkey.is_some()))
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_center()
                                            .text_color(style::muted())
                                            .child(subtitle),
                                    ),
                            )
                            .map(|this| match self.passkey {
                                Some(passkey) => this.child(passkey_card(passkey)),
                                None if !failed => this.child(steps()),
                                None => this,
                            })
                            .when(!self.phones.is_empty(), |this| {
                                this.child(
                                    v_flex()
                                        .w_full()
                                        .gap_2()
                                        .child(section_label("Your devices"))
                                        .children(
                                            self.phones.iter().map(|phone| phone_row(phone, cx)),
                                        ),
                                )
                            })
                            .when_some(self.notice.clone(), |this, notice| {
                                this.child(notice_banner(notice, cx))
                            }),
                    ),
            )
            .child(self.status_bar())
    }

    fn status_bar(&self) -> impl IntoElement {
        let (dot, label): (Hsla, SharedString) = match (&self.failure, &self.adapter) {
            (Some(_), _) => (style::danger(), "Not advertising".into()),
            (None, Some(adapter)) => (
                style::success(),
                format!("Visible as “{ADVERTISED_NAME}” · {adapter}").into(),
            ),
            (None, None) => (style::subtle(), "Starting Bluetooth…".into()),
        };
        h_flex()
            .justify_center()
            .gap_2()
            .py_3()
            .border_t_1()
            .border_color(style::border())
            .text_xs()
            .text_color(style::muted())
            .child(Icon::new(IconName::Bluetooth).size_3p5())
            .child(label)
            .child(div().size_1p5().rounded_full().bg(dot))
    }
}

pub fn header() -> Div {
    h_flex()
        .px_5()
        .pt_5()
        .pb_2()
        .gap_2()
        .child(
            Icon::new(IconName::Feather)
                .size_5()
                .text_color(style::accent()),
        )
        .child(div().text_lg().font_weight(FontWeight::BOLD).child("ink"))
}

/// Pulsing rings around a phone glyph.
fn radar(failed: bool, pairing: bool) -> impl IntoElement {
    let color = if failed {
        style::danger()
    } else {
        style::accent()
    };
    let icon = if failed {
        IconName::TriangleAlert
    } else if pairing {
        IconName::ShieldCheck
    } else {
        IconName::Smartphone
    };
    let size = 200.;
    let ring = move |index: usize| {
        let offset = index as f32 / 3.;
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .rounded_full()
                    .border_1()
                    .border_color(color)
                    .bg(color.opacity(0.06))
                    .with_animation(
                        ("ring", index),
                        Animation::new(Duration::from_millis(3000))
                            .repeat()
                            .with_easing(move |t| (t + offset) % 1.),
                        move |ring, t| {
                            ring.size(px(72. + (size - 72.) * t))
                                .opacity((1. - t) * 0.9)
                        },
                    ),
            )
    };
    div()
        .relative()
        .mt_4()
        .size(px(size))
        .flex_shrink_0()
        .when(!failed, |this| this.children((0..3).map(ring)))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(72.))
                        .rounded_full()
                        .bg(style::surface_raised())
                        .border_1()
                        .border_color(color.opacity(0.5))
                        .shadow_lg()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).size_8().text_color(color)),
                ),
        )
}

fn steps() -> impl IntoElement {
    let step = |icon: IconName, text: SharedString| {
        h_flex()
            .gap_3()
            .child(
                div()
                    .size_8()
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(style::accent().opacity(0.14))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(icon).size_4().text_color(style::accent())),
            )
            .child(div().text_sm().child(text))
    };
    v_flex()
        .w_full()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(style::surface())
        .border_1()
        .border_color(style::border())
        .child(step(
            IconName::Settings,
            "Open Settings → Bluetooth on your iPhone".into(),
        ))
        .child(step(
            IconName::Pointer,
            format!("Tap “{ADVERTISED_NAME}” under Other Devices").into(),
        ))
        .child(step(
            IconName::BellRing,
            "Allow it to show your notifications".into(),
        ))
}

fn passkey_card(passkey: u32) -> impl IntoElement {
    let digits = format!("{passkey:06}");
    v_flex()
        .w_full()
        .items_center()
        .gap_2()
        .py_5()
        .rounded_xl()
        .bg(style::surface())
        .border_1()
        .border_color(style::accent().opacity(0.4))
        .child(h_flex().gap_2().children(digits.chars().map(|digit| {
            div()
                .w(px(38.))
                .h(px(50.))
                .rounded_lg()
                .bg(style::surface_raised())
                .flex()
                .items_center()
                .justify_center()
                .text_2xl()
                .font_weight(FontWeight::SEMIBOLD)
                .child(digit.to_string())
        })))
}

fn section_label(text: &'static str) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(style::subtle())
        .child(text)
}

fn phone_row(phone: &PhoneInfo, cx: &mut Context<Ink>) -> Div {
    let address = phone.address;
    let (status, color): (&str, Hsla) = match (phone.connected, phone.paired) {
        (true, true) => ("Connected · waiting for notifications", style::success()),
        (true, false) => ("Connected · pairing…", style::accent()),
        (false, true) => ("Paired", style::muted()),
        (false, false) => ("Nearby", style::muted()),
    };
    h_flex()
        .gap_3()
        .p_3()
        .rounded_xl()
        .bg(style::surface())
        .border_1()
        .border_color(style::border())
        .child(
            div()
                .size_9()
                .flex_shrink_0()
                .rounded_lg()
                .bg(style::surface_raised())
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Smartphone).size(px(18.))),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(phone.name.clone()),
                )
                .child(div().text_xs().text_color(color).child(status)),
        )
        .when(!phone.connected && phone.paired, |this| {
            this.child(
                Button::new(SharedString::from(format!("connect-{address}")))
                    .label("Connect")
                    .icon(IconName::Link)
                    .small()
                    .primary()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.notice = None;
                        this.send(Command::Connect(address));
                        cx.notify();
                    })),
            )
        })
        .when(phone.paired, |this| {
            this.child(
                Button::new(SharedString::from(format!("forget-{address}")))
                    .icon(IconName::X)
                    .small()
                    .ghost()
                    .tooltip("Forget this iPhone")
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.send(Command::Forget(address));
                    })),
            )
        })
}

pub fn notice_banner(notice: SharedString, cx: &mut Context<Ink>) -> impl IntoElement {
    h_flex()
        .w_full()
        .gap_3()
        .p_3()
        .rounded_xl()
        .bg(style::danger().opacity(0.1))
        .border_1()
        .border_color(style::danger().opacity(0.3))
        .child(
            Icon::new(IconName::TriangleAlert)
                .size_4()
                .flex_shrink_0()
                .text_color(style::danger()),
        )
        .child(div().flex_1().min_w_0().text_sm().child(notice))
        .child(
            Button::new("dismiss-notice")
                .icon(IconName::X)
                .small()
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.notice = None;
                    cx.notify();
                })),
        )
}
