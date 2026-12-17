//! Live results: the server announces every vote, open screens refetch.
//!
//! A vote bumps a counter in a `watch` channel; `/api/v1/live` streams it to
//! every open results screen as server-sent events, and each event marks the
//! results reads stale. The events carry no data, only "something changed",
//! so the reads stay the one source of truth and a missed event costs
//! nothing but a moment of staleness.
//!
//! One process holds the channel. Run more than one server replica and each
//! announces only its own votes; a shared notifier (SurrealDB `LIVE SELECT`)
//! would be the fix then.

use dioxus::prelude::*;
use dioxus_fullstack::ServerEvents;
use serde::{Deserialize, Serialize};

/// "The votes changed." `version` only orders them.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct VotesChanged {
    pub version: u64,
}

#[cfg(feature = "server")]
fn channel() -> &'static tokio::sync::watch::Sender<u64> {
    static CHANNEL: std::sync::OnceLock<tokio::sync::watch::Sender<u64>> =
        std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| tokio::sync::watch::channel(0).0)
}

/// Called after every vote is saved.
#[cfg(feature = "server")]
pub fn announce_vote() {
    channel().send_modify(|version| *version += 1);
}

/// The stream. Guarded like any endpoint: every visitor has a guest session
/// by the time a results screen opens.
#[get("/api/v1/live")]
pub async fn live_votes() -> Result<ServerEvents<VotesChanged>> {
    let mut changes = channel().subscribe();
    Ok(ServerEvents::new(move |mut tx| async move {
        // A hello first, at once. A proxy may hold the response headers until
        // the first byte of the body: Cloudflare does, so without this the
        // stream sat unconnected until the first vote or the 15 s keep-alive.
        // The screen fetched fresh data just now, so the client ignores it.
        let version = *changes.borrow_and_update();
        if tx.send(VotesChanged { version }).await.is_err() {
            return;
        }
        while changes.changed().await.is_ok() {
            let version = *changes.borrow_and_update();
            if tx.send(VotesChanged { version }).await.is_err() {
                // The screen closed.
                break;
            }
        }
    }))
}

/// Keeps the results reads fresh while the calling screen is mounted, and
/// says whether the stream is connected (for the "Live" badge).
///
/// Reconnects after a dropped stream (a server restart, a phone waking up),
/// refetching once on reconnect for whatever it missed meanwhile.
pub fn use_live_votes() -> ReadSignal<bool> {
    let mut connected = use_signal(|| false);
    use_future(move || async move {
        // Server rendering would hold the stream open forever in a task
        // nobody reads.
        if cfg!(feature = "server") {
            return;
        }
        let mut first = true;
        loop {
            if let Ok(mut events) = live_votes().await {
                connected.set(true);
                if !first {
                    crate::data_change::invalidate(crate::data_change::DataChange::Votes);
                }
                first = false;
                // The first event is the server's hello (see `live_votes`).
                let mut hello = true;
                while let Some(Ok(_)) = events.recv().await {
                    if !std::mem::take(&mut hello) {
                        crate::data_change::invalidate(crate::data_change::DataChange::Votes);
                    }
                }
            }
            connected.set(false);
            dioxus::timers::sleep(std::time::Duration::from_secs(3)).await;
        }
    });
    connected.into()
}
