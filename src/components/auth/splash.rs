use crate::{
    app::Route,
    auth::{is_signed_in, sign_in_guest},
    colors::Poll,
    state::AppState,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::ServerOff;
use g3_route_transitions::animated_navigate;
use g3_ui::{Button, Color, Content, EmptyState, Spinner};

/// The front door, at `/`: makes sure the visitor has a session, then sends
/// them to the ballot.
///
/// There is no sign-in screen. A first visit quietly creates a guest
/// account, and the remembered session cookie is the voter's identity: it is
/// what holds them to one ballot per poll and brings their picks back next
/// time. Clearing cookies makes a new voter, which is the usual limit of a
/// cookie-based poll.
#[component]
pub fn Splash() -> Element {
    let mut app_state = use_context::<AppState>();

    // `use_resource`, not `use_cached`: a remembered "yes" from last week is
    // exactly the answer this screen must not trust.
    let mut ready = use_resource(move || async move {
        if !is_signed_in().await? {
            let user = sign_in_guest().await?;
            app_state.apply_user(user);
        }
        dioxus::Ok(())
    });

    use_effect(move || {
        if matches!(*ready.read(), Some(Ok(()))) {
            // `Vote` declares `handoff_from = Splash`, so Back never lands here.
            spawn(animated_navigate(Route::Vote {
                poll: Poll::Classic,
            }));
        }
    });

    let unreachable = matches!(*ready.read(), Some(Err(_)));

    rsx! {
        Content {
            if unreachable {
                EmptyState {
                    title: "Can't reach the server",
                    color: Color::Danger,
                    icon: rsx! { ServerOff { size: 40 } },
                    action: rsx! { Button { onclick: move |_| ready.restart(), "Try again" } },
                    "Check your connection and try again."
                }
            } else {
                Spinner { center: true, label: "Getting your ballot" }
            }
        }
    }
}
