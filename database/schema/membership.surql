-- Who is in which group. A group's results count its members' ballots and
-- duels, so a person votes once and sees it counted everywhere they belong.
DEFINE TABLE IF NOT EXISTS membership TYPE NORMAL SCHEMAFULL PERMISSIONS NONE;

DEFINE FIELD IF NOT EXISTS owner ON membership TYPE record<user>;
DEFINE FIELD IF NOT EXISTS crew ON membership TYPE record<crew>;
DEFINE FIELD IF NOT EXISTS joined_at ON membership TYPE datetime DEFAULT time::now();

DEFINE INDEX IF NOT EXISTS membership_owner_crew_idx ON membership FIELDS owner, crew UNIQUE;
DEFINE INDEX IF NOT EXISTS membership_crew_idx ON membership FIELDS crew;
