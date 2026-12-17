use dioxus::prelude::*;
use dioxus_icons::lucide::CircleAlert;
use g3_route_transitions::animated_navigate;
use g3_ui::{Color, EmptyState};

/// What a screen shows in place of data it could not load. The server's own
/// error text is for logs, not for someone casting a vote.
#[component]
pub fn LoadFailed() -> Element {
    rsx! {
        EmptyState {
            title: "Couldn't load this",
            color: Color::Danger,
            icon: rsx! {
                CircleAlert { size: 40 }
            },
            "Check your connection and try again."
        }
    }
}

/// A group's results opened by someone outside it (or any other refusal),
/// in the server's own words, with the way back to everyone's.
#[component]
pub fn MembersOnly(error: String, to_everyone: crate::app::Route) -> Element {
    rsx! {
        EmptyState {
            title: "Can't show these results",
            color: Color::Danger,
            icon: rsx! { CircleAlert { size: 40 } },
            action: rsx! {
                g3_ui::Button {
                    fill: g3_ui::ButtonFill::Outline,
                    onclick: move |_| animated_navigate(to_everyone.clone()),
                    "See everyone's results"
                }
            },
            "{error}"
        }
    }
}
