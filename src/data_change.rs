//! What each kind of change makes stale in the client cache.
//!
//! A mutation reports what it changed with [`AppState::changed`](
//! crate::state::AppState::changed); only the cached reads that can see
//! that change refetch, instead of every read on every screen. The live
//! stream (`crate::live`) calls [`invalidate`] too, for other people's votes.
//!
//! Each list below is every cached read whose query touches a table the
//! change writes. When a server function starts reading another table, or a
//! mutation starts writing one, update the lists here in the same change.

use g3_cache::invalidate_cached;

use crate::db::{duel_board, my_ballot, runoff_results};

/// What a mutation changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataChange {
    /// A ballot or a duel verdict was saved, by anyone (`save_ballot`,
    /// `vote_duel`, or an event on the live stream).
    Votes,
    /// Your own ballot was saved (`save_ballot`).
    MyBallot,
}

/// Marks the cached reads `change` can affect stale, so mounted screens
/// refetch them while still showing what they had.
pub fn invalidate(change: DataChange) {
    match change {
        DataChange::Votes => {
            invalidate_cached(runoff_results);
            invalidate_cached(duel_board);
        }
        DataChange::MyBallot => {
            invalidate_cached(my_ballot);
            invalidate_cached(runoff_results);
        }
    }
}
