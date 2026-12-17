# Favorite Color

Polls for everyone's favorite color, on the g3 stack (Dioxus fullstack,
SurrealDB, g3-ui).

- **Ranked choice, instant runoff.** Tap colors in order; the count runs
  round by round, and Results can play it back.
- **Polls in tiers and families.** Classic (the eleven basic colors),
  Expanded, and Anything Goes nest like ladder tiers; Reds, Greens, Blues and
  the rest pick the best shade of each color.
- **Live results** over server-sent events (`src/live.rs`).
- **One ballot per browser.** A first visit quietly gets a guest session; the
  cookie brings your ballot back and replaces it when you vote again.
- **Groups.** Make a group, send its invite link, and see results and Elo
  ratings counted among its members. Your one ballot counts for everyone and
  in each group you're in.
- **Head to head.** Pick between two colors; every pick feeds an Elo board per
  poll.
- **Link previews.** `/` and `/share/<poll>` carry Open Graph tags, and
  `/og/<poll>.png` draws the current results, so a Discord link shows the
  latest standings. Set `PUBLIC_URL` if a proxy hides the public host.

The catalog of colors is `src/colors.rs`; the counting is `src/tally.rs`.

## Run it

```bash
cp .env.template .env
just setup
just db-up
just dev            # http://localhost:8080
```

## Deploy (self-hosted, web)

Every push to `main` publishes `ghcr.io/gateway3b/favorite-color`
(`.github/workflows/image.yml`). On the server:

```bash
curl -O https://raw.githubusercontent.com/Gateway3B/favorite-color/main/compose.production.yml
curl -o .env.production https://raw.githubusercontent.com/Gateway3B/favorite-color/main/.env.production.template
# set SURREALDB_PASSWORD (and APP_PORT / PUBLIC_URL) in .env.production
docker compose -f compose.production.yml --env-file .env.production up -d
```

The app listens on `127.0.0.1:$APP_PORT` (8080 by default) with its own
SurrealDB beside it; the schema is applied at startup. Serve it over HTTPS
(reverse proxy or Cloudflare tunnel): voter cookies are Secure, so plain HTTP
would treat every visit as a new voter. To update, run `pull` and then
`up -d` with the same two flags.

The stack's own documentation is in `docs/` and `AGENTS.md`.
