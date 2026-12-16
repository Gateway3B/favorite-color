-- One person's ranked ballot in one poll. Voting again replaces it, so the
-- unique index on (owner, poll) is what makes it one vote per cookie.
DEFINE TABLE IF NOT EXISTS ballot TYPE NORMAL SCHEMAFULL PERMISSIONS NONE;

DEFINE FIELD IF NOT EXISTS owner ON ballot TYPE record<user>;
-- A `Poll`'s kebab-case name (src/colors.rs).
DEFINE FIELD IF NOT EXISTS poll ON ballot TYPE string
    ASSERT $value IN ["classic", "expanded", "anything-goes", "reds", "oranges", "yellows",
        "greens", "blues", "purples", "pinks", "browns", "neutrals"];
-- Color slugs, favorite first. Checked against the poll in Rust
-- (`validate_ranking`), since the catalog lives in code.
DEFINE FIELD IF NOT EXISTS ranking ON ballot TYPE array<string>;
DEFINE FIELD IF NOT EXISTS created_at ON ballot TYPE datetime DEFAULT time::now();
DEFINE FIELD IF NOT EXISTS updated_at ON ballot TYPE datetime DEFAULT time::now();

DEFINE INDEX IF NOT EXISTS ballot_owner_poll_idx ON ballot FIELDS owner, poll UNIQUE;
DEFINE INDEX IF NOT EXISTS ballot_poll_idx ON ballot FIELDS poll;
