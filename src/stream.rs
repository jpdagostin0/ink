//! The notification stream shown while an ANCS session is live.

use chrono::{Local, NaiveDateTime};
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
    ancs::Action,
    app::Ink,
    model::{Command, Notification},
    pairing::notice_banner,
    style,
};

impl Ink {
    pub fn render_stream(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Div {
        let session = self.session.as_ref().expect("stream needs a session");
        let address = session.address;
        let count = self.notifications.len();
        let summary: SharedString = match count {
            0 => "Connected".into(),
            1 => "Connected · 1 notification".into(),
            n => format!("Connected · {n} notifications").into(),
        };

        let header = h_flex()
            .px_5()
            .py_4()
            .gap_3()
            .border_b_1()
            .border_color(style::border())
            .child(
                div()
                    .size_10()
                    .flex_shrink_0()
                    .rounded_xl()
                    .bg(style::accent().opacity(0.14))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(IconName::Smartphone)
                            .size_5()
                            .text_color(style::accent()),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(session.name.clone()),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .text_xs()
                            .text_color(style::muted())
                            .child(div().size_1p5().rounded_full().bg(style::success()))
                            .child(summary),
                    ),
            )
            .child(
                Button::new("disconnect")
                    .icon(IconName::Unlink)
                    .ghost()
                    .tooltip("Disconnect")
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.send(Command::Disconnect(address));
                    })),
            );

        let body = if self.notifications.is_empty() {
            empty_state()
        } else {
            let cards: Vec<_> = self
                .notifications
                .iter()
                .map(|n| self.card(n, cx))
                .collect();
            v_flex().gap_2().children(cards)
        };

        v_flex()
            .size_full()
            .child(header)
            .when_some(self.notice.clone(), |this, notice| {
                this.child(div().px_4().pt_3().child(notice_banner(notice, cx)))
            })
            .child(
                div()
                    .id("stream")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .child(div().mx_auto().w_full().max_w(px(560.)).child(body)),
            )
    }

    fn card(&self, n: &Notification, cx: &mut Context<Self>) -> Div {
        let uid = n.uid;
        let color = style::category_color(n.category);
        let actions = (n.flags.positive_action() && !n.positive_label.is_empty())
            || (n.flags.negative_action() && !n.negative_label.is_empty());

        h_flex()
            .items_start()
            .gap_3()
            .p_3()
            .rounded_xl()
            .bg(style::surface())
            .border_1()
            .border_color(if n.flags.important() {
                color.opacity(0.5)
            } else {
                style::border()
            })
            .child(
                div()
                    .size_9()
                    .flex_shrink_0()
                    .rounded_lg()
                    .bg(color.opacity(0.16))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(style::category_icon(n.category))
                            .size(px(18.))
                            .text_color(color),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        h_flex()
                            .gap_2()
                            .text_xs()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(style::muted())
                                    .child(self.app_name(n)),
                            )
                            .when_some(n.date, |this, date| {
                                this.child(
                                    div().text_color(style::subtle()).child(format_time(date)),
                                )
                            }),
                    )
                    .when(!n.title.is_empty(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(n.title.clone()),
                        )
                    })
                    .when(!n.subtitle.is_empty(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(n.subtitle.clone()),
                        )
                    })
                    .when(!n.message.is_empty(), |this| {
                        this.child(
                            div()
                                .text_sm()
                                .line_height(rems(1.35))
                                .text_color(style::text().opacity(0.82))
                                .child(n.message.clone()),
                        )
                    })
                    .when(actions, |this| {
                        this.child(
                            h_flex()
                                .pt_2()
                                .gap_2()
                                .when(
                                    n.flags.positive_action() && !n.positive_label.is_empty(),
                                    |this| {
                                        this.child(
                                            Button::new(SharedString::from(format!("pos-{uid}")))
                                                .label(n.positive_label.clone())
                                                .small()
                                                .primary()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.perform(uid, Action::Positive, cx)
                                                })),
                                        )
                                    },
                                )
                                .when(
                                    n.flags.negative_action() && !n.negative_label.is_empty(),
                                    |this| {
                                        this.child(
                                            Button::new(SharedString::from(format!("neg-{uid}")))
                                                .label(n.negative_label.clone())
                                                .small()
                                                .outline()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.perform(uid, Action::Negative, cx)
                                                })),
                                        )
                                    },
                                ),
                        )
                    }),
            )
    }
}

fn empty_state() -> Div {
    v_flex()
        .pt(px(120.))
        .items_center()
        .gap_3()
        .child(
            div()
                .size(px(56.))
                .rounded_full()
                .bg(style::surface())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::Bell)
                        .size_6()
                        .text_color(style::muted()),
                ),
        )
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .child("All caught up"),
        )
        .child(
            div()
                .text_sm()
                .text_color(style::muted())
                .child("New notifications from your iPhone appear here."),
        )
}

fn format_time(date: NaiveDateTime) -> String {
    let now = Local::now().naive_local();
    if date.date() == now.date() {
        date.format("%-I:%M %p").to_string()
    } else if (now - date).num_days() < 7 {
        date.format("%a %-I:%M %p").to_string()
    } else {
        date.format("%b %-d").to_string()
    }
}
