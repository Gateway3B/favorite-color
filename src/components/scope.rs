use crate::{app::Route, db::my_groups};
use dioxus::prelude::*;
use dioxus_icons::lucide::Users;
use g3_cache::use_cached;
use g3_route_transitions::animated_navigate;
use g3_ui::{Button, ButtonFill, Select, SelectOption, SelectWidth};

/// Everyone, or one of your groups: whose votes a results screen counts.
///
/// Follows the route (`group` is its query parameter) and reports a pick
/// through `on_change`, which navigates. With no groups yet it offers to
/// make one instead.
#[component]
pub fn ScopePicker(
    group: ReadSignal<Option<String>>,
    on_change: Callback<Option<String>>,
) -> Element {
    let groups = use_cached(my_groups, ());
    let mut selected = use_signal(|| group.peek().clone());
    use_effect(move || selected.set(group()));

    let read = groups.read();
    let groups = match read.as_ref() {
        Some(Ok(groups)) => groups,
        // The screen below has its own loading and error states; the
        // picker just waits.
        _ => return rsx! {},
    };

    if groups.is_empty() {
        return rsx! {
            Button {
                fill: ButtonFill::Clear,
                start: rsx! { Users { size: 18 } },
                onclick: move |_| animated_navigate(Route::Groups {}),
                "Start a group with friends"
            }
        };
    }

    let mut options = vec![SelectOption::new(None, "Everyone")];
    options.extend(groups.iter().map(|g| {
        let mut option = SelectOption::new(Some(g.code.clone()), g.name.clone());
        let members = if g.members == 1 {
            "1 member".to_string()
        } else {
            format!("{} members", g.members)
        };
        option.description = Some(members);
        option
    }));

    rsx! {
        Select {
            value: selected,
            options,
            aria_label: "Whose votes to count",
            width: SelectWidth::Fill,
            onchange: move |pick: Option<String>| on_change.call(pick),
        }
    }
}
