use crate::{
    app::Route,
    auth::delete_account,
    components::{
        AppUpdates,
        shared::{confirm_destructive, error_message},
    },
    data_change::DataChange,
    db::{AppearanceMode, ColorScheme},
    state::AppState,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{FileText, Shield};
use g3_ui::{
    Button, ButtonExpand, ButtonFill, Card, Color, Item, List, ListLines, ListVariant,
    SegmentButton, SegmentGroup, Stack, Text, TextTone, use_alert, use_toast,
};

/// Appearance, your votes, and app updates.
///
/// The appearance controls are the interesting part: they drive both g3-ui's
/// component mode and g3-route-transitions' motion language from one place
/// (see `AppState::set_appearance`), so switching to Material restyles every
/// component *and* changes how the next navigation animates.
#[component]
pub fn Settings() -> Element {
    rsx! {
        Stack {
            Appearance {}
            Account {}
            // Empty outside the sideloaded build.
            AppUpdates {}
            Legal {}
        }
    }
}

/// Split out so a theme change re-renders these controls, not the votes
/// card beside them.
///
/// Both groups show `AppState`'s own signals and only report a pick
/// (`defer_selection`): `set_appearance` applies and saves it, so there is no
/// second copy here to fall out of step with a preference loaded later.
/// A change grows over the page in a circle from the click.
#[component]
fn Appearance() -> Element {
    let app_state = use_context::<AppState>();
    let mut origin = use_signal(|| None::<(f64, f64)>);
    let choose = move |appearance: AppearanceMode, scheme: ColorScheme| {
        spawn(async move {
            let mut app_state = app_state;
            g3_ui::reveal_theme(origin(), move || {
                app_state.set_appearance(appearance, scheme)
            })
            .await;
        });
    };

    rsx! {
        Card { title: "Appearance",
            div {
                onpointerdown: move |e| {
                    let p = e.client_coordinates();
                    origin.set(Some((p.x, p.y)));
                },
                Stack {
                    Text { tone: TextTone::Secondary,
                        "iOS and Material are Ionic's two modes. Switching restyles every component "
                        "and changes how the next screen animates in. Auto follows the device."
                    }
                    SegmentGroup {
                        value: app_state.appearance,
                        label: "Style",
                        defer_selection: true,
                        onchange: move |appearance: AppearanceMode| {
                            choose(appearance, *app_state.color_scheme.peek());
                        },
                        SegmentButton { value: AppearanceMode::Auto, "Auto" }
                        SegmentButton { value: AppearanceMode::Ios, "iOS" }
                        SegmentButton { value: AppearanceMode::Md, "Material" }
                    }
                    SegmentGroup {
                        value: app_state.color_scheme,
                        label: "Theme",
                        defer_selection: true,
                        onchange: move |scheme: ColorScheme| {
                            choose(*app_state.appearance.peek(), scheme);
                        },
                        SegmentButton { value: ColorScheme::Auto, "Auto" }
                        SegmentButton { value: ColorScheme::Dark, "Dark" }
                        SegmentButton { value: ColorScheme::Light, "Light" }
                    }
                }
            }
        }
    }
}

/// Your votes live on a guest account tied to this browser's cookie. Erasing
/// them deletes that account; the next visit starts a fresh one.
#[component]
fn Account() -> Element {
    let mut app_state = use_context::<AppState>();
    let navigator = use_navigator();
    let toast = use_toast();
    let alerts = use_alert();

    let erase_clicked = move |_| async move {
        if !confirm_destructive(
            alerts,
            "Erase your votes?",
            "Your ballots and head-to-head picks are removed from every poll. This cannot be undone.",
            "Erase votes",
        )
        .await
        {
            return;
        }
        match delete_account().await {
            Ok(()) => {
                // A phone keeps the session cookie in its own jar (Keychain,
                // Keystore), out of the server's reach. The account and its
                // sessions are already gone, so a failure here leaves only a
                // dead cookie: report it in the log, not to the user.
                if let Err(error) = g3_auth::forget_native_session() {
                    dioxus::logger::tracing::warn!(
                        "could not clear the native session cookie: {error}"
                    );
                }
                app_state.user.set(None);
                app_state.changed(DataChange::MyBallot);
                app_state.changed(DataChange::Votes);
                toast.show("Your votes were erased.");
                // The splash signs in a fresh guest.
                navigator.replace(Route::Splash {});
            }
            Err(error) => {
                toast.error(format!(
                    "Could not erase your votes: {}",
                    error_message(&error)
                ));
            }
        }
    };

    rsx! {
        Card { title: "Your votes",
            Stack {
                Text { tone: TextTone::Secondary,
                    "Your ballots are remembered in this browser, so you can come back and change "
                    "them. Each browser gets one ballot per poll."
                }
                Button {
                    fill: ButtonFill::Outline,
                    color: Color::Danger,
                    expand: ButtonExpand::Block,
                    onclick: erase_clicked,
                    "Erase my votes"
                }
            }
        }
    }
}

/// The privacy policy, read when `dx` builds the app: set `PRIVACY_POLICY_URL`
/// in its environment or in `.env` (`build.rs`). Apple requires a link to it
/// inside the app (guideline 5.1.1(i)), and both stores want the same URL in
/// the listing. See docs/mobile.md, "Releasing".
const PRIVACY_POLICY_URL: Option<&str> = option_env!("PRIVACY_POLICY_URL");

/// The terms of use, read the same way from `TERMS_URL`.
const TERMS_URL: Option<&str> = option_env!("TERMS_URL");

/// A configured link, or `None` for an unset or empty one.
fn legal_link(url: Option<&'static str>) -> Option<&'static str> {
    url.map(str::trim).filter(|url| !url.is_empty())
}

/// Links to the privacy policy and terms, each shown when configured.
///
/// Both builds read the same compile-time values, so the server and the
/// hydrating client agree on whether a row exists; only the open is gated.
#[component]
fn Legal() -> Element {
    #[cfg(any(
        all(feature = "web", target_arch = "wasm32"),
        target_os = "android",
        target_os = "ios"
    ))]
    let toast = use_toast();

    #[cfg(any(
        all(feature = "web", target_arch = "wasm32"),
        target_os = "android",
        target_os = "ios"
    ))]
    let plugins = use_context::<g3_native_plugins::NativePlugins>();

    let privacy = legal_link(PRIVACY_POLICY_URL);
    let terms = legal_link(TERMS_URL);
    if privacy.is_none() && terms.is_none() {
        return rsx! {};
    }

    // In the system browser, not the app's webview: a page there would
    // replace the app, with no way back.
    let open = move |url: &'static str| {
        cfg_if::cfg_if! { if #[cfg(any(all(feature = "web", target_arch = "wasm32"), target_os = "android", target_os = "ios"))] {
            if let Err(error) = plugins.external_url.open(url) {
                toast.error(format!("Could not open the browser: {error}"));
            }
        } else {
            let _ = url;
        }}
    };

    rsx! {
        Card { title: "Legal",
            List { variant: ListVariant::EdgeToEdge, lines: ListLines::Inset,
                if let Some(url) = privacy {
                    Item {
                        start: rsx! { Shield { size: 20 } },
                        label: "Privacy policy",
                        onclick: move |_| open(url),
                    }
                }
                if let Some(url) = terms {
                    Item {
                        start: rsx! { FileText { size: 20 } },
                        label: "Terms of use",
                        onclick: move |_| open(url),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::legal_link;

    #[test]
    fn an_unset_or_blank_legal_link_shows_no_row() {
        assert_eq!(legal_link(None), None);
        assert_eq!(legal_link(Some("  ")), None);
        assert_eq!(
            legal_link(Some(" https://example.com/privacy ")),
            Some("https://example.com/privacy")
        );
    }
}
