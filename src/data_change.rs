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

use crate::db::{duel_board, group_by_code, my_ballot, my_groups, runoff_results};

/// What a mutation changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataChange {
    /// A ballot or a duel verdict was saved, by anyone (`save_ballot`,
    /// `vote_duel`, or an event on the live stream).
    Votes,
    /// Your own ballot was saved (`save_ballot`).
    MyBallot,
    /// You made, joined or left a group (`create_group`, `join_group`,
    /// `leave_group`): its member count, and whose votes its results count.
    Groups,
}

/// Marks the cached reads `change` can affect stale, so mounted screens
/// refetch them while still showing what they had.
pub fn invalidate(change: DataChange) {
    match change {
        DataChange::Votes => {
            invalidate_cached(runoff_results);
            invalidate_cached(duel_board);
            // Joins and leaves arrive on the live stream too.
            invalidate_cached(my_groups);
            invalidate_cached(group_by_code);
        }
        DataChange::MyBallot => {
            invalidate_cached(my_ballot);
            invalidate_cached(runoff_results);
        }
        DataChange::Groups => {
            invalidate_cached(my_groups);
            invalidate_cached(group_by_code);
            invalidate_cached(runoff_results);
            invalidate_cached(duel_board);
        }
    }
}
