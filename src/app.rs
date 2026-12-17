//! Routes, transitions, and the theme.
//!
//! This is the file to read first. The `Route` enum below is the app's map:
//! every screen, the URL that reaches it, and — through `#[transition(..)]` —
//! how it animates in. No component contains animation code; it is all
//! declared here, next to the route it belongs to.

use crate::{
    colors::Poll,
    components::{AppShell, Duel, Groups, Join, Results, Settings, Splash, UpdatePrompt, Vote},
    db::ColorScheme,
    state::{AppState, AppStateProvider},
};
use dioxus::prelude::*;
use g3_auth::PublicRoutes;
use g3_native_plugins::SafeArea;
use g3_route_transitions::{
    RouteTransitions, use_browser_history_transitions, use_native_back_navigation,
};
use g3_ui::{AppWrapper, Look, Theme};

/// Blocks first paint on the stylesheet for web builds. The runtime
/// `document::Link` below is not redundant with it: desktop and mobile
/// bundles only collect assets something links at runtime, so the static head
/// entry alone never reaches them.
const TAILWIND_CSS: Asset = asset!(
    "/assets/tailwind.css",
    AssetOptions::css().with_static_head(true)
);

/// The head of the mobile WebView's first page, so the first paint is already
/// styled and in the theme's colors (see [`g3_ui::NativeHead`]). The theme is
/// the automatic one: the signed-in user's color scheme is not known until
/// after launch.
#[cfg(feature = "mobile")]
pub fn native_head() -> String {
    g3_ui::NativeHead::new()
        .theme(&app_theme(ColorScheme::Auto))
        .stylesheet(TAILWIND_CSS)
        .to_string()
}

/// Declared rather than left to the browser, which otherwise requests
/// `/favicon.ico` on every load and takes a 404 for it.
const FAVICON: Asset = asset!("/assets/logo.svg");

/// The route table.
///
/// `#[derive(RouteTransitions)]` reads the `#[transition(..)]` attributes
/// below, and `animated_navigate` picks each animation from them. The layers:
///
/// - `layer = stack_root`: a tab. Tab to tab cross-fades.
/// - `layer = stack_page`: a page pushed above a tab. It slides in, and Back
///   slides it out, in the platform's own motion.
/// - `layer = sheet`: rises from the bottom and dismisses downward.
/// - no layer: an ordinary page, which cross-fades.
///
/// And the options:
///
/// - `history = replace` makes a move *within* the same variant instant, and
///   replaces the history entry instead of pushing one. That is what stops a
///   filter from cross-fading the page on every tap, and Back from walking
///   through every filter the user tried.
/// - `handoff_from = Route` (or a tuple): arriving from the listed route
///   replaces its history entry, so Back never lands on the splash or the
///   sign-in screen, both of which would send you straight forward again.
/// - `forward_to = Route` (or a tuple) declares a drill-down between two
///   pushed pages, so the push runs the right way. Not needed from a tab or
///   to a sheet: the layers already say which way those go.
///
/// The full rule table is in docs/navigation.md.
///
/// `#[public]` marks the pages a signed-out visitor may load (see
/// `auth::session`); a signed-out load of any other page goes to the splash.
#[derive(Debug, Clone, Routable, PartialEq, RouteTransitions, PublicRoutes)]
#[rustfmt::skip]
pub enum Route {
    // The splash owns `/`, and every unknown path lands there too. It is where
    // the signed-in question gets asked, and it has to be `/` rather than
    // somewhere the auth guard redirects to: a native build never makes a
    // document request for the server to redirect. It simply starts its
    // router at `/`.
    #[redirect("/:.._segments", |_segments: Vec<String>| Route::Splash {})]
    #[layout(RootLayout)]
        // Public because it is what signs a new visitor in (as a guest, with
        // no screen to press: the cookie it sets is what keeps one ballot per
        // person).
        #[public]
        #[route("/")]
        Splash {},

        // The poll is in the URL, so a link to the Expanded results is just a
        // link, and switching polls replaces history rather than stacking.
        //
        // Public so a shared link opens where it points: a signed-out load
        // would otherwise be redirected to the splash and lose the path.
        // `AppShell` gets a new visitor their guest session before any of
        // these screens asks the (still guarded) server functions anything.
        #[layout(AppShell)]
            #[transition(layer = stack_root, history = replace, handoff_from = Splash)]
            #[public]
            #[route("/vote/:poll")]
            Vote { poll: Poll },

            // `group` is a group's code: its members' results instead of
            // everyone's. In the URL so a group's results are a link too.
            #[transition(layer = stack_root, history = replace)]
            #[public]
            #[route("/results/:poll?:group")]
            Results { poll: Poll, group: Option<String> },

            #[transition(layer = stack_root, history = replace)]
            #[public]
            #[route("/duel/:poll?:group")]
            Duel { poll: Poll, group: Option<String> },

            #[transition(layer = stack_root)]
            #[route("/groups")]
            Groups {},

            // An invite link. Public, like the polls, so it opens for someone
            // who has never visited.
            #[transition(layer = stack_root)]
            #[public]
            #[route("/join/:code")]
            Join { code: String },

            #[transition(layer = stack_root)]
            #[route("/settings")]
            Settings {},
}

/// Wraps every route so `use_native_back_navigation` is installed exactly
/// once, inside the router's context. That is what connects Android's system
/// Back button and iOS's left-edge swipe to the same animated pop the app's
/// own back button performs.
///
/// Deliberately does no auth work. The signed-out decision lives in
/// `Route::Splash` — one place that asks the server once. A guard here would
/// be a second source of truth about the same question, and any disagreement
/// between the two throws a signed-in visitor out of the app.
#[component]
fn RootLayout() -> Element {
    use_native_back_navigation::<Route>();

    rsx! {
        Outlet::<Route> {}
    }
}

/// Your brand, in one function.
///
/// Violet to pink on a quiet slate ground, so the poll's own colors are the
/// loudest thing on screen. Change the colors
/// here and the token-based `app_look` follows; docs/styling.md covers both.
pub fn app_theme(scheme: ColorScheme) -> Theme {
    let light = || Theme {
        accent: "#6a3fd1".into(),
        accent_secondary: "#c23a8a".into(),
        text: "#1c2c45".into(),
        text_secondary: "#4e607a".into(),
        text_tertiary: "#5c6d85".into(),
        bg: "#eaf0f8".into(),
        bg_secondary: "#dfe7f2".into(),
        card: "#f9fbff".into(),
        surface: "#f2f6fd".into(),
        control: "#e0e8f4".into(),
        border: "#c5d1e2".into(),
        shadow: "rgba(28, 50, 87, 0.12)".into(),
        look: app_look(),
        ..Theme::default_light()
    };
    let dark = || Theme {
        accent: "#b9a2ff".into(),
        accent_secondary: "#ff92cc".into(),
        on_accent: "#1d0f3d".into(),
        text: "#eef4ff".into(),
        text_secondary: "#c1cee2".into(),
        text_tertiary: "#a2b4ce".into(),
        bg: "#0d1728".into(),
        bg_secondary: "#121e31".into(),
        card: "#18263b".into(),
        surface: "#21324a".into(),
        control: "#2a3c56".into(),
        border: "#3d526e".into(),
        shadow: "rgba(0, 0, 0, 0.28)".into(),
        look: app_look(),
        ..Theme::default_dark()
    };
    match scheme {
        // Every token becomes a CSS `light-dark()` pair, so the browser follows
        // the system setting by itself: no script, and the server's HTML is
        // already right.
        ColorScheme::Auto => Theme::adaptive(light(), dark()),
        ColorScheme::Light => light(),
        ColorScheme::Dark => dark(),
    }
}

fn app_look() -> Look {
    // Token-based layers make this a starting point for another brand, too.
    Look {
        background: Some("radial-gradient(ellipse at 0% 0%, color-mix(in srgb, var(--g3-color-accent) 10%, transparent), transparent 60%), radial-gradient(ellipse at 100% 100%, color-mix(in srgb, var(--g3-color-accent-secondary) 7%, transparent), transparent 60%)".into()),
        card_radius: Some("1.125rem".into()),
        card_border: Some("1px solid var(--g3-color-border)".into()),
        card_shadow: Some("0 0.5rem 1.5rem -0.625rem var(--g3-color-shadow)".into()),
        card_sheen: Some("linear-gradient(145deg, color-mix(in srgb, var(--g3-color-accent) 3%, transparent), transparent 60%)".into()),
        accent_fill: Some("linear-gradient(120deg, var(--g3-color-accent), var(--g3-color-accent-secondary))".into()),
        ..Look::default()
    }
}

#[component]
pub fn App() -> Element {
    // First thing: names the device's cache store after the crate, so two apps
    // on one origin never read each other's, and refetches what mounted
    // screens show when the app comes back into view. See `use_cached` in the
    // notes screens.
    g3_cache::use_client_cache(g3_cache::CacheConfig::new(env!("CARGO_PKG_NAME")));

    rsx! {
        AppStateProvider {
            ThemedShell {}
        }
    }
}

/// Reads the appearance signals and passes their current values into g3-ui.
///
/// Separate from `App` because it has to be *inside* `AppStateProvider` to
/// read the context that provider supplies. `AppWrapper` writes the theme as
/// CSS custom properties on the shell element, so a new `Theme` re-themes the
/// whole tree without remounting it — navigation, scroll position, and
/// half-typed form state all survive a light/dark switch.
#[component]
fn ThemedShell() -> Element {
    let app_state = use_context::<AppState>();
    let mode = (app_state.mode)();
    let color_scheme = (app_state.color_scheme)();
    // The browser's own Back and Forward buttons animate like the app's.
    use_browser_history_transitions::<Route>();
    // Android draws edge to edge, and its WebView reports no `env()` insets:
    // this keeps g3-ui's `--g3-safe-area-*` variables current there. Inert on
    // iOS and the web, which report `env()` themselves; after the first
    // render, since it writes to the page.
    use_effect(|| {
        let _ = SafeArea::new().start();
    });

    rsx! {
        // Here, below `AppStateProvider`, rather than beside it in `App`.
        // Fullstack hydrates head elements and server futures from one ordered
        // stream. The provider's `use_server_future` suspends on the server,
        // so anything *beside* it is written to that stream before its
        // children, while the client — which already has the data — renders
        // the children first. The two then disagree about which entry is
        // which, and the client fails to decode one component's state as
        // another's. Everything inside the provider is ordered the same way
        // on both sides.
        document::Link { rel: "icon", r#type: "image/svg+xml", href: FAVICON }
        document::Link { rel: "stylesheet", href: TAILWIND_CSS }

        // `AppWrapper` also hosts the toasts and alerts that `use_toast` and
        // `use_alert` open, above every screen.
        AppWrapper { theme: app_theme(color_scheme), mode, text_selection: false,
            Router::<Route> {}
            // Inside `AppWrapper`, whose alerts it asks with. Renders nothing
            // outside the sideloaded build.
            UpdatePrompt {}
        }
    }
}

/// Transitions are declarative, so they are also testable — no browser
/// needed. These lock in the intent behind each `#[transition(..)]` above, so
/// that adding a route later cannot silently change how an existing one
/// animates.
#[cfg(test)]
mod transition_tests {
    use super::*;
    use g3_route_transitions::NavigationTransition;

    fn vote(poll: Poll) -> Route {
        Route::Vote { poll }
    }

    #[test]
    fn tabs_cross_fade_rather_than_sliding() {
        let results = Route::Results {
            poll: Poll::Classic,
            group: None,
        };
        assert_eq!(
            vote(Poll::Classic).transition_to(&results),
            NavigationTransition::CrossFade
        );
        assert_eq!(
            results.transition_to(&Route::Duel {
                poll: Poll::Classic,
                group: None,
            }),
            NavigationTransition::CrossFade
        );
        assert!(!vote(Poll::Classic).replaces_history(&Route::Settings {}));
    }

    #[test]
    fn switching_polls_neither_animates_nor_grows_history() {
        for (from, to) in [
            (vote(Poll::Classic), vote(Poll::Expanded)),
            (
                Route::Results {
                    poll: Poll::Classic,
                    group: None,
                },
                Route::Results {
                    poll: Poll::AnythingGoes,
                    group: None,
                },
            ),
            (
                Route::Duel {
                    poll: Poll::Expanded,
                    group: None,
                },
                Route::Duel {
                    poll: Poll::Classic,
                    group: None,
                },
            ),
            // Switching between everyone and a group, too.
            (
                Route::Results {
                    poll: Poll::Classic,
                    group: None,
                },
                Route::Results {
                    poll: Poll::Classic,
                    group: Some("ABC234".to_string()),
                },
            ),
        ] {
            assert_eq!(from.transition_to(&to), NavigationTransition::Instant);
            assert!(from.replaces_history(&to));
        }
    }

    #[test]
    fn back_never_returns_to_the_splash() {
        assert!(Route::Splash {}.replaces_history(&vote(Poll::Classic)));
    }

    #[test]
    fn polls_spell_their_urls() {
        assert_eq!(vote(Poll::AnythingGoes).to_string(), "/vote/anything-goes");
        assert_eq!(
            Route::Results {
                poll: Poll::Expanded,
                group: None,
            }
            .to_string(),
            "/results/expanded"
        );
        assert_eq!(
            Route::Results {
                poll: Poll::Greens,
                group: Some("ABC234".to_string()),
            }
            .to_string(),
            "/results/greens?group=ABC234"
        );
        assert_eq!(
            Route::Join {
                code: "ABC234".to_string()
            }
            .to_string(),
            "/join/ABC234"
        );
    }

    #[test]
    fn the_splash_is_the_root_of_the_url_space() {
        assert_eq!(Route::Splash {}.to_string(), "/");
    }
}
