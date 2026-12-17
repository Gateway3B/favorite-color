import { expect, test } from "@playwright/test";

/**
 * One pass through the whole stack: a first visit gets a guest session with
 * no screen to press, a ballot is cast and comes back after a reload (the
 * cookie), the results count it, and a head-to-head pick lands on the board.
 *
 * Requires a database (`just db-up`). Playwright starts `dx serve` itself
 * unless PLAYWRIGHT_BASE_URL points at a server you already have.
 */

function watchHydration(page) {
  const errors = [];
  page.on("console", (message) => {
    if (message.text().includes("Error deserializing data")) errors.push(message.text());
  });
  return () => expect(errors, "hydration decode errors in the console").toEqual([]);
}

test("a visitor can vote, see the results and judge a pair", async ({ page }) => {
  const expectCleanHydration = watchHydration(page);
  await page.goto("/");

  // --- Ballot ---------------------------------------------------------------
  await page.getByRole("button", { name: "Rank Green" }).click();
  await page.getByRole("button", { name: "Rank Blue" }).click();
  await page.getByRole("button", { name: /^Cast ballot/ }).click();
  await expect(page.getByText("Your ballot is in")).toBeVisible();

  // Remembered by the session cookie across a fresh server render.
  await page.reload();
  await expect(page.getByText("Your ballot is in")).toBeVisible();

  // --- Results --------------------------------------------------------------
  await page.getByRole("button", { name: "See results" }).click();
  await expect(page.getByText("Overall ranking")).toBeVisible();
  await expect(page.getByText("Live", { exact: true })).toBeVisible();

  // --- Head to head ---------------------------------------------------------
  await page.getByRole("button", { name: "Head to Head" }).first().click();
  await page
    .getByRole("button", { name: /^Pick / })
    .first()
    .click();
  await expect(page.getByText(/1 of \d+ pairs judged/)).toBeVisible();

  expectCleanHydration();
});

test("a friend joins a group from its invite link", async ({ browser }) => {
  const alex = await (await browser.newContext()).newPage();
  await alex.goto("/groups");
  await alex.waitForTimeout(2000);
  await alex.getByLabel("Group name").fill("Smoke test club");
  await alex.getByRole("button", { name: "Create group" }).click();
  const code = (await alex.getByText(/code [A-Z0-9]{6}/).innerText()).match(/code (\w{6})/)[1];

  const sam = await (await browser.newContext()).newPage();
  await sam.goto(`/join/${code}`);
  await sam.getByRole("button", { name: "Join Smoke test club" }).click();
  // Joining lands on the ballot.
  await expect(sam).toHaveURL(/\/vote\//);
});

test("links unfurl with the latest results", async ({ request }) => {
  const page = await (await request.get("/share/classic")).text();
  expect(page).toContain('property="og:image"');
  const image = await request.get("/og/classic.png");
  expect(image.headers()["content-type"]).toBe("image/png");
});
