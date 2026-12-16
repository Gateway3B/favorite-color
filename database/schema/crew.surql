-- A group of friends who compare results. Named `crew` because `group` is
-- a SurrealQL keyword; the app calls it a group everywhere people see it.
-- No `owner`: a group outlives the account that made it, and leaving or
-- deleting an account only removes that member.
DEFINE TABLE IF NOT EXISTS crew TYPE NORMAL SCHEMAFULL PERMISSIONS NONE;

DEFINE FIELD IF NOT EXISTS name ON crew TYPE string;
-- The invite: whoever has it can join. Generated (`new_code`), uppercase.
DEFINE FIELD IF NOT EXISTS code ON crew TYPE string;
DEFINE FIELD IF NOT EXISTS created_at ON crew TYPE datetime DEFAULT time::now();

DEFINE INDEX IF NOT EXISTS crew_code_idx ON crew FIELDS code UNIQUE;
