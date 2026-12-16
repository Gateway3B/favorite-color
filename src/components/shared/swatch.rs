use crate::colors::swatch;
use dioxus::prelude::*;

/// A square of the color itself.
///
/// The one place a color value reaches markup outside the theme: these are
/// the poll's content, not the app's chrome. The hairline keeps White and
/// Ivory visible against a light card.
#[component]
pub fn ColorDot(slug: String, #[props(default = 28)] size: u32) -> Element {
    let hex = swatch(&slug).map_or("transparent", |swatch| swatch.hex);
    rsx! {
        span {
            class: "inline-block shrink-0 rounded-lg",
            style: "width: {size}px; height: {size}px; background: {hex}; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--g3-color-text) 18%, transparent);",
            aria_hidden: "true",
        }
    }
}
