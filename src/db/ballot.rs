//! Ranked ballots: one per person per poll, counted by instant runoff.

use crate::colors::Poll;
use crate::tally::RunoffResult;
#[cfg(feature = "server")]
use crate::telemetry::Traced;
use dioxus::prelude::*;

/// The most colors one ballot may rank. A ballot need not rank them all;
/// unranked colors simply never receive it.
pub fn max_ranked(poll: Poll) -> usize {
    poll.len()
}

/// Checks a ranking against `poll`: at least one color, each in the poll,
/// none twice. A plain function so the screen can say the same thing
/// before sending.
pub fn validate_ranking(poll: Poll, ranking: &[String]) -> Result<Vec<String>, String> {
    if ranking.is_empty() {
        return Err("Rank at least one color.".to_string());
    }
    if ranking.len() > max_ranked(poll) {
        return Err("That ballot ranks more colors than the poll has.".to_string());
    }
    for (at, slug) in ranking.iter().enumerate() {
        if !poll.contains(slug) {
            return Err(format!(
                "{} is not in the {} poll.",
                crate::colors::color_name(slug),
                poll.label()
            ));
        }
        if ranking[..at].contains(slug) {
            return Err(format!(
                "{} is ranked twice.",
                crate::colors::color_name(slug)
            ));
        }
    }
    Ok(ranking.to_vec())
}

/// Your saved ranking in `poll`, favorite first; empty if you have not voted.
#[get("/api/v1/my_ballot?poll", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn my_ballot(poll: Poll) -> Result<Vec<String>> {
    let ranking = db
        .query("SELECT VALUE ranking FROM ballot WHERE owner = $user AND poll = $poll")
        .bind(("user", session_user.record_id()))
        .bind(("poll", poll.to_string()))
        .traced("ballot.my_ballot")
        .await?
        .take::<Vec<Vec<String>>>(0)?;
    Ok(ranking.into_iter().next().unwrap_or_default())
}

/// Saves your ballot in `poll`, replacing any earlier one.
#[post("/api/v1/save_ballot", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn save_ballot(poll: Poll, ranking: Vec<String>) -> Result<()> {
    let ranking = validate_ranking(poll, &ranking).map_err(crate::api_errors::user_error)?;

    // The unique (owner, poll) index means this either updates the one
    // ballot or creates it; two racing saves cannot leave two.
    db.query(
        "UPSERT ballot
         SET owner = $user, poll = $poll, ranking = $ranking, updated_at = time::now()
         WHERE owner = $user AND poll = $poll",
    )
    .bind(("user", session_user.record_id()))
    .bind(("poll", poll.to_string()))
    .bind(("ranking", ranking))
    .traced("ballot.save_ballot")
    .await?
    .check()?;

    crate::live::announce_vote();
    Ok(())
}

/// The instant-runoff count for `poll`: every ballot cast in it, or with a
/// group code, its members' ballots.
#[get("/api/v1/runoff?poll&group", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn runoff_results(poll: Poll, group: Option<String>) -> Result<RunoffResult> {
    let crew = super::scope(&db, session_user.record_id(), group).await?;
    Ok(count_runoff(&db, poll, crew).await?)
}

/// The count itself, for the server function and the link preview
/// (src/share.rs), which has no session to go through one.
#[cfg(feature = "server")]
pub async fn count_runoff(
    db: &surrealdb::Surreal<surrealdb::engine::remote::ws::Client>,
    poll: Poll,
    crew: Option<g3_auth::RecordId>,
) -> surrealdb::Result<RunoffResult> {
    let ballots = db
        .query(
            "SELECT VALUE ranking FROM ballot WHERE poll = $poll AND ($crew = NONE
                OR owner IN (SELECT VALUE owner FROM membership WHERE crew = $crew))",
        )
        .bind(("poll", poll.to_string()))
        .bind(("crew", crew))
        .traced("ballot.count_runoff")
        .await?
        .take::<Vec<Vec<String>>>(0)?;
    // A color dropped from the catalog since a ballot was cast is skipped
    // over on that ballot, like an eliminated one.
    let candidates: Vec<&str> = poll.colors().map(|swatch| swatch.slug).collect();
    Ok(crate::tally::instant_runoff(&candidates, &ballots))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slugs(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_ballot_ranks_something() {
        assert!(validate_ranking(Poll::Classic, &[]).is_err());
    }

    #[test]
    fn colors_outside_the_poll_are_refused() {
        assert!(validate_ranking(Poll::Classic, &slugs(&["puce"])).is_err());
        assert!(validate_ranking(Poll::AnythingGoes, &slugs(&["puce"])).is_ok());
        assert!(validate_ranking(Poll::Classic, &slugs(&["ultraviolet"])).is_err());
    }

    #[test]
    fn a_color_counts_once() {
        let err = validate_ranking(Poll::Classic, &slugs(&["red", "blue", "red"])).unwrap_err();
        assert_eq!(err, "Red is ranked twice.");
    }

    #[test]
    fn a_full_ranking_is_fine() {
        let all: Vec<String> = Poll::Classic.colors().map(|s| s.slug.to_string()).collect();
        assert!(validate_ranking(Poll::Classic, &all).is_ok());
    }

    #[test]
    fn the_schema_accepts_every_poll() {
        use strum::IntoEnumIterator;
        let schema = include_str!("../../database/schema/ballot.surql");
        for poll in Poll::iter() {
            assert!(
                schema.contains(&format!("\"{poll}\"")),
                "database/schema/ballot.surql does not allow the {poll} poll"
            );
        }
    }
}
