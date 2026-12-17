use crate::{
    app::Route,
    colors::{Poll, color_name, swatch},
    components::{
        ScopePicker,
        shared::{ColorDot, LoadFailed, MembersOnly, RankNumber, error_message},
    },
    data_change::DataChange,
    db::{DuelPair, duel_board, next_duel, vote_duel},
    live::use_live_votes,
    state::AppState,
};
use dioxus::prelude::*;
use g3_cache::use_cached;
use g3_route_transitions::animated_navigate;
use g3_ui::{
    Badge, Button, ButtonExpand, ButtonFill, Card, Color, Grid, GridColumns, Item, List, ListLines,
    ListVariant, Spinner, Stack, Text, TextTone, use_toast,
};

/// Two colors, pick one; every pick feeds an Elo rating per poll.
#[component]
pub fn Duel(poll: ReadSignal<Poll>, group: ReadSignal<Option<String>>) -> Element {
    rsx! {
        Grid {
            columns: GridColumns::Count(1),
            expanded_columns: GridColumns::Count(2),
            class: "items-start",
            Matchup { poll }
            Stack {
                // Your picks count everywhere; the picker only chooses whose
                // picks the board below replays.
                ScopePicker {
                    group,
                    on_change: move |group| {
                        spawn(animated_navigate(Route::Duel { poll: poll(), group }));
                    },
                }
                Board { poll, group }
            }
        }
    }
}

#[component]
fn Matchup(poll: ReadSignal<Poll>) -> Element {
    let mut app_state = use_context::<AppState>();
    let toast = use_toast();
    // A fresh pair every time: not cached, since a remembered pair is one
    // you may already have judged.
    let mut pair = use_resource(move || async move { next_duel(poll()).await });
    let mut voting = use_signal(|| false);

    let pick = move |winner: String, loser: String| async move {
        if voting() {
            return;
        }
        voting.set(true);
        let result = vote_duel(winner, loser).await;
        voting.set(false);
        match result {
            Ok(()) => {
                app_state.changed(DataChange::Votes);
                pair.restart();
            }
            Err(error) => {
                toast.error(format!(
                    "Could not save your pick: {}",
                    error_message(&error)
                ));
            }
        }
    };

    let read = pair.read();
    let DuelPair {
        left,
        right,
        judged,
        total,
    } = match read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(_)) => return rsx! { LoadFailed {} },
        Some(Ok(pair)) => pair.clone(),
    };
    let progress = if judged >= total {
        format!("You've judged all {total} pairs. Pick again to change your mind.")
    } else {
        format!("{judged} of {total} pairs judged.")
    };

    rsx! {
        Card { title: "Which do you like more?",
            Stack {
                Grid { columns: GridColumns::Count(2),
                    Contender {
                        slug: left.clone(),
                        disabled: voting(),
                        on_pick: {
                            let (left, right) = (left.clone(), right.clone());
                            move |_| {
                                spawn(pick(left.clone(), right.clone()));
                            }
                        },
                    }
                    Contender {
                        slug: right.clone(),
                        disabled: voting(),
                        on_pick: {
                            let (left, right) = (left.clone(), right.clone());
                            move |_| {
                                spawn(pick(right.clone(), left.clone()));
                            }
                        },
                    }
                }
                Text { tone: TextTone::Secondary, "{progress}" }
                Button {
                    fill: ButtonFill::Clear,
                    expand: ButtonExpand::Block,
                    disabled: voting(),
                    onclick: move |_| pair.restart(),
                    "Skip this pair"
                }
            }
        }
    }
}

#[component]
fn Contender(slug: String, disabled: bool, on_pick: EventHandler<()>) -> Element {
    let Some(swatch) = swatch(&slug) else {
        return rsx! {};
    };

    rsx! {
        button {
            r#type: "button",
            class: "flex min-h-40 flex-col justify-end rounded-2xl p-4 text-left text-xl font-bold transition-transform active:scale-95",
            style: "background: {swatch.hex}; color: {swatch.ink()}; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 15%, transparent);",
            aria_label: "Pick {swatch.name}",
            disabled,
            onclick: move |_| on_pick.call(()),
            "{swatch.name}"
        }
    }
}

/// The head-to-head ratings, live.
#[component]
fn Board(poll: ReadSignal<Poll>, group: ReadSignal<Option<String>>) -> Element {
    let live = use_live_votes();
    let board = use_cached(duel_board, (poll(), group()));

    let read = board.read();
    let board = match read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(error)) => {
            return rsx! {
                MembersOnly { error: error_message(error), to_everyone: Route::Duel { poll: poll(), group: None } }
            };
        }
        Some(Ok(board)) => board,
    };
    let duels = board.duels;
    let duel_word = if duels == 1 { "pick" } else { "picks" };

    rsx! {
        Card {
            title: "Elo ratings",
            subtitle: "{duels} {duel_word} so far · everyone starts at 1500",
            end: rsx! {
                if live() {
                    Badge { color: Color::Success, "Live" }
                } else {
                    Badge { color: Color::Neutral, "Reconnecting" }
                }
            },
            if board.standings.is_empty() {
                Text { tone: TextTone::Tertiary, "No head-to-heads in this poll yet." }
            } else {
                List { variant: ListVariant::EdgeToEdge, lines: ListLines::Inset,
                    for (at, row) in board.standings.iter().enumerate() {
                        Item {
                            key: "{row.slug}",
                            start: rsx! {
                                span { class: "flex items-center gap-3",
                                    RankNumber { rank: at + 1 }
                                    ColorDot { slug: row.slug.clone() }
                                }
                            },
                            label: color_name(&row.slug).to_string(),
                            description: format!("{}–{}", row.wins, row.losses),
                            metadata: format!("{:.0}", row.elo),
                        }
                    }
                }
            }
        }
    }
}
