use dioxus::prelude::*;
use dioxus_icons::lucide::CircleAlert;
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
