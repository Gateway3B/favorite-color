//! The colors on the ballot, and the polls they are grouped into.
//!
//! The catalog is code, not a table: it changes with a release, every screen
//! needs it before any request, and ballots name colors by a stable slug.
//!
//! Two kinds of poll, each its own election with its own ballots:
//!
//! - **Tiers** nest like a competitive ladder: everything in Classic is in
//!   Expanded, and everything is in Anything Goes.
//! - **Families** are every shade of one basic color: the best green, the
//!   best blue.

use serde::{Deserialize, Serialize};
use strum_macros::{Display, EnumIter, EnumString};

/// How far down the list a color sits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    /// The eleven basic color terms (Berlin and Kay): the colors nearly every
    /// language names.
    Classic,
    /// The everyday "fancy" names.
    Expanded,
    /// Everything else, down to puce.
    AnythingGoes,
}

/// The basic color a shade belongs to. Black, white and gray share one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Pink,
    Brown,
    Neutral,
}

/// One of the polls. In the URL (`/vote/greens`), so its spelling is the
/// kebab-case `Display`.
#[derive(
    Default,
    Display,
    EnumString,
    EnumIter,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum Poll {
    #[default]
    Classic,
    Expanded,
    AnythingGoes,
    Reds,
    Oranges,
    Yellows,
    Greens,
    Blues,
    Purples,
    Pinks,
    Browns,
    Neutrals,
}

impl Poll {
    /// The tier polls, then the family polls: the order the picker shows.
    pub const TIERS: [Poll; 3] = [Poll::Classic, Poll::Expanded, Poll::AnythingGoes];

    pub const FAMILIES: [Poll; 9] = [
        Poll::Reds,
        Poll::Oranges,
        Poll::Yellows,
        Poll::Greens,
        Poll::Blues,
        Poll::Purples,
        Poll::Pinks,
        Poll::Browns,
        Poll::Neutrals,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Poll::Classic => "Classic",
            Poll::Expanded => "Expanded",
            Poll::AnythingGoes => "Anything Goes",
            Poll::Reds => "Reds",
            Poll::Oranges => "Oranges",
            Poll::Yellows => "Yellows",
            Poll::Greens => "Greens",
            Poll::Blues => "Blues",
            Poll::Purples => "Purples",
            Poll::Pinks => "Pinks",
            Poll::Browns => "Browns",
            Poll::Neutrals => "Neutrals",
        }
    }

    pub fn blurb(self) -> String {
        match self {
            Poll::Classic => "The eleven basic colors.".to_string(),
            Poll::Expanded => "The classics plus the everyday fancy names.".to_string(),
            Poll::AnythingGoes => "Every color on the list, down to puce.".to_string(),
            Poll::Neutrals => "The best of black, white and gray.".to_string(),
            family => format!(
                "Every shade of {}: pick the best one.",
                family.label().trim_end_matches('s').to_lowercase()
            ),
        }
    }

    /// Whether `swatch` is on this poll's ballot.
    fn admits(self, swatch: &Swatch) -> bool {
        let family = match self {
            Poll::Classic => return swatch.tier == Tier::Classic,
            Poll::Expanded => return swatch.tier <= Tier::Expanded,
            Poll::AnythingGoes => return true,
            Poll::Reds => Family::Red,
            Poll::Oranges => Family::Orange,
            Poll::Yellows => Family::Yellow,
            Poll::Greens => Family::Green,
            Poll::Blues => Family::Blue,
            Poll::Purples => Family::Purple,
            Poll::Pinks => Family::Pink,
            Poll::Browns => Family::Brown,
            Poll::Neutrals => Family::Neutral,
        };
        swatch.family == family
    }

    /// This poll's colors, in catalog order.
    pub fn colors(self) -> impl Iterator<Item = &'static Swatch> {
        SWATCHES.iter().filter(move |swatch| self.admits(swatch))
    }

    pub fn contains(self, slug: &str) -> bool {
        swatch(slug).is_some_and(|swatch| self.admits(swatch))
    }

    pub fn len(self) -> usize {
        self.colors().count()
    }
}

/// A color on the ballot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Swatch {
    /// Stored in ballots and duels. Never rename one that has votes.
    pub slug: &'static str,
    pub name: &'static str,
    /// `#rrggbb`.
    pub hex: &'static str,
    pub tier: Tier,
    pub family: Family,
}

impl Swatch {
    /// Black or white, whichever reads better on this color (WCAG relative
    /// luminance against the contrast crossover).
    pub fn ink(&self) -> &'static str {
        let channel = |at: usize| {
            let value = u8::from_str_radix(&self.hex[at..at + 2], 16).unwrap_or(0) as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
        // Contrast with black equals contrast with white at L ≈ 0.179.
        if luminance > 0.179 {
            "#000000"
        } else {
            "#ffffff"
        }
    }
}

pub fn swatch(slug: &str) -> Option<&'static Swatch> {
    SWATCHES.iter().find(|swatch| swatch.slug == slug)
}

/// The name of `slug`, or the slug itself for a color since removed.
pub fn color_name(slug: &str) -> &str {
    swatch(slug).map_or(slug, |swatch| swatch.name)
}

macro_rules! swatches {
    ($($tier:ident: $($slug:literal $name:literal $hex:literal $family:ident),+ $(,)?);+ $(;)?) => {
        pub const SWATCHES: &[Swatch] = &[
            $($(Swatch {
                slug: $slug,
                name: $name,
                hex: $hex,
                tier: Tier::$tier,
                family: Family::$family,
            },)+)+
        ];
    };
}

swatches! {
    Classic:
        "red" "Red" "#e0242f" Red,
        "orange" "Orange" "#f57c12" Orange,
        "yellow" "Yellow" "#fadb14" Yellow,
        "green" "Green" "#2e9e44" Green,
        "blue" "Blue" "#1f5fd1" Blue,
        "purple" "Purple" "#7b2fbe" Purple,
        "pink" "Pink" "#f58cc0" Pink,
        "brown" "Brown" "#7a4a24" Brown,
        "black" "Black" "#111111" Neutral,
        "white" "White" "#ffffff" Neutral,
        "gray" "Gray" "#8c8c8c" Neutral;
    Expanded:
        "maroon" "Maroon" "#800000" Red,
        "salmon" "Salmon" "#fa8072" Orange,
        "gold" "Gold" "#d4af37" Yellow,
        "teal" "Teal" "#008080" Green,
        "turquoise" "Turquoise" "#40e0d0" Blue,
        "lavender" "Lavender" "#b57edc" Purple,
        "rose" "Rose" "#e8536f" Pink,
        "chestnut" "Chestnut" "#954535" Brown,
        "slate" "Slate" "#5a6b7d" Blue,
        "pearl" "Pearl" "#ece6d6" Neutral,
        "navy" "Navy" "#14245c" Blue,
        "crimson" "Crimson" "#c8102e" Red,
        "coral" "Coral" "#ff7f50" Orange,
        "mint" "Mint" "#98e2c6" Green,
        "olive" "Olive" "#6b7a1f" Green,
        "indigo" "Indigo" "#3f1f8c" Purple,
        "magenta" "Magenta" "#e0218a" Pink,
        "cyan" "Cyan" "#00b7eb" Blue,
        "beige" "Beige" "#e3d3b0" Brown,
        "sky-blue" "Sky Blue" "#87ceeb" Blue,
        "burgundy" "Burgundy" "#7b1830" Red,
        "emerald" "Emerald" "#50c878" Green,
        "peach" "Peach" "#ffc49b" Orange,
        "lime" "Lime" "#a4d630" Green,
        "silver" "Silver" "#c0c0c8" Neutral,
        "tan" "Tan" "#d2b48c" Brown;
    AnythingGoes:
        "chartreuse" "Chartreuse" "#7fff00" Green,
        "vermilion" "Vermilion" "#e34234" Red,
        "cerulean" "Cerulean" "#007ba7" Blue,
        "periwinkle" "Periwinkle" "#9fa8e8" Blue,
        "mauve" "Mauve" "#b784a7" Purple,
        "ochre" "Ochre" "#cc7722" Brown,
        "viridian" "Viridian" "#40826d" Green,
        "fuchsia" "Fuchsia" "#ff00c8" Pink,
        "aquamarine" "Aquamarine" "#7fffd4" Blue,
        "sienna" "Sienna" "#a0522d" Brown,
        "celadon" "Celadon" "#ace1af" Green,
        "cobalt" "Cobalt" "#0047ab" Blue,
        "puce" "Puce" "#a95c68" Pink,
        "amber" "Amber" "#ffbf00" Orange,
        "taupe" "Taupe" "#8b7d70" Brown,
        "ivory" "Ivory" "#fffff0" Neutral,
        "sage" "Sage" "#9caf88" Green,
        "plum" "Plum" "#8e4585" Purple,
        "mustard" "Mustard" "#e1ad01" Yellow,
        "seafoam" "Seafoam" "#93e9be" Green,
        "cornflower" "Cornflower" "#6495ed" Blue,
        "tangerine" "Tangerine" "#f28500" Orange,
        "burnt-orange" "Burnt Orange" "#cc5500" Orange,
        "lilac" "Lilac" "#c8a2c8" Purple,
        "charcoal" "Charcoal" "#36454f" Neutral,
        "jade" "Jade" "#00a86b" Green,
        "saffron" "Saffron" "#f4c430" Yellow,
        "cerise" "Cerise" "#de3163" Red,
        "ultramarine" "Ultramarine" "#3f00ff" Blue,
        "wisteria" "Wisteria" "#a98ac9" Purple,
        "eggplant" "Eggplant" "#4b2142" Purple,
        "forest-green" "Forest Green" "#228b22" Green,
        "mahogany" "Mahogany" "#6c2a1d" Brown,
        "copper" "Copper" "#b87333" Orange,
        "scarlet" "Scarlet" "#ff2400" Red,
        "cherry" "Cherry" "#d2042d" Red,
        "brick" "Brick" "#a33a2c" Red,
        "apricot" "Apricot" "#fbceb1" Orange,
        "pumpkin" "Pumpkin" "#ff7518" Orange,
        "lemon" "Lemon" "#fff44f" Yellow,
        "canary" "Canary" "#ffef00" Yellow,
        "butter" "Butter" "#fdf3a7" Yellow,
        "goldenrod" "Goldenrod" "#daa520" Yellow,
        "violet" "Violet" "#8f00ff" Purple,
        "amethyst" "Amethyst" "#9966cc" Purple,
        "blush" "Blush" "#de5d83" Pink,
        "hot-pink" "Hot Pink" "#ff69b4" Pink,
        "bubblegum" "Bubblegum" "#ffc1cc" Pink,
        "chocolate" "Chocolate" "#5c3317" Brown,
        "coffee" "Coffee" "#6f4e37" Brown,
        "caramel" "Caramel" "#c68e51" Brown,
        "cream" "Cream" "#fffdd0" Neutral,
        "ash" "Ash" "#b2beb5" Neutral,
        "jet" "Jet" "#343434" Neutral;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::str::FromStr;
    use strum::IntoEnumIterator;

    #[test]
    fn slugs_and_names_are_unique() {
        let slugs: HashSet<_> = SWATCHES.iter().map(|s| s.slug).collect();
        let names: HashSet<_> = SWATCHES.iter().map(|s| s.name).collect();
        assert_eq!(slugs.len(), SWATCHES.len());
        assert_eq!(names.len(), SWATCHES.len());
    }

    #[test]
    fn every_hex_is_a_six_digit_color() {
        for s in SWATCHES {
            assert_eq!(s.hex.len(), 7, "{}", s.slug);
            assert!(s.hex.starts_with('#'));
            assert!(u32::from_str_radix(&s.hex[1..], 16).is_ok(), "{}", s.slug);
        }
    }

    #[test]
    fn polls_nest() {
        assert_eq!(Poll::Classic.len(), 11);
        assert!(Poll::Expanded.len() > Poll::Classic.len());
        assert_eq!(Poll::AnythingGoes.len(), SWATCHES.len());
        for s in Poll::Classic.colors() {
            assert!(Poll::Expanded.contains(s.slug));
        }
        assert!(!Poll::Classic.contains("puce"));
        assert!(Poll::AnythingGoes.contains("puce"));
        assert!(!Poll::AnythingGoes.contains("not-a-color"));
    }

    #[test]
    fn every_family_is_worth_a_poll() {
        for poll in Poll::FAMILIES {
            assert!(poll.len() >= 8, "{poll} has only {}", poll.len());
        }
        assert!(Poll::Greens.contains("teal"));
        assert!(Poll::Neutrals.contains("black"));
        assert!(!Poll::Greens.contains("blue"));
        assert_eq!(Poll::Greens.to_string(), "greens");
        assert_eq!(
            Poll::Greens.blurb(),
            "Every shade of green: pick the best one."
        );
    }

    #[test]
    fn the_picker_lists_every_poll_once() {
        let listed: HashSet<_> = Poll::TIERS.iter().chain(&Poll::FAMILIES).collect();
        assert_eq!(listed.len(), Poll::iter().count());
    }

    #[test]
    fn poll_urls_round_trip() {
        assert_eq!(Poll::AnythingGoes.to_string(), "anything-goes");
        for poll in Poll::iter() {
            assert_eq!(Poll::from_str(&poll.to_string()).unwrap(), poll);
        }
    }

    #[test]
    fn ink_contrasts_with_the_swatch() {
        assert_eq!(swatch("white").unwrap().ink(), "#000000");
        assert_eq!(swatch("yellow").unwrap().ink(), "#000000");
        assert_eq!(swatch("black").unwrap().ink(), "#ffffff");
        assert_eq!(swatch("navy").unwrap().ink(), "#ffffff");
    }
}
