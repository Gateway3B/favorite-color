//! Groups: friends comparing results among themselves.
//!
//! A group does not have its own ballots. Its results count the ballots and
//! duels its members cast anyway, so you vote once and see where you stand
//! with everyone and with each group you are in. Joining takes the group's
//! code, which its invite link carries.

#[cfg(feature = "server")]
use crate::telemetry::Traced;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

/// A group as its members see it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct GroupSummary {
    pub code: String,
    pub name: String,
    pub members: u32,
    /// Whether the signed-in person is in it (a join page shows groups you
    /// are not in yet).
    pub member: bool,
}

pub const GROUP_NAME_MAX: usize = 40;

/// Letters and digits without the easily confused ones (0/O, 1/I/L), so a code
/// read aloud or off a screen goes in right the first time.
#[cfg_attr(
    not(feature = "server"),
    allow(dead_code, reason = "Used by server functions and tests.")
)]
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

#[cfg_attr(
    not(feature = "server"),
    allow(dead_code, reason = "Used by server functions and tests.")
)]
const CODE_LEN: usize = 6;

pub fn validate_group_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Give the group a name.".to_string());
    }
    if name.chars().count() > GROUP_NAME_MAX {
        return Err(format!(
            "Group names are limited to {GROUP_NAME_MAX} characters."
        ));
    }
    Ok(name)
}

/// A code as people type it: case and spaces do not matter.
pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase()
}

#[cfg(feature = "server")]
fn new_code() -> String {
    use std::hash::{BuildHasher, RandomState};
    let mut seed = RandomState::new().hash_one(0u8);
    (0..CODE_LEN)
        .map(|_| {
            let pick = (seed % CODE_ALPHABET.len() as u64) as usize;
            seed /= CODE_ALPHABET.len() as u64;
            CODE_ALPHABET[pick] as char
        })
        .collect()
}

#[cfg(feature = "server")]
type Db = surrealdb::Surreal<surrealdb::engine::remote::ws::Client>;

#[cfg(feature = "server")]
use g3_auth::RecordId;

#[cfg(feature = "server")]
use surrealdb_types::SurrealValue;

#[cfg(feature = "server")]
#[derive(SurrealValue, Debug)]
struct SummaryRow {
    code: String,
    name: String,
    members: u32,
    member: bool,
}

#[cfg(feature = "server")]
impl From<SummaryRow> for GroupSummary {
    fn from(row: SummaryRow) -> Self {
        GroupSummary {
            code: row.code,
            name: row.name,
            members: row.members,
            member: row.member,
        }
    }
}

#[cfg(feature = "server")]
const SUMMARY_FIELDS: &str = "code, name,
    count((SELECT id FROM membership WHERE crew = $parent.id)) AS members,
    count((SELECT id FROM membership WHERE crew = $parent.id AND owner = $user)) > 0 AS member";

#[cfg(feature = "server")]
async fn summary_by_code(db: &Db, user: RecordId, code: String) -> Result<Option<GroupSummary>> {
    let row = db
        .query(format!(
            "SELECT {SUMMARY_FIELDS} FROM crew WHERE code = $code"
        ))
        .bind(("code", code))
        .bind(("user", user))
        .traced("group.summary_by_code")
        .await?
        .take::<Option<SummaryRow>>(0)?;
    Ok(row.map(GroupSummary::from))
}

/// The group a results read is scoped to, after checking the reader is in
/// it. `None` is everyone.
#[cfg(feature = "server")]
pub async fn scope(db: &Db, user: RecordId, code: Option<String>) -> Result<Option<RecordId>> {
    let Some(code) = code else {
        return Ok(None);
    };
    let crew = db
        .query(
            "SELECT VALUE crew FROM membership
             WHERE owner = $user AND crew.code = $code",
        )
        .bind(("user", user))
        .bind(("code", normalize_code(&code)))
        .traced("group.scope")
        .await?
        .take::<Option<RecordId>>(0)?;
    match crew {
        Some(crew) => Ok(Some(crew)),
        None => Err(crate::api_errors::user_error(
            "You're not in that group. Ask a member for its invite link.",
        )),
    }
}

/// Your groups, by name.
#[get("/api/v1/my_groups", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn my_groups() -> Result<Vec<GroupSummary>> {
    let rows = db
        .query(format!(
            "SELECT {SUMMARY_FIELDS} FROM crew
             WHERE id IN (SELECT VALUE crew FROM membership WHERE owner = $user)
             ORDER BY name"
        ))
        .bind(("user", session_user.record_id()))
        .traced("group.my_groups")
        .await?
        .take::<Vec<SummaryRow>>(0)?;
    Ok(rows.into_iter().map(GroupSummary::from).collect())
}

/// One group by its code, for the invite page. `None` for no such group.
#[get("/api/v1/group?code", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn group_by_code(code: String) -> Result<Option<GroupSummary>> {
    summary_by_code(&db, session_user.record_id(), normalize_code(&code)).await
}

/// Makes a group and puts you in it.
#[post("/api/v1/create_group", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn create_group(name: String) -> Result<GroupSummary> {
    let name = validate_group_name(&name).map_err(crate::api_errors::user_error)?;
    let user = session_user.record_id();
    // A clash with an existing code fails the unique index; try another.
    for _ in 0..5 {
        let code = new_code();
        let created = db
            .query(
                "BEGIN TRANSACTION;
                 LET $crew = (CREATE ONLY crew SET name = $name, code = $code).id;
                 CREATE membership SET owner = $user, crew = $crew;
                 COMMIT TRANSACTION;",
            )
            .bind(("name", name.clone()))
            .bind(("code", code.clone()))
            .bind(("user", user.clone()))
            .traced("group.create_group")
            .await?
            .check();
        if created.is_ok() {
            crate::live::announce_vote();
            return summary_by_code(&db, user, code)
                .await?
                .ok_or_else(|| dioxus::CapturedError::msg("The new group is missing."));
        }
    }
    Err(dioxus::CapturedError::msg(
        "Could not find a free group code.",
    ))
}

/// Joins the group with `code`. Joining one you are in already is fine.
#[post("/api/v1/join_group", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn join_group(code: String) -> Result<GroupSummary> {
    let code = normalize_code(&code);
    let user = session_user.record_id();
    let joined = db
        .query(
            "LET $crew = (SELECT VALUE id FROM ONLY crew WHERE code = $code LIMIT 1);
             IF $crew != NONE {
                 UPSERT membership SET owner = $user, crew = $crew
                 WHERE owner = $user AND crew = $crew;
             };
             RETURN $crew != NONE;",
        )
        .bind(("code", code.clone()))
        .bind(("user", user.clone()))
        .traced("group.join_group")
        .await?
        .take::<Option<bool>>(2)?;
    if joined != Some(true) {
        return Err(crate::api_errors::user_error(
            "No group has that code. Check it and try again.",
        ));
    }
    crate::live::announce_vote();
    summary_by_code(&db, user, code)
        .await?
        .ok_or_else(|| dioxus::CapturedError::msg("The group is missing."))
}

/// Leaves the group with `code`. Your ballots stay; they just stop counting
/// in its results.
#[post("/api/v1/leave_group", crate::StateExtractor { db, session_user, .. }: crate::StateExtractor)]
pub async fn leave_group(code: String) -> Result<()> {
    db.query("DELETE membership WHERE owner = $user AND crew.code = $code")
        .bind(("user", session_user.record_id()))
        .bind(("code", normalize_code(&code)))
        .traced("group.leave_group")
        .await?
        .check()?;
    crate::live::announce_vote();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!(
            validate_group_name("  Color   Club ").unwrap(),
            "Color Club"
        );
        assert!(validate_group_name("   ").is_err());
        assert!(validate_group_name(&"x".repeat(GROUP_NAME_MAX + 1)).is_err());
    }

    #[test]
    fn codes_ignore_case_spaces_and_dashes() {
        assert_eq!(normalize_code(" abc-12x "), "ABC12X");
    }

    #[test]
    fn the_code_alphabet_leaves_out_confusable_characters() {
        for c in [b'0', b'O', b'1', b'I', b'L'] {
            assert!(!CODE_ALPHABET.contains(&c));
        }
    }

    #[cfg(feature = "server")]
    #[test]
    fn new_codes_are_well_formed() {
        for _ in 0..50 {
            let code = new_code();
            assert_eq!(code.len(), CODE_LEN);
            assert!(code.bytes().all(|c| CODE_ALPHABET.contains(&c)));
        }
    }
}
