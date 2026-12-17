//! Link previews: what Discord (and Slack, iMessage…) shows for a link.
//!
//! Crawlers read Open Graph tags from the HTML and fetch `og:image`, with no
//! cookie and no JavaScript, so all of this is plain axum outside the
//! session layers:
//!
//! - `/share/{poll}`: a page of tags for one poll's results that sends a
//!   person on to `/results/{poll}`. The Results screen's Share button
//!   copies it.
//! - `/` gets the same tags, for the Classic poll, added to its HTML by
//!   [`preview_root`].
//! - `/og/{poll}.png`: the results as a picture, drawn per request.
//!
//! The image URL carries a fingerprint of the results, so a crawler that
//! caches images by URL fetches a new one once the results change.
//! Discord also caches each link's unfurl for a while on its own side,
//! which nothing here can reach.

use std::hash::{Hash, Hasher};
use std::str::FromStr;
use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    extract::{Path, Request},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{Html, IntoResponse, Response},
    routing::get,
};
use dioxus::server::axum::Extension;
use surrealdb::{Surreal, engine::remote::ws::Client};

use crate::colors::{Poll, Swatch, color_name, swatch};
use crate::tally::RunoffResult;

type Db = Arc<Surreal<Client>>;

pub fn router(db: Db) -> Router {
    Router::new()
        .route("/share/{poll}", get(share_page))
        .route("/og/{file}", get(og_image))
        .layer(Extension(db))
}

// --- The words ---------------------------------------------------------

pub struct Preview {
    pub title: String,
    pub description: String,
    /// Changes whenever the results do.
    pub fingerprint: String,
    /// The winner's color, which tints the embed's side stripe.
    pub accent: &'static str,
}

pub fn preview(poll: Poll, result: &RunoffResult) -> Preview {
    let title = format!("Favorite Color: {} poll", poll.label());
    let ballots = result.ballots;
    let ballot_word = if ballots == 1 { "ballot" } else { "ballots" };
    let description = match result.winner.as_deref() {
        None if ballots == 0 => "No ballots yet. Rank your favorite colors.".to_string(),
        None => format!("{ballots} {ballot_word} and no winner yet."),
        Some(winner) => {
            let rounds = result.rounds.len();
            let round_word = if rounds == 1 { "round" } else { "rounds" };
            let mut text = format!(
                "{} wins after {rounds} {round_word} of instant runoff ({ballots} {ballot_word}).",
                color_name(winner)
            );
            let rest: Vec<&str> = result
                .order
                .iter()
                .skip(1)
                .take(4)
                .map(|s| color_name(s))
                .collect();
            if !rest.is_empty() {
                text.push_str(&format!(" Then {}.", rest.join(", ")));
            }
            text
        }
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (ballots, &result.order, &result.winner).hash(&mut hasher);
    Preview {
        title,
        description,
        fingerprint: format!("{:016x}", hasher.finish()),
        accent: result
            .winner
            .as_deref()
            .and_then(swatch)
            .map_or("#7b2fbe", |swatch| swatch.hex),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The tags, for a page at `url` whose image lives under `origin`.
pub fn meta_tags(origin: &str, url: &str, poll: Poll, preview: &Preview) -> String {
    let image = format!("{origin}/og/{poll}.png?v={}", preview.fingerprint);
    let (title, description) = (escape(&preview.title), escape(&preview.description));
    format!(
        r#"<meta property="og:type" content="website"><meta property="og:site_name" content="Favorite Color"><meta property="og:title" content="{title}"><meta property="og:description" content="{description}"><meta property="og:url" content="{url}"><meta property="og:image" content="{image}"><meta property="og:image:width" content="{W}"><meta property="og:image:height" content="{H}"><meta name="twitter:card" content="summary_large_image"><meta name="theme-color" content="{theme}">"#,
        url = escape(url),
        image = escape(&image),
        theme = preview.accent,
    )
}

// --- The picture ---------------------------------------------------------

pub const W: usize = 1200;
pub const H: usize = 630;
const BG: [u8; 3] = [0x14, 0x16, 0x1c];
const EDGE: [u8; 3] = [0x3a, 0x3f, 0x4b];

fn rgb(swatch: &Swatch) -> [u8; 3] {
    let at = |i: usize| u8::from_str_radix(&swatch.hex[i..i + 2], 16).unwrap_or(0);
    [at(1), at(3), at(5)]
}

struct Canvas(Vec<u8>);

impl Canvas {
    fn new() -> Self {
        Canvas(BG.repeat(W * H))
    }

    /// A rounded rectangle with a hairline edge, so black shows on the dark
    /// ground and white does not glare.
    fn block(&mut self, x: usize, y: usize, w: usize, h: usize, fill: [u8; 3]) {
        let r = 24.0_f64.min(w as f64 / 2.0).min(h as f64 / 2.0);
        for py in y..(y + h).min(H) {
            for px in x..(x + w).min(W) {
                // Distance outside the rounded corner, if in a corner square.
                let cx = (px as f64 + 0.5).clamp(x as f64 + r, (x + w) as f64 - r);
                let cy = (py as f64 + 0.5).clamp(y as f64 + r, (y + h) as f64 - r);
                let d = ((px as f64 + 0.5 - cx).powi(2) + (py as f64 + 0.5 - cy).powi(2)).sqrt();
                if d > r {
                    continue;
                }
                let color = if d > r - 3.0
                    || px < x + 3
                    || py < y + 3
                    || px + 3 >= x + w
                    || py + 3 >= y + h
                {
                    EDGE
                } else {
                    fill
                };
                let at = (py * W + px) * 3;
                self.0[at..at + 3].copy_from_slice(&color);
            }
        }
    }

    fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, W as u32, H as u32);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("in-memory PNG header");
            writer
                .write_image_data(&self.0)
                .expect("in-memory PNG data");
        }
        out
    }
}

/// The winner as a big block, the next five beside it, shorter as they go
/// down. With no ballots, the poll's colors as stripes.
pub fn render(poll: Poll, result: &RunoffResult) -> Vec<u8> {
    let mut canvas = Canvas::new();
    let ranked: Vec<&Swatch> = result.order.iter().filter_map(|s| swatch(s)).collect();
    if ranked.is_empty() {
        let colors: Vec<&Swatch> = poll.colors().collect();
        let stripe = W / colors.len().max(1);
        for (at, color) in colors.iter().enumerate() {
            let x = at * stripe;
            let w = if at + 1 == colors.len() {
                W - x
            } else {
                stripe
            };
            for py in 0..H {
                for px in x..x + w {
                    let i = (py * W + px) * 3;
                    canvas.0[i..i + 3].copy_from_slice(&rgb(color));
                }
            }
        }
        return canvas.png();
    }

    let margin = 40;
    let split = if ranked.len() > 1 { 660 } else { W - margin };
    canvas.block(
        margin,
        margin,
        split - margin - 20,
        H - 2 * margin,
        rgb(ranked[0]),
    );

    let rest = &ranked[1..ranked.len().min(6)];
    if !rest.is_empty() {
        let gap = 16;
        let area_x = split;
        let area_w = W - margin - area_x;
        let row_h = (H - 2 * margin - gap * 4) / 5;
        for (at, color) in rest.iter().enumerate() {
            let w = area_w * (100 - at * 12) / 100;
            canvas.block(area_x, margin + at * (row_h + gap), w, row_h, rgb(color));
        }
    }
    canvas.png()
}

// --- The routes ----------------------------------------------------------

/// The site's public address as the crawler reached it. `PUBLIC_URL`
/// overrides, for a proxy that rewrites the host.
fn origin(headers: &HeaderMap) -> String {
    // Set but empty (the compose default) means "not set".
    if let Ok(url) = std::env::var("PUBLIC_URL")
        && !url.trim().is_empty()
    {
        return url.trim().trim_end_matches('/').to_string();
    }
    // A proxy in front (the dev server's, a tunnel) names the host people
    // used in `X-Forwarded-Host`; `Host` is then the proxy's own hop.
    let host = ["x-forwarded-host", header::HOST.as_str()]
        .iter()
        .find_map(|name| headers.get(*name).and_then(|value| value.to_str().ok()))
        .unwrap_or("localhost");
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .unwrap_or(if cfg!(debug_assertions) {
            "http"
        } else {
            "https"
        });
    format!("{scheme}://{host}")
}

async fn share_page(
    Extension(db): Extension<Db>,
    Path(poll): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Ok(poll) = Poll::from_str(&poll) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(result) = crate::db::count_runoff(&db, poll, None).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let origin = origin(&headers);
    let target = format!("/results/{poll}");
    let preview = preview(poll, &result);
    let tags = meta_tags(&origin, &format!("{origin}/share/{poll}"), poll, &preview);
    Html(format!(
        r#"<!DOCTYPE html><html><head><meta charset="utf-8"><title>{title}</title>{tags}<meta http-equiv="refresh" content="0; url={target}"></head><body><a href="{target}">See the results</a></body></html>"#,
        title = escape(&preview.title),
    ))
    .into_response()
}

async fn og_image(Extension(db): Extension<Db>, Path(file): Path<String>) -> Response {
    let Some(Ok(poll)) = file.strip_suffix(".png").map(Poll::from_str) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(result) = crate::db::count_runoff(&db, poll, None).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    // Drawing is a few milliseconds of CPU; keep it off the async workers.
    let Ok(bytes) = tokio::task::spawn_blocking(move || render(poll, &result)).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            // The URL is versioned by fingerprint; a bare one stays short-lived.
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=300"),
            ),
        ],
        bytes,
    )
        .into_response()
}

/// Adds the Classic poll's tags to the HTML of `/`, the link people paste.
pub async fn preview_root(Extension(db): Extension<Db>, request: Request, next: Next) -> Response {
    if request.uri().path() != "/" || request.method() != axum::http::Method::GET {
        return next.run(request).await;
    }
    let origin = origin(request.headers());
    let response = next.run(request).await;
    let is_html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));
    if !is_html || !response.status().is_success() {
        return response;
    }
    let Ok(result) = crate::db::count_runoff(&db, Poll::Classic, None).await else {
        return response;
    };
    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 8 * 1024 * 1024).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let html = String::from_utf8_lossy(&bytes);
    let tags = meta_tags(
        &origin,
        &format!("{origin}/"),
        Poll::Classic,
        &preview(Poll::Classic, &result),
    );
    let html = match html.find("</head>") {
        Some(at) => format!("{}{tags}{}", &html[..at], &html[at..]),
        None => html.into_owned(),
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    Response::from_parts(parts, Body::from(html))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tally::instant_runoff;

    fn result(ballots: &[&[&str]]) -> RunoffResult {
        let ballots: Vec<Vec<String>> = ballots
            .iter()
            .map(|b| b.iter().map(|s| s.to_string()).collect())
            .collect();
        let candidates: Vec<&str> = Poll::Classic.colors().map(|s| s.slug).collect();
        instant_runoff(&candidates, &ballots)
    }

    #[test]
    fn the_description_names_the_winner_and_the_field() {
        let r = result(&[&["green", "blue"], &["green"], &["blue", "red"]]);
        let p = preview(Poll::Classic, &r);
        assert!(p.description.starts_with("Green wins"), "{}", p.description);
        assert!(p.description.contains("3 ballots"));
        assert!(p.description.contains("Then Blue"));
    }

    #[test]
    fn the_fingerprint_follows_the_results() {
        let a = preview(Poll::Classic, &result(&[&["green"]]));
        let b = preview(Poll::Classic, &result(&[&["green"], &["blue"], &["blue"]]));
        assert_ne!(a.fingerprint, b.fingerprint);
        assert_eq!(
            a.fingerprint,
            preview(Poll::Classic, &result(&[&["green"]])).fingerprint
        );
    }

    #[test]
    fn tags_are_escaped() {
        assert_eq!(escape(r#"<"a&b">"#), "&lt;&quot;a&amp;b&quot;&gt;");
    }

    #[test]
    fn it_draws_a_png_with_and_without_ballots() {
        for r in [result(&[]), result(&[&["green", "blue", "red"]])] {
            let png = render(Poll::Classic, &r);
            assert_eq!(&png[1..4], b"PNG");
        }
    }
}
