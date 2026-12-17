use crate::{
    app::Route,
    colors::Poll,
    components::shared::{LoadFailed, confirm_destructive, error_message, use_copy_link},
    data_change::DataChange,
    db::{
        GROUP_NAME_MAX, GroupSummary, create_group, group_by_code, join_group, leave_group,
        my_groups, normalize_code, validate_group_name,
    },
    state::AppState,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{Link, Users};
use g3_cache::use_cached;
use g3_route_transitions::animated_navigate;
use g3_ui::{
    Button, ButtonExpand, ButtonFill, Card, Color, Content, EmptyState, Input, Item, ItemDetail,
    List, ListLines, ListVariant, Spinner, Stack, SwipeAction, SwipeItem, Text, TextTone,
    use_alert, use_toast,
};

fn members_label(count: u32) -> String {
    if count == 1 {
        "1 member".to_string()
    } else {
        format!("{count} members")
    }
}

/// The group's results: the Classic poll, counted among its members.
fn results_of(code: &str) -> Route {
    Route::Results {
        poll: Poll::Classic,
        group: Some(code.to_string()),
    }
}

/// Your groups, and making or joining one.
#[component]
pub fn Groups() -> Element {
    rsx! {
        Stack {
            Text { tone: TextTone::Secondary,
                "Vote once and see results with your friends as well as everyone. A group's "
                "results count only its members' votes."
            }
            MyGroups {}
            NewGroup {}
            JoinWithCode {}
        }
    }
}

#[component]
fn MyGroups() -> Element {
    let mut app_state = use_context::<AppState>();
    let groups = use_cached(my_groups, ());
    let copy_link = use_copy_link();
    let alerts = use_alert();
    let toast = use_toast();

    let leave = move |group: GroupSummary| async move {
        let message = format!(
            "Your votes stay, but stop counting in {}'s results. You can rejoin with its link.",
            group.name
        );
        if !confirm_destructive(alerts, "Leave the group?", &message, "Leave").await {
            return;
        }
        match leave_group(group.code.clone()).await {
            Ok(()) => {
                app_state.changed(DataChange::Groups);
                toast.show(format!("You left {}.", group.name));
            }
            Err(error) => {
                toast.error(format!("Could not leave: {}", error_message(&error)));
            }
        }
    };

    let read = groups.read();
    let groups = match read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(_)) => return rsx! { LoadFailed {} },
        Some(Ok(groups)) => groups,
    };
    if groups.is_empty() {
        return rsx! {
            EmptyState {
                title: "No groups yet",
                icon: rsx! { Users { size: 40 } },
                "Start one below and send your friends the link."
            }
        };
    }

    rsx! {
        Card { title: "Your groups", subtitle: "Swipe a group to leave it",
            List { variant: ListVariant::EdgeToEdge, lines: ListLines::Inset,
                for group in groups.iter() {
                    {
                        let (code, invite, left) = (group.code.clone(), group.code.clone(), group.clone());
                        let name = group.name.clone();
                        rsx! {
                            SwipeItem {
                                key: "{group.code}",
                                end_actions: rsx! {
                                    SwipeAction {
                                        color: Color::Danger,
                                        onclick: move |_| {
                                            spawn(leave(left.clone()));
                                        },
                                        "Leave"
                                    }
                                },
                                Item {
                                    label: group.name.clone(),
                                    description: format!("{} · code {}", members_label(group.members), group.code),
                                    detail: ItemDetail::Show,
                                    onclick: move |_| {
                                        spawn(animated_navigate(results_of(&code)));
                                    },
                                    end: rsx! {
                                        Button {
                                            fill: ButtonFill::Clear,
                                            start: rsx! { Link { size: 16 } },
                                            aria_label: format!("Copy the invite link for {name}"),
                                            onclick: move |event: Event<MouseData>| {
                                                // The row underneath opens the group.
                                                event.stop_propagation();
                                                copy_link.call((
                                                    format!("/join/{invite}"),
                                                    "Invite link copied. Send it to your friends.".to_string(),
                                                ));
                                            },
                                            "Invite"
                                        }
                                    },
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn NewGroup() -> Element {
    let mut app_state = use_context::<AppState>();
    let toast = use_toast();
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut saving = use_signal(|| false);

    let create = move |_| async move {
        let typed = name();
        if let Err(message) = validate_group_name(&typed) {
            error.set(Some(message));
            return;
        }
        error.set(None);
        saving.set(true);
        let result = create_group(typed).await;
        saving.set(false);
        match result {
            Ok(group) => {
                name.set(String::new());
                app_state.changed(DataChange::Groups);
                toast.success(format!(
                    "{} is ready. Tap Invite to send friends the link.",
                    group.name
                ));
            }
            Err(failure) => error.set(Some(error_message(&failure))),
        }
    };

    rsx! {
        Card { title: "Start a group",
            Stack {
                Input {
                    label: "Group name",
                    value: name,
                    placeholder: "Color club",
                    maxlength: GROUP_NAME_MAX,
                    error: error(),
                }
                Button {
                    expand: ButtonExpand::Block,
                    loading: saving(),
                    onclick: create,
                    "Create group"
                }
            }
        }
    }
}

#[component]
fn JoinWithCode() -> Element {
    let code = use_signal(String::new);

    rsx! {
        Card { title: "Have a code?",
            Stack {
                Input {
                    label: "Group code",
                    value: code,
                    placeholder: "ABC234",
                }
                Button {
                    fill: ButtonFill::Outline,
                    expand: ButtonExpand::Block,
                    disabled: normalize_code(&code.read()).is_empty(),
                    onclick: move |_| animated_navigate(Route::Join { code: normalize_code(&code()) }),
                    "Find group"
                }
            }
        }
    }
}

/// An invite link's page: the group, and a button to join it.
#[component]
pub fn Join(code: ReadSignal<String>) -> Element {
    let mut app_state = use_context::<AppState>();
    let toast = use_toast();
    // Not cached: an invite page is opened once and must be current.
    let group = use_resource(move || async move { group_by_code(code()).await });
    let mut joining = use_signal(|| false);

    let join = move |_| async move {
        joining.set(true);
        let result = join_group(code()).await;
        joining.set(false);
        match result {
            Ok(group) => {
                app_state.changed(DataChange::Groups);
                // Straight to the ballot: someone joining from an invite has
                // usually not voted yet, and the group's results are one tap
                // away on Results once they have.
                toast.success(format!(
                    "You're in {}. Cast your ballot, then compare on Results.",
                    group.name
                ));
                animated_navigate(Route::Vote {
                    poll: Poll::Classic,
                })
                .await;
            }
            Err(error) => {
                toast.error(format!("Could not join: {}", error_message(&error)));
            }
        }
    };

    let read = group.read();
    let group = match read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(_)) => return rsx! { LoadFailed {} },
        Some(Ok(None)) => {
            return rsx! {
                Content {
                    EmptyState {
                        title: "No group with that code",
                        icon: rsx! { Users { size: 40 } },
                        action: rsx! {
                            Button {
                                fill: ButtonFill::Outline,
                                onclick: move |_| animated_navigate(Route::Groups {}),
                                "Back to groups"
                            }
                        },
                        "Check the code, or ask for a new invite link."
                    }
                }
            };
        }
        Some(Ok(Some(group))) => group.clone(),
    };

    rsx! {
        Card { title: group.name.clone(), subtitle: members_label(group.members),
            Stack {
                if group.member {
                    Text { tone: TextTone::Secondary, "You're already in this group." }
                    Button {
                        expand: ButtonExpand::Block,
                        onclick: move |_| animated_navigate(results_of(&code())),
                        "See the group's results"
                    }
                } else {
                    Text { tone: TextTone::Secondary,
                        "Join to see how your votes compare with this group's. Your ballots "
                        "count in everyone's results and in every group you're in."
                    }
                    Button {
                        expand: ButtonExpand::Block,
                        loading: joining(),
                        onclick: join,
                        "Join {group.name}"
                    }
                }
            }
        }
    }
}
