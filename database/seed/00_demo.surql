-- Demo data: a few ballots and duels from accounts nobody signs into, so a
-- fresh clone has results on screen. Fixed ids and UPSERT, so re-running is
-- a no-op.

UPSERT user:demo1 CONTENT { handle: "demo1", display_name: "Demo 1", email: NONE, appearance_mode: "md", color_scheme: "auto", created_at: time::now() };
UPSERT user:demo2 CONTENT { handle: "demo2", display_name: "Demo 2", email: NONE, appearance_mode: "md", color_scheme: "auto", created_at: time::now() };
UPSERT user:demo3 CONTENT { handle: "demo3", display_name: "Demo 3", email: NONE, appearance_mode: "md", color_scheme: "auto", created_at: time::now() };

UPSERT ballot:demo1 CONTENT { owner: user:demo1, poll: "classic", ranking: ["green", "blue", "black"] };
UPSERT ballot:demo2 CONTENT { owner: user:demo2, poll: "classic", ranking: ["blue", "purple", "green"] };
UPSERT ballot:demo3 CONTENT { owner: user:demo3, poll: "classic", ranking: ["red", "blue"] };

UPSERT duel:demo1 CONTENT { owner: user:demo1, winner: "green", loser: "red", pair: "green|red" };
UPSERT duel:demo2 CONTENT { owner: user:demo2, winner: "blue", loser: "green", pair: "blue|green" };
