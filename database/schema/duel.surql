-- One head-to-head verdict: someone was shown two colors and picked
-- `winner`. One per person per pair; judging the pair again replaces it.
-- Not tied to a poll: the Elo board for a poll replays the duels between its
-- colors, so a Red-vs-Blue verdict counts on every board.
DEFINE TABLE IF NOT EXISTS duel TYPE NORMAL SCHEMAFULL PERMISSIONS NONE;

DEFINE FIELD IF NOT EXISTS owner ON duel TYPE record<user>;
DEFINE FIELD IF NOT EXISTS winner ON duel TYPE string;
DEFINE FIELD IF NOT EXISTS loser ON duel TYPE string;
-- `pair_key(winner, loser)`: the two slugs in sorted order.
DEFINE FIELD IF NOT EXISTS pair ON duel TYPE string;
DEFINE FIELD IF NOT EXISTS updated_at ON duel TYPE datetime DEFAULT time::now();

DEFINE INDEX IF NOT EXISTS duel_owner_pair_idx ON duel FIELDS owner, pair UNIQUE;
DEFINE INDEX IF NOT EXISTS duel_updated_idx ON duel FIELDS updated_at;
