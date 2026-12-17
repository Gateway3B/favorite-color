use crate::{
    app::Route,
    colors::{Poll, color_name, swatch},
    components::{
        ScopePicker,
        shared::{ColorDot, MembersOnly, RankNumber, error_message, use_copy_link},
    },
    db::runoff_results,
    live::use_live_votes,
    tally::{Round, RunoffResult},
};
use dioxus::prelude::*;
use dioxus_icons::lucide::{ChartColumn, ChevronLeft, ChevronRight, Pause, Play, Share2};
use g3_cache::use_cached;
use g3_route_transitions::animated_navigate;
use g3_ui::{
    Badge, Button, ButtonFill, Card, Color, EmptyState, Grid, GridColumns, Item, List, ListLines,
    ListVariant, Spinner, Stack, Text, TextTone, TextVariant,
};

/// The instant-runoff results for one poll, live: everyone's ballots, or
/// one group's.
#[component]
pub fn Results(poll: ReadSignal<Poll>, group: ReadSignal<Option<String>>) -> Element {
    rsx! {
        Stack {
            ScopePicker {
                group,
                on_change: move |group| {
                    spawn(animated_navigate(Route::Results { poll: poll(), group }));
                },
            }
            Count { poll, group }
        }
    }
}

/// Split from `Results` so the picker above stays put while this loads.
#[component]
fn Count(poll: ReadSignal<Poll>, group: ReadSignal<Option<String>>) -> Element {
    let live = use_live_votes();
    let result = use_cached(runoff_results, (poll(), group()));

    let read = result.read();
    let result = match read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(error)) => {
            return rsx! {
                MembersOnly { error: error_message(error), to_everyone: Route::Results { poll: poll(), group: None } }
            };
        }
        Some(Ok(result)) => result,
    };

    if result.ballots == 0 {
        let in_group = group.read().is_some();
        return rsx! {
            EmptyState {
                title: if in_group { "No ballots from this group yet" } else { "No ballots yet" },
                icon: rsx! { ChartColumn { size: 40 } },
                action: rsx! {
                    Button {
                        fill: ButtonFill::Outline,
                        onclick: move |_| animated_navigate(Route::Vote { poll: poll() }),
                        "Cast the first one"
                    }
                },
                if in_group {
                    "Members' ballots in this poll show up here, live."
                } else {
                    "Results appear here, live, as people vote."
                }
            }
        };
    }

    rsx! {
        Grid {
            columns: GridColumns::Count(1),
            expanded_columns: GridColumns::Count(2),
            class: "items-start",
            Stack {
                Winner { result: result.clone(), live: live() }
                ShareLink { poll: poll(), group: group() }
                Rounds { rounds: result.rounds.clone(), ballots: result.ballots }
            }
            FinalOrder { order: result.order.clone() }
        }
    }
}

/// Everyone's results: a link whose preview (in Discord and the like) is
/// these results, drawn fresh (src/share.rs). A group's results are for
/// members, so there it copies the group's invite instead.
#[component]
fn ShareLink(poll: Poll, group: Option<String>) -> Element {
    let copy_link = use_copy_link();
    let (path, done, label) = match &group {
        Some(code) => (
            format!("/join/{code}"),
            "Invite link copied. Friends who join see these results.",
            "Invite friends to this group",
        ),
        None => (
            format!("/share/{poll}"),
            "Link copied. Its preview shows the latest results.",
            "Copy share link",
        ),
    };

    rsx! {
        Button {
            fill: ButtonFill::Outline,
            expand: g3_ui::ButtonExpand::Block,
            start: rsx! { Share2 { size: 18 } },
            onclick: move |_| copy_link.call((path.clone(), done.to_string())),
            "{label}"
        }
    }
}

#[component]
fn LiveBadge(live: bool) -> Element {
    rsx! {
        if live {
            Badge { color: Color::Success, "Live" }
        } else {
            Badge { color: Color::Neutral, "Reconnecting" }
        }
    }
}

#[component]
fn Winner(result: RunoffResult, live: bool) -> Element {
    let ballots = result.ballots;
    let rounds = result.rounds.len();
    let ballot_word = if ballots == 1 { "ballot" } else { "ballots" };
    let round_word = if rounds == 1 { "round" } else { "rounds" };
    let Some(winner) = result.winner.as_deref().and_then(swatch) else {
        return rsx! {
            Card { title: "No winner yet", end: rsx! { LiveBadge { live } },
                Text { tone: TextTone::Secondary, "{ballots} {ballot_word} cast." }
            }
        };
    };

    rsx! {
        Card { end: rsx! { LiveBadge { live } },
            div {
                class: "flex min-h-36 flex-col justify-end rounded-2xl p-4",
                style: "background: {winner.hex}; color: {winner.ink()}; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 15%, transparent);",
                span { class: "text-sm font-semibold uppercase tracking-wide opacity-80", "Favorite color" }
                span { class: "text-4xl font-bold", "{winner.name}" }
            }
            Text { tone: TextTone::Secondary,
                if rounds == 1 {
                    "A majority of first choices, from {ballots} {ballot_word}."
                } else {
                    "Won by instant runoff over {rounds} {round_word}, from {ballots} {ballot_word}."
                }
            }
        }
    }
}

/// The count, one round at a time: who each ballot counts for, and who goes
/// out. Opens on the final round; play steps through from the first.
#[component]
fn Rounds(rounds: ReadSignal<Vec<Round>>, ballots: u32) -> Element {
    // `None` follows the latest round, so a live update that adds a round
    // shows it rather than leaving you on an old one.
    let mut picked = use_signal(|| None::<usize>);
    let mut playing = use_signal(|| false);
    let count = rounds.read().len();
    let at = picked().unwrap_or(count.saturating_sub(1)).min(count - 1);

    use_future(move || async move {
        if cfg!(feature = "server") {
            return;
        }
        loop {
            dioxus::timers::sleep(std::time::Duration::from_millis(1400)).await;
            if !playing() {
                continue;
            }
            let last = rounds.peek().len().saturating_sub(1);
            match picked() {
                Some(round) if round < last => picked.set(Some(round + 1)),
                _ => {
                    playing.set(false);
                    picked.set(None);
                }
            }
        }
    });

    let rounds_read = rounds.read();
    let round = &rounds_read[at];
    let live: u32 = round.tallies.iter().map(|(_, n)| n).sum();
    let top = round.tallies.first().map_or(1, |(_, n)| (*n).max(1));

    rsx! {
        Card {
            title: "Round {at + 1} of {count}",
            end: rsx! {
                div { class: "flex items-center gap-1",
                    Button {
                        fill: ButtonFill::Clear,
                        aria_label: "Previous round",
                        disabled: at == 0,
                        onclick: move |_| {
                            playing.set(false);
                            picked.set(Some(at.saturating_sub(1)));
                        },
                        ChevronLeft { size: 20 }
                    }
                    Button {
                        fill: ButtonFill::Clear,
                        aria_label: if playing() { "Pause" } else { "Play the count" },
                        disabled: count < 2,
                        onclick: move |_| {
                            if playing() {
                                playing.set(false);
                            } else {
                                picked.set(Some(0));
                                playing.set(true);
                            }
                        },
                        if playing() { Pause { size: 20 } } else { Play { size: 20 } }
                    }
                    Button {
                        fill: ButtonFill::Clear,
                        aria_label: "Next round",
                        disabled: at + 1 >= count,
                        onclick: move |_| {
                            playing.set(false);
                            picked.set(if at + 2 >= count { None } else { Some(at + 1) });
                        },
                        ChevronRight { size: 20 }
                    }
                }
            },
            Stack {
                for (slug, votes) in round.tallies.iter().filter(|(_, n)| *n > 0) {
                    Bar {
                        key: "{slug}",
                        slug: slug.clone(),
                        votes: *votes,
                        share: if live > 0 { *votes as f64 / live as f64 } else { 0.0 },
                        width: *votes as f64 / top as f64,
                        out: round.eliminated.contains(slug),
                    }
                }
                Text { variant: TextVariant::Caption, tone: TextTone::Tertiary,
                    {round_note(round, ballots, live)}
                }
            }
        }
    }
}

fn round_note(round: &Round, ballots: u32, live: u32) -> String {
    let need = live / 2 + 1;
    let counting = if live == ballots {
        format!("All {ballots} ballots counting")
    } else {
        format!("{live} of {ballots} ballots still counting")
    };
    let mut note = format!("{counting}; a majority is {need}.");
    if round.exhausted > 0 {
        let ran_out = if round.exhausted == 1 {
            "ballot has"
        } else {
            "ballots have"
        };
        note.push_str(&format!(
            " {} {ran_out} no colors left in the race.",
            round.exhausted
        ));
    }
    let silent = round
        .eliminated
        .iter()
        .filter(|slug| !round.tallies.iter().any(|(s, n)| s == *slug && *n > 0))
        .count();
    if silent > 0 {
        let colors = if silent == 1 { "color" } else { "colors" };
        note.push_str(&format!(" {silent} {colors} with no votes also go out."));
    }
    note
}

#[component]
fn Bar(slug: String, votes: u32, share: f64, width: f64, out: bool) -> Element {
    let hex = swatch(&slug).map_or("transparent", |swatch| swatch.hex);
    let percent = (share * 100.0).round();
    let width = (width * 100.0).max(2.0);
    let opacity = if out { "0.45" } else { "1" };

    rsx! {
        div { class: "flex flex-col gap-1", style: "opacity: {opacity};",
            div { class: "flex items-center justify-between gap-2",
                span { class: "flex items-center gap-2",
                    ColorDot { slug: slug.clone(), size: 18 }
                    Text { "{color_name(&slug)}" }
                    if out {
                        Badge { color: Color::Danger, "Out" }
                    }
                }
                Text { tone: TextTone::Secondary, "{votes} · {percent}%" }
            }
            div {
                class: "h-3 rounded-full transition-all duration-500",
                style: "width: {width}%; background: {hex}; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 18%, transparent);",
            }
        }
    }
}

/// The overall ranking (see `RunoffResult::order`).
#[component]
fn FinalOrder(order: Vec<String>) -> Element {
    rsx! {
        Card {
            title: "Overall ranking",
            subtitle: "Each place is the runoff winner among the colors left",
            List { variant: ListVariant::EdgeToEdge, lines: ListLines::Inset,
                for (at, slug) in order.iter().enumerate() {
                    Item {
                        key: "{slug}",
                        start: rsx! {
                            span { class: "flex items-center gap-3",
                                RankNumber { rank: at + 1 }
                                ColorDot { slug: slug.clone() }
                            }
                        },
                        label: color_name(slug).to_string(),
                    }
                }
            }
        }
    }
}
