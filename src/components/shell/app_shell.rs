use crate::{app::Route, colors::Poll, components::ensure_session, state::AppState};
use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ChartColumn, ServerOff, Settings as SettingsIcon, Swords, Users, Vote as VoteIcon,
};
use g3_route_transitions::{
    RouteTransitionBaseRegion, RouteTransitionPageRegion, animated_navigate,
};
use g3_ui::{
    AdaptiveNav, AdaptiveNavCompact, Button, Color, Content, ContentWidth, EmptyState, Header,
    NavItem, NavItemGroup, SegmentButton, SegmentGroup, Spinner, TabLayout,
};

/// The tab shell (`#[layout(AppShell)]`): a header with the tab's title and
/// the poll picker, the tab's page, and the navigation (bottom tabs on a
/// phone, a rail on a wide screen). Only the page transitions.
#[component]
pub fn AppShell() -> Element {
    let route: Route = use_route();
    let app_state = use_context::<AppState>();
    // The poll pages are public so links keep their path; a first visit
    // gets its guest session here before any screen reads anything.
    let mut session = use_resource(move || async move {
        if app_state.user.peek().is_some() {
            return Ok(());
        }
        ensure_session(app_state).await
    });
    // A known user (from the server's render) shows the page at once, the
    // same on the server and in the hydrating client.
    let ready = app_state.user.read().is_some() || matches!(*session.read(), Some(Ok(())));
    let unreachable = matches!(*session.read(), Some(Err(_)));
    // The poll screens lay out in two columns on a wide screen; the rest are
    // forms and lists that read best at a comfortable width.
    let width = if poll_of(&route).is_some() {
        ContentWidth::Wide
    } else {
        ContentWidth::Readable
    };

    let title = match &route {
        Route::Vote { .. } => "Favorite Color",
        Route::Results { .. } => "Results",
        Route::Duel { .. } => "Head to Head",
        Route::Groups {} => "Groups",
        Route::Join { .. } => "Join a group",
        Route::Settings {} => "Settings",
        Route::Splash {} => "",
    };

    let toolbar = poll_of(&route).map(|poll| {
        let switch_to = route.clone();
        rsx! {
            PollToolbar {
                poll,
                on_change: move |poll| {
                    // `history = replace` on these routes makes switching
                    // polls instant and keeps it out of history.
                    spawn(animated_navigate(with_poll(&switch_to, poll)));
                },
            }
        }
    });

    rsx! {
        TabLayout { route_transition_base: false,
            RouteTransitionPageRegion {
                Header { title, toolbar }
                RouteTransitionBaseRegion { class: "app-route-body",
                    Content { width,
                        if ready {
                            Outlet::<Route> {}
                        } else if unreachable {
                            EmptyState {
                                title: "Can't reach the server",
                                color: Color::Danger,
                                icon: rsx! { ServerOff { size: 40 } },
                                action: rsx! { Button { onclick: move |_| session.restart(), "Try again" } },
                                "Check your connection and try again."
                            }
                        } else {
                            Spinner { center: true, label: "Getting your ballot" }
                        }
                    }
                }
            }
            ShellNav { route, compact: AdaptiveNavCompact::Bar }
        }
    }
}

/// The poll a route shows, if it shows one.
fn poll_of(route: &Route) -> Option<Poll> {
    match route {
        Route::Vote { poll } | Route::Results { poll, .. } | Route::Duel { poll, .. } => {
            Some(*poll)
        }
        _ => None,
    }
}

/// The group a route is scoped to, if any.
fn group_of(route: &Route) -> Option<String> {
    match route {
        Route::Results { group, .. } | Route::Duel { group, .. } => group.clone(),
        _ => None,
    }
}

/// The same tab, on another poll, keeping its group.
fn with_poll(route: &Route, poll: Poll) -> Route {
    match route {
        Route::Results { group, .. } => Route::Results {
            poll,
            group: group.clone(),
        },
        Route::Duel { group, .. } => Route::Duel {
            poll,
            group: group.clone(),
        },
        _ => Route::Vote { poll },
    }
}

/// The tiers, then a family per basic color, in one scrolling row. Follows
/// the route rather than keeping its own copy (`defer_selection`), so
/// browser Back moves it.
#[component]
fn PollToolbar(poll: ReadSignal<Poll>, on_change: Callback<Poll>) -> Element {
    let mut selected = use_signal(|| *poll.peek());
    use_effect(move || selected.set(poll()));

    rsx! {
        SegmentGroup {
            value: selected,
            aria_label: "Poll",
            defer_selection: true,
            scrollable: true,
            onchange: move |poll| on_change.call(poll),
            for poll in Poll::TIERS.into_iter().chain(Poll::FAMILIES) {
                SegmentButton { key: "{poll}", value: poll, {poll.label()} }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Vote,
    Results,
    Duel,
    Groups,
    // Lights no other tab; Settings' own item follows its `to`.
    Settings,
}

impl NavTab {
    fn of(route: &Route) -> Self {
        match route {
            Route::Results { .. } => Self::Results,
            Route::Duel { .. } => Self::Duel,
            Route::Groups {} | Route::Join { .. } => Self::Groups,
            Route::Settings {} => Self::Settings,
            _ => Self::Vote,
        }
    }
}

/// The navigation. Moving between Vote, Results and Head to Head keeps the
/// poll you were looking at, and Results and Head to Head keep the group;
/// from the other tabs they open the last ones shown.
#[component]
fn ShellNav(route: ReadSignal<Route>, compact: AdaptiveNavCompact) -> Element {
    let lit = use_memo(move || NavTab::of(&route.read()));
    let mut last_poll = use_signal(Poll::default);
    let mut last_group = use_signal(|| None::<String>);
    use_effect(move || {
        let route = route.read();
        if let Some(poll) = poll_of(&route) {
            last_poll.set(poll);
        }
        if matches!(*route, Route::Results { .. } | Route::Duel { .. }) {
            last_group.set(group_of(&route));
        }
    });
    let group = move || last_group.peek().clone();
    let poll = move || poll_of(&route.read()).unwrap_or_else(|| *last_poll.read());

    rsx! {
        AdaptiveNav { compact,
            NavItem {
                label: "Vote",
                selected: lit() == NavTab::Vote,
                icon: rsx! { VoteIcon { size: 24 } },
                onclick: move |_| animated_navigate(Route::Vote { poll: poll() }),
            }
            NavItem {
                label: "Results",
                selected: lit() == NavTab::Results,
                icon: rsx! { ChartColumn { size: 24 } },
                onclick: move |_| animated_navigate(Route::Results { poll: poll(), group: group() }),
            }
            NavItem {
                label: "Head to Head",
                selected: lit() == NavTab::Duel,
                icon: rsx! { Swords { size: 24 } },
                onclick: move |_| animated_navigate(Route::Duel { poll: poll(), group: group() }),
            }
            NavItem {
                label: "Groups",
                // Also current on a join link, which is not beneath /groups.
                selected: lit() == NavTab::Groups,
                icon: rsx! { Users { size: 24 } },
                to: Route::Groups {},
            }
            NavItem {
                label: "Settings",
                group: NavItemGroup::Secondary,
                icon: rsx! { SettingsIcon { size: 24 } },
                to: Route::Settings {},
            }
        }
    }
}
