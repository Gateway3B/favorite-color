use crate::{
    app::Route,
    colors::{Poll, Swatch, color_name},
    components::shared::{ColorDot, LoadFailed, error_message},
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

    rsx! {
        Stack {
            Text { tone: TextTone::Secondary,
                "{poll().blurb()} Tap colors in order, favorite first. Rank as many as you like."
            }
            Ranking { poll, draft, dirty, has_ballot }
            Palette { poll, draft, on_toggle: toggle }
        }
    }
}

/// Your ranking so far, with the save button. Its own component, since it
/// re-renders on every drag and tap while the palette mostly does not.
#[component]
fn Ranking(
    poll: ReadSignal<Poll>,
    mut draft: Signal<Vec<String>>,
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

    let ranking = draft.read();
    let label = match (has_ballot, dirty()) {
        (true, false) => "Saved",
        (true, true) => "Update ballot",
        (false, _) => "Cast ballot",
    };

    rsx! {
        Card { title: "Your ranking",
            Stack {
                if ranking.is_empty() {
                    Text { tone: TextTone::Tertiary, "Nothing ranked yet." }
                } else {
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
                                            span { class: "flex items-center gap-2",
                                                ReorderHandle { label: format!("Move {}", color_name(slug)) }
                                                Text { tone: TextTone::Secondary, "{index + 1}" }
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
                Button {
                    size: ButtonSize::Lg,
                    expand: ButtonExpand::Block,
                    loading: saving(),
                    disabled: ranking.is_empty() || (has_ballot && !dirty()),
                    onclick: save,
                    "{label}"
                }
                if has_ballot && !dirty() {
                    Button {
                        fill: ButtonFill::Clear,
                        expand: ButtonExpand::Block,
                        onclick: move |_| animated_navigate(Route::Results { poll: poll() }),
                        "See the results"
                    }
                }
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
        Grid { columns: GridColumns::Count(3), medium_columns: GridColumns::Count(4),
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
    // Ranked tiles step back so the ones left to place stand out.
    let opacity = if rank.is_some() { "0.55" } else { "1" };
    rsx! {
        button {
            r#type: "button",
            class: "relative flex min-h-20 flex-col justify-end rounded-2xl p-3 text-left font-semibold transition-opacity",
            style: "background: {swatch.hex}; color: {swatch.ink()}; opacity: {opacity}; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 15%, transparent);",
            aria_label: label,
            aria_pressed: rank.is_some(),
            onclick: move |_| on_toggle.call(slug),
            if let Some(rank) = rank {
                span { class: "absolute top-2 right-3 text-lg", "{rank}" }
            }
            span { "{swatch.name}" }
        }
    }
}
