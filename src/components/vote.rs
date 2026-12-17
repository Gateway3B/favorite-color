use crate::{
    app::Route,
    colors::{Poll, Swatch, color_name},
    components::shared::{ColorDot, LoadFailed, RankNumber, error_message},
    data_change::DataChange,
    db::{my_ballot, save_ballot, validate_ranking},
    state::AppState,
};
use dioxus::prelude::*;
use dioxus_icons::lucide::X;
use g3_cache::{update_cached, use_cached};
use g3_route_transitions::animated_navigate;
use g3_ui::{
    Button, ButtonExpand, ButtonFill, ButtonSize, Card, Grid, GridColumns, Item, List, ListLines,
    ListVariant, ReorderEvent, ReorderHandle, ReorderItem, ReorderList, Spinner, Stack, Text,
    TextTone, use_toast,
};

/// The ranked ballot for one poll.
///
/// Tap colors in the order you like them; drag the ranking to adjust. Your
/// saved ballot comes back when you return, from the server (it is tied to
/// your cookie, not to this device's cache alone).
#[component]
pub fn Vote(poll: ReadSignal<Poll>) -> Element {
    let saved = use_cached(my_ballot, (poll(),));
    // The ranking being edited. Seeded from the saved ballot each time a
    // poll's ballot arrives, unless you have started changing it.
    let mut draft = use_signal(Vec::<String>::new);
    let mut dirty = use_signal(|| false);
    let mut seeded_for = use_signal(|| None::<Poll>);

    // Subscribes to the poll and the saved ballot only: `dirty` and
    // `seeded_for` are peeked, since this effect writes them and a tracked
    // read would rerun it on its own writes, forever.
    use_effect(move || {
        let poll = poll();
        if let Some(Ok(ranking)) = &*saved.read()
            && (*seeded_for.peek() != Some(poll) || !*dirty.peek())
        {
            draft.set(ranking.clone());
            dirty.set(false);
            seeded_for.set(Some(poll));
        }
    });

    let toggle = use_callback(move |slug: &'static str| {
        let mut ranking = draft.write();
        if let Some(at) = ranking.iter().position(|s| s == slug) {
            ranking.remove(at);
        } else {
            ranking.push(slug.to_string());
        }
        dirty.set(true);
    });

    let saved_read = saved.read();
    let saved_ranking = match saved_read.as_ref() {
        None => return rsx! { Spinner { center: true } },
        Some(Err(_)) => return rsx! { LoadFailed {} },
        Some(Ok(ranking)) => ranking,
    };
    let has_ballot = !saved_ranking.is_empty();

    // The palette comes first: it is where voting happens, and its badges
    // already show the order. The ranking below is for fixing the order, and
    // the save button follows you down the page while there is something
    // to save.
    rsx! {
        Stack {
            Text { tone: TextTone::Secondary,
                "{poll().blurb()} Tap colors in order, favorite first. Rank as many as you like."
            }
            if has_ballot && !dirty() {
                Card {
                    title: "Your ballot is in",
                    end: rsx! {
                        Button {
                            fill: ButtonFill::Clear,
                            onclick: move |_| animated_navigate(Route::Results { poll: poll(), group: None }),
                            "See results"
                        }
                    },
                    Text { tone: TextTone::Secondary,
                        "It counts for everyone and in each of your groups. Change it any time: "
                        "saving again replaces it."
                    }
                }
            }
            // Side by side on a wide screen, the ranking staying in view
            // while the palette scrolls; stacked on a phone.
            Grid {
                columns: GridColumns::Count(1),
                expanded_columns: GridColumns::Count(2),
                class: "items-start",
                Palette { poll, draft, on_toggle: toggle }
                div { class: "sticky top-4",
                    if !draft.read().is_empty() {
                        Ranking { draft, dirty }
                    }
                }
            }
            SaveBar { poll, draft, dirty, has_ballot }
        }
    }
}

/// Your ranking so far, to drag into order. Its own component, since it
/// re-renders on every drag while the palette does not.
#[component]
fn Ranking(mut draft: Signal<Vec<String>>, mut dirty: Signal<bool>) -> Element {
    let ranking = draft.read();

    rsx! {
        Card {
            title: "Your ranking",
            subtitle: "Drag to reorder",
            end: rsx! {
                Button {
                    fill: ButtonFill::Clear,
                    onclick: move |_| {
                        draft.write().clear();
                        dirty.set(true);
                    },
                    "Clear"
                }
            },
            ReorderList {
                on_reorder: move |moved: ReorderEvent| {
                    draft.with_mut(|ranking| moved.apply(ranking));
                    dirty.set(true);
                },
                List { variant: ListVariant::EdgeToEdge, lines: ListLines::Inset,
                    for (index, slug) in ranking.iter().enumerate() {
                        ReorderItem { key: "{slug}", index,
                            Item {
                                start: rsx! {
                                    span { class: "flex items-center gap-3",
                                        ReorderHandle { label: format!("Move {}", color_name(slug)) }
                                        RankNumber { rank: index + 1 }
                                        ColorDot { slug: slug.clone() }
                                    }
                                },
                                label: color_name(slug).to_string(),
                                end: rsx! {
                                    Button {
                                        fill: ButtonFill::Clear,
                                        aria_label: format!("Remove {}", color_name(slug)),
                                        onclick: move |_| {
                                            draft.write().remove(index);
                                            dirty.set(true);
                                        },
                                        X { size: 18 }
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

/// Cast or update the ballot. Sticks to the bottom of the screen while
/// there are unsaved picks, so the palette never has to be scrolled past to
/// reach it.
#[component]
fn SaveBar(
    poll: ReadSignal<Poll>,
    draft: Signal<Vec<String>>,
    mut dirty: Signal<bool>,
    has_ballot: bool,
) -> Element {
    let mut app_state = use_context::<AppState>();
    let toast = use_toast();
    let mut saving = use_signal(|| false);

    let save = move |_| async move {
        let poll = poll();
        let ranking = draft();
        if let Err(message) = validate_ranking(poll, &ranking) {
            toast.error(message);
            return;
        }
        saving.set(true);
        let result = save_ballot(poll, ranking.clone()).await;
        saving.set(false);
        match result {
            Ok(()) => {
                update_cached(my_ballot, (poll,), |saved: &mut Vec<String>| {
                    *saved = ranking;
                });
                dirty.set(false);
                app_state.changed(DataChange::MyBallot);
                toast.success("Ballot saved.");
            }
            Err(error) => {
                toast.error(format!(
                    "Could not save your ballot: {}",
                    error_message(&error)
                ));
            }
        }
    };

    let count = draft.read().len();
    // Nothing to save: an unchanged saved ballot, or an empty new one.
    // An emptied saved ballot cannot be cast, so it waits for picks too.
    if count == 0 || (has_ballot && !dirty()) {
        return rsx! {};
    }
    let label = if has_ballot {
        "Update ballot"
    } else {
        "Cast ballot"
    };
    let picks = if count == 1 {
        "1 color".to_string()
    } else {
        format!("{count} colors")
    };

    rsx! {
        div { class: "sticky bottom-0 z-10 pt-1 pb-3",
            Button {
                size: ButtonSize::Lg,
                expand: ButtonExpand::Block,
                loading: saving(),
                onclick: save,
                "{label} · {picks}"
            }
        }
    }
}

/// Every color in the poll. A ranked color shows its place; tapping it
/// again takes it out.
#[component]
fn Palette(
    poll: ReadSignal<Poll>,
    draft: ReadSignal<Vec<String>>,
    on_toggle: Callback<&'static str>,
) -> Element {
    let ranking = draft.read();

    rsx! {
        // As many 7rem tiles as fit: three on a phone, more on a wide screen.
        Grid { columns: GridColumns::Fit(7.0),
            for swatch in poll().colors() {
                Tile {
                    key: "{swatch.slug}",
                    swatch: *swatch,
                    rank: ranking.iter().position(|s| s == swatch.slug).map(|at| at + 1),
                    on_toggle,
                }
            }
        }
    }
}

#[component]
fn Tile(swatch: Swatch, rank: Option<usize>, on_toggle: Callback<&'static str>) -> Element {
    let slug = swatch.slug;
    let label = match rank {
        Some(rank) => format!("{}, ranked {rank}. Remove", swatch.name),
        None => format!("Rank {}", swatch.name),
    };
    // A ranked tile keeps its full color (fading it read as "disabled") and
    // gains a ring and a numbered badge in the swatch's own ink.
    let ink = swatch.ink();
    let ring = if rank.is_some() {
        format!("inset 0 0 0 3px {ink}, inset 0 0 0 5px {}", swatch.hex)
    } else {
        "inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 15%, transparent)".to_string()
    };

    rsx! {
        button {
            r#type: "button",
            class: "relative flex min-h-20 flex-col justify-end rounded-2xl p-3 text-left font-semibold transition-shadow",
            style: "background: {swatch.hex}; color: {ink}; box-shadow: {ring};",
            aria_label: label,
            aria_pressed: rank.is_some(),
            onclick: move |_| on_toggle.call(slug),
            if let Some(rank) = rank {
                span {
                    class: "absolute top-2 right-2 flex h-7 min-w-7 items-center justify-center rounded-full px-1.5 text-sm font-bold tabular-nums",
                    style: "background: {ink}; color: {swatch.hex};",
                    "{rank}"
                }
            }
            span { "{swatch.name}" }
        }
    }
}
