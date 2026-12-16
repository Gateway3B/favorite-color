//! Counting: instant-runoff for ranked ballots, Elo for head-to-heads.
//!
//! Pure functions over slugs, compiled everywhere and tested here. The
//! server runs them on every results request: nothing derived is stored, so
//! a changed or deleted ballot can never leave a stale total behind.

#![cfg_attr(
    not(feature = "server"),
    allow(dead_code, reason = "The counting runs in server functions and tests.")
)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One round of an instant-runoff count.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Round {
    /// Every color still in the race, with the ballots now counting for it,
    /// most votes first.
    pub tallies: Vec<(String, u32)>,
    /// Ballots with no continuing color left on them.
    pub exhausted: u32,
    /// Knocked out at the end of this round. Empty in the final round.
    pub eliminated: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct RunoffResult {
    pub ballots: u32,
    pub rounds: Vec<Round>,
    pub winner: Option<String>,
    /// The overall ranking: the winner, then the winner of a runoff without
    /// them, and so on, until no ballot ranks anything left. Colors nobody
    /// ranked are left off.
    pub order: Vec<String>,
}

/// Counts ranked `ballots` (each best first) over `candidates`.
///
/// Rules:
/// - Each round, a ballot counts for its highest-ranked continuing color.
/// - A color with more than half the continuing ballots wins; so does the
///   last one standing.
/// - Otherwise the trailing colors go out. Several go at once when together
///   they have fewer votes than the next color up: no transfer among them
///   could save any of them, and it keeps a 70-color poll from taking 69
///   rounds. That includes every color with no votes at all.
/// - A tie for last is broken by the earlier rounds' tallies, latest first,
///   then by catalog order (later goes first), so the same ballots always
///   give the same count.
///
/// Places after first come from re-running the count without the colors
/// already placed, so second place is the color the voters would have
/// elected had the winner not been running. (Reading places off the order of
/// elimination instead would rank every color a first-round majority never
/// needed to eliminate in catalog order.)
pub fn instant_runoff(candidates: &[&str], ballots: &[Vec<String>]) -> RunoffResult {
    if ballots.is_empty() {
        return RunoffResult::default();
    }
    let (rounds, winner) = count(candidates, ballots);

    let mut order: Vec<String> = Vec::new();
    let mut remaining: Vec<&str> = candidates.to_vec();
    let mut next = winner.clone();
    while let Some(placed) = next {
        remaining.retain(|slug| *slug != placed);
        order.push(placed);
        next = if remaining.is_empty() {
            None
        } else {
            count(&remaining, ballots).1
        };
    }

    RunoffResult {
        ballots: ballots.len() as u32,
        rounds,
        winner,
        order,
    }
}

/// One instant-runoff count: its rounds and its winner, `None` once no
/// ballot ranks any of `candidates`.
fn count(candidates: &[&str], ballots: &[Vec<String>]) -> (Vec<Round>, Option<String>) {
    let mut continuing: Vec<&str> = candidates.to_vec();
    let position: HashMap<&str, usize> = candidates
        .iter()
        .enumerate()
        .map(|(at, slug)| (*slug, at))
        .collect();
    let mut rounds: Vec<Round> = Vec::new();

    let winner = loop {
        let mut counts: HashMap<&str, u32> = continuing.iter().map(|slug| (*slug, 0)).collect();
        let mut exhausted = 0;
        for ballot in ballots {
            match ballot
                .iter()
                .find_map(|slug| counts.get_key_value(slug.as_str()).map(|(key, _)| *key))
            {
                Some(choice) => *counts.get_mut(choice).expect("continuing") += 1,
                None => exhausted += 1,
            }
        }
        let live: u32 = counts.values().sum();

        // Lowest first, with ties already broken, so a cut below is a
        // prefix of this list.
        let history = &rounds;
        let earlier = |slug: &str| -> Vec<u32> {
            history
                .iter()
                .rev()
                .map(|round| {
                    round
                        .tallies
                        .iter()
                        .find(|(s, _)| s == slug)
                        .map_or(0, |(_, n)| *n)
                })
                .collect()
        };
        let mut ranked: Vec<&str> = continuing.clone();
        ranked.sort_by(|a, b| {
            counts[a]
                .cmp(&counts[b])
                .then_with(|| earlier(a).cmp(&earlier(b)))
                .then_with(|| position[b].cmp(&position[a]))
        });

        let mut tallies: Vec<(String, u32)> = ranked
            .iter()
            .rev()
            .map(|slug| (slug.to_string(), counts[slug]))
            .collect();
        tallies.sort_by_key(|tally| std::cmp::Reverse(tally.1));

        let leader = *ranked.last().expect("at least one candidate");
        if live == 0 {
            rounds.push(Round {
                tallies,
                exhausted,
                eliminated: Vec::new(),
            });
            break None;
        }
        if counts[leader] * 2 > live || continuing.len() == 1 {
            rounds.push(Round {
                tallies,
                exhausted,
                eliminated: Vec::new(),
            });
            break Some(leader.to_string());
        }

        // The longest prefix whose total is below the next color's votes;
        // at least the single last color.
        let mut cut = 1;
        let mut running = 0;
        for at in 0..ranked.len() - 1 {
            running += counts[ranked[at]];
            if running < counts[ranked[at + 1]] {
                cut = at + 1;
            }
        }
        let out: Vec<String> = ranked[..cut].iter().map(|s| s.to_string()).collect();
        continuing.retain(|slug| !out.iter().any(|gone| gone == slug));
        rounds.push(Round {
            tallies,
            exhausted,
            eliminated: out,
        });
    };
    (rounds, winner)
}

/// One color's head-to-head record.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Standing {
    pub slug: String,
    pub elo: f64,
    pub wins: u32,
    pub losses: u32,
}

pub const ELO_START: f64 = 1500.0;

/// 32 is the classic club value: lively enough that a few dozen votes
/// reorder the board.
const ELO_K: f64 = 32.0;

/// Replays `results` (winner, loser), oldest first, into Elo ratings for
/// `candidates`. Results naming a color outside them are skipped, which is
/// how one set of duels serves every poll. Colors with no duels are left
/// off; the rest come best first.
pub fn elo_standings(candidates: &[&str], results: &[(String, String)]) -> Vec<Standing> {
    let mut table: Vec<Standing> = candidates
        .iter()
        .map(|slug| Standing {
            slug: slug.to_string(),
            elo: ELO_START,
            wins: 0,
            losses: 0,
        })
        .collect();
    let index: HashMap<String, usize> = candidates
        .iter()
        .enumerate()
        .map(|(at, slug)| (slug.to_string(), at))
        .collect();

    for (winner, loser) in results {
        let (Some(&w), Some(&l)) = (index.get(winner), index.get(loser)) else {
            continue;
        };
        let expected = 1.0 / (1.0 + 10f64.powf((table[l].elo - table[w].elo) / 400.0));
        let change = ELO_K * (1.0 - expected);
        table[w].elo += change;
        table[w].wins += 1;
        table[l].elo -= change;
        table[l].losses += 1;
    }

    table.retain(|row| row.wins + row.losses > 0);
    table.sort_by(|a, b| b.elo.total_cmp(&a.elo));
    table
}

/// The two slugs in a fixed order, so A-vs-B and B-vs-A are one pair.
pub fn pair_key(a: &str, b: &str) -> String {
    if a < b {
        format!("{a}|{b}")
    } else {
        format!("{b}|{a}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ballot(slugs: &[&str]) -> Vec<String> {
        slugs.iter().map(|s| s.to_string()).collect()
    }

    fn many(count: usize, slugs: &[&str]) -> Vec<Vec<String>> {
        vec![ballot(slugs); count]
    }

    #[test]
    fn no_ballots_no_winner() {
        let result = instant_runoff(&["red", "blue"], &[]);
        assert_eq!(result.winner, None);
        assert!(result.rounds.is_empty());
    }

    #[test]
    fn an_outright_majority_wins_in_round_one() {
        let mut ballots = many(3, &["red"]);
        ballots.extend(many(1, &["blue"]));
        let result = instant_runoff(&["red", "blue", "green"], &ballots);
        assert_eq!(result.winner.as_deref(), Some("red"));
        assert_eq!(result.rounds.len(), 1);
        assert_eq!(result.order, ["red", "blue"]);
    }

    #[test]
    fn transfers_decide_it() {
        // Red leads on first choices, but Green's voters prefer Blue.
        let mut ballots = many(4, &["red", "blue"]);
        ballots.extend(many(3, &["blue", "red"]));
        ballots.extend(many(2, &["green", "blue"]));
        let result = instant_runoff(&["red", "blue", "green"], &ballots);
        assert_eq!(result.winner.as_deref(), Some("blue"));
        assert_eq!(result.rounds[0].eliminated, ["green"]);
        assert_eq!(result.rounds[1].tallies[0], ("blue".to_string(), 5));
        assert_eq!(result.order, ["blue", "red", "green"]);
    }

    #[test]
    fn hopeless_colors_go_out_together() {
        // Gray (1) and pink (1) together are below teal (3): both go at once,
        // with the zero-vote colors.
        let mut ballots = many(5, &["red"]);
        ballots.extend(many(5, &["blue"]));
        ballots.extend(many(3, &["teal", "blue"]));
        ballots.push(ballot(&["gray", "red"]));
        ballots.push(ballot(&["pink", "red"]));
        let candidates = ["red", "blue", "teal", "gray", "pink", "white", "black"];
        let result = instant_runoff(&candidates, &ballots);
        let first_out = &result.rounds[0].eliminated;
        assert_eq!(first_out.len(), 4);
        for slug in ["gray", "pink", "white", "black"] {
            assert!(first_out.iter().any(|s| s == slug), "{slug}");
        }
        assert_eq!(result.winner.as_deref(), Some("blue"));
    }

    #[test]
    fn exhausted_ballots_drop_out_of_the_majority() {
        let mut ballots = many(3, &["red"]);
        ballots.extend(many(2, &["blue"]));
        ballots.extend(many(2, &["green"]));
        let result = instant_runoff(&["red", "blue", "green"], &ballots);
        // Green goes out (tie with blue broken by catalog order), its ballots
        // exhaust, and red's 3 beat blue's 2 among the 5 still counting.
        assert_eq!(result.rounds[0].eliminated, ["green"]);
        assert_eq!(result.rounds[1].exhausted, 2);
        assert_eq!(result.winner.as_deref(), Some("red"));
    }

    #[test]
    fn places_after_first_follow_the_voters_not_the_catalog() {
        // One ballot wins outright in round one; its later choices must
        // still come out in its own order.
        let result = instant_runoff(
            &["red", "orange", "yellow", "green", "blue"],
            &[ballot(&["blue", "yellow", "red"])],
        );
        assert_eq!(result.rounds.len(), 1);
        assert_eq!(result.order, ["blue", "yellow", "red"]);
    }

    #[test]
    fn second_place_is_the_runoff_without_the_winner() {
        // Red wins, but without red its voters' second choice (green)
        // beats blue.
        let mut ballots = many(5, &["red", "green"]);
        ballots.extend(many(3, &["blue"]));
        ballots.extend(many(1, &["green"]));
        let result = instant_runoff(&["red", "green", "blue"], &ballots);
        assert_eq!(result.order, ["red", "green", "blue"]);
    }

    #[test]
    fn ties_break_the_same_way_every_time() {
        let ballots = vec![ballot(&["red"]), ballot(&["blue"])];
        let a = instant_runoff(&["red", "blue"], &ballots);
        let b = instant_runoff(&["red", "blue"], &ballots);
        assert_eq!(a, b);
        assert_eq!(a.winner.as_deref(), Some("red"));
    }

    #[test]
    fn elo_is_zero_sum_and_skips_outsiders() {
        let results = vec![
            ("red".to_string(), "blue".to_string()),
            ("red".to_string(), "puce".to_string()),
        ];
        let board = elo_standings(&["red", "blue", "green"], &results);
        assert_eq!(board.len(), 2);
        assert_eq!(board[0].slug, "red");
        assert_eq!((board[0].wins, board[0].losses), (1, 0));
        assert!((board[0].elo + board[1].elo - 2.0 * ELO_START).abs() < 1e-9);
    }

    #[test]
    fn pair_keys_ignore_order() {
        assert_eq!(pair_key("red", "blue"), pair_key("blue", "red"));
    }
}
