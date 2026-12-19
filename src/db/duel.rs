//! Head-to-heads: two colors, pick one. One verdict per person per pair.

use crate::colors::Poll;
use crate::tally::Standing;
#[cfg(feature = "server")]
use crate::telemetry::Traced;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

/// The next two colors to judge.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct DuelPair {
    pub left: String,
    pub right: String,
    /// Pairs in this poll you have judged, and how many there are.
    pub judged: u32,
    pub total: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct DuelBoard {
    /// Best first; colors never in a duel are left off.
    pub standings: Vec<Standing>,
    /// Verdicts between this poll's colors, everyone's.
    pub duels: u32,
}

/// Every unordered pair of `poll`'s colors, as `pair_key`s with their two
/// slugs.
#[cfg_attr(
    not(feature = "server"),
    allow(dead_code, reason = "Used by server functions and tests.")
)]
fn pairs(poll: Poll) -> Vec<(String, &'static str, &'static str)> {
    let slugs: Vec<&'static str> = poll.colors().map(|swatch| swatch.slug).collect();
    let mut out = Vec::with_capacity(slugs.len() * (slugs.len() - 1) / 2);
    for (at, a) in slugs.iter().enumerate() {
        for b in &slugs[at + 1..] {
            out.push((crate::tally::pair_key(a, b), *a, *b));
        }
    }
    out
}

/// A random number with no RNG dependency: std's hasher is seeded randomly
/// per instance.
#[cfg(feature = "server")]
fn random_below(bound: usize) -> usize {
    use std::hash::{BuildHasher, RandomState};
    (RandomState::new().hash_one(0u8) % bound as u64) as usize
}

/// A pair from `poll` you have not judged, at random; once you have judged
/// them all, any pair (your verdict on it can change).
#[get("/api/v1/next_duel?poll", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn next_duel(poll: Poll) -> Result<DuelPair> {
    let judged = db
        .query("SELECT VALUE pair FROM duel WHERE owner = $user")
        .bind(("user", session_user.record_id()))
        .traced("duel.next_duel")
        .await?
        .take::<Vec<String>>(0)?;
    let all = pairs(poll);
    let fresh: Vec<_> = all
        .iter()
        .filter(|(key, _, _)| !judged.contains(key))
        .collect();
    let judged_here = (all.len() - fresh.len()) as u32;
    let pool: Vec<_> = if fresh.is_empty() {
        all.iter().collect()
    } else {
        fresh
    };
    let (_, a, b) = pool[random_below(pool.len())];
    // Which side each lands on is random too, so neither side is favored.
    let (left, right) = if random_below(2) == 0 { (a, b) } else { (b, a) };
    Ok(DuelPair {
        left: left.to_string(),
        right: right.to_string(),
        judged: judged_here,
        total: all.len() as u32,
    })
}

/// Records that `winner` beat `loser`, replacing your earlier verdict on
/// the pair.
#[post("/api/v1/vote_duel", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn vote_duel(winner: String, loser: String) -> Result<()> {
    if winner == loser {
        return Err(crate::api_errors::user_error("Pick between two colors."));
    }
    if crate::colors::swatch(&winner).is_none() || crate::colors::swatch(&loser).is_none() {
        return Err(crate::api_errors::user_error(
            "One of those colors is no longer on the list.",
        ));
    }
    db.query(
        "UPSERT duel
         SET owner = $user, winner = $winner, loser = $loser, pair = $pair, updated_at = time::now()
         WHERE owner = $user AND pair = $pair",
    )
    .bind(("user", session_user.record_id()))
    .bind(("pair", crate::tally::pair_key(&winner, &loser)))
    .bind(("winner", winner))
    .bind(("loser", loser))
    .traced("duel.vote_duel")
    .await?
    .check()?;

    crate::live::announce_vote();
    Ok(())
}

#[cfg(feature = "server")]
use surrealdb_types::SurrealValue;

#[cfg(feature = "server")]
#[derive(SurrealValue, Debug)]
struct ResultRow {
    winner: String,
    loser: String,
    // Selected only so the rows can be ordered by it.
    #[allow(dead_code, reason = "Read by the query's ORDER BY, not by Rust.")]
    updated_at: surrealdb_types::Datetime,
}

/// The Elo board for `poll`, replayed from every verdict between its colors:
/// everyone's, or with a group code, its members'.
#[get("/api/v1/duel_board?poll&group", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn duel_board(poll: Poll, group: Option<String>) -> Result<DuelBoard> {
    let crew = super::scope(&db, session_user.record_id(), group).await?;
    let rows = db
        .query(
            "SELECT winner, loser, updated_at FROM duel WHERE $crew = NONE
                OR owner IN (SELECT VALUE owner FROM membership WHERE crew = $crew)
             ORDER BY updated_at ASC",
        )
        .bind(("crew", crew))
        .traced("duel.duel_board")
        .await?
        .take::<Vec<ResultRow>>(0)?;
    let results: Vec<(String, String)> = rows
        .into_iter()
        .filter(|row| poll.contains(&row.winner) && poll.contains(&row.loser))
        .map(|row| (row.winner, row.loser))
        .collect();
    let candidates: Vec<&str> = poll.colors().map(|swatch| swatch.slug).collect();
    Ok(DuelBoard {
        standings: crate::tally::elo_standings(&candidates, &results),
        duels: results.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_once() {
        let n = Poll::Classic.len();
        let all = pairs(Poll::Classic);
        assert_eq!(all.len(), n * (n - 1) / 2);
        let unique: std::collections::HashSet<_> = all.iter().map(|(k, _, _)| k).collect();
        assert_eq!(unique.len(), all.len());
    }
}
