import { test, expect, type Page } from "@playwright/test";

/**
 * メニューと全ゲームの起動スモーク。
 *
 * ratzilla / index.html の入力配線は wasm32 のブラウザ実行でしか壊れが見えないので、
 * キー・マウス・タッチの各経路でメニューと各ゲームを往復する。
 */

// 全角文字の後ろのセルには直前の画面の文字が残ることがあるので、1 文字まで挟める。
const GAMES: [key: string, title: RegExp][] = [
  ["1", /Cookie ?Factory/],
  ["2", /深.?淵.?潜.?行/],
  ["3", /City/],
  ["4", /常.?夜.?灯/],
  ["5", /星.?環/],
  ["6", /玉.?響/],
];

const BACK_BUTTON = /戻.?る/;
const MENU = /Game ?Select/;

// `body` の textContent は index.html の inline script も含むので grid だけを読む。
function gridText(page: Page) {
  return page.evaluate(
    () => document.getElementById("grid")?.textContent ?? "",
  );
}

async function openMenu(page: Page) {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
  await page.goto("/index.html");
  await expect.poll(() => gridText(page)).toMatch(MENU);
  return errors;
}

async function expectGame(page: Page, title: RegExp) {
  await expect.poll(() => gridText(page)).toMatch(title);
  await expect.poll(() => gridText(page)).toMatch(BACK_BUTTON);
  await expect.poll(() => gridText(page)).not.toMatch(MENU);
}

/** 左上の「◀戻る」の画面座標。 */
async function backButtonPoint(page: Page) {
  const row = await page.locator("#grid pre").first().boundingBox();
  if (!row) throw new Error("grid row not found");
  return { x: row.x + 20, y: row.y + row.height / 2 };
}

for (const [key, title] of GAMES) {
  test(`game ${key} opens by key and returns by click`, async ({ page }) => {
    const errors = await openMenu(page);
    await page.keyboard.press(key);
    await expectGame(page, title);

    const { x, y } = await backButtonPoint(page);
    await page.mouse.click(x, y);
    await expect.poll(() => gridText(page)).toMatch(MENU);
    expect(errors).toEqual([]);
  });
}

test("input keeps working after the viewport is resized", async ({ page }) => {
  const errors = await openMenu(page);
  await page.setViewportSize({ width: 900, height: 700 });
  await expect.poll(() => gridText(page)).toMatch(MENU);

  await page.keyboard.press("1");
  await expectGame(page, GAMES[0][1]);

  const { x, y } = await backButtonPoint(page);
  await page.mouse.click(x, y);
  await expect.poll(() => gridText(page)).toMatch(MENU);
  expect(errors).toEqual([]);
});

test.describe("touch", () => {
  test.use({ hasTouch: true });

  test("tapping the back button returns to the menu", async ({ page }) => {
    const errors = await openMenu(page);
    await page.keyboard.press("1");
    await expectGame(page, GAMES[0][1]);

    const { x, y } = await backButtonPoint(page);
    await page.touchscreen.tap(x, y);
    await expect.poll(() => gridText(page)).toMatch(MENU);
    expect(errors).toEqual([]);
  });
});
