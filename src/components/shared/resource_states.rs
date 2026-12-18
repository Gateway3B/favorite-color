use dioxus::prelude::*;
use dioxus_icons::lucide::CircleAlert;
use g3_ui::{Color, EmptyState};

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
                    to: to_everyone,
                    "See everyone's results"
                }
            },
            "{error}"
        }
    }
}
