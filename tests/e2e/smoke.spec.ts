import { test, expect, type Page } from "@playwright/test";

/**
 * メニューと全ゲームの起動スモーク。
 *
 * ratzilla / index.html の入力配線と DOM 描画は wasm32 のブラウザ実行でしか
 * 壊れが見えないので、キー・マウス・タッチの各経路でメニューと各ゲームを往復する。
 */

// 左上の題名は戻るボタンが上書きするので、その外に出る各ゲーム固有の文字列で照合する。
const GAMES: [key: string, marker: RegExp][] = [
  ["1", /CLICK!/],
  ["2", /ボスまで/],
  ["3", /City/],
  ["4", /常夜灯/],
  ["5", /外縁の砂/],
  ["6", /台を選ぶ/],
];

const BACK_BUTTON = /戻る/;
const MENU = /Game Select/;

// `body` の textContent は index.html の inline script も含むので grid だけを読む。
function gridText(page: Page) {
  return page.evaluate(
    () => document.getElementById("grid")?.textContent ?? "",
  );
}

// 行ごとの表示幅 (ch の合計) の種類。全角文字の描画が崩れると行によって不足する。
function rowWidths(page: Page) {
  return page.evaluate(() => {
    const rows = Array.from(document.querySelectorAll("#grid pre"));
    const widths = rows.map((row) =>
      Array.from(row.children).reduce(
        (sum, cell) => sum + parseInt((cell as HTMLElement).style.width, 10),
        0,
      ),
    );
    return Array.from(new Set(widths));
  });
}

// 起動直後とリサイズ後は index.html が grid を作り直すので、落ち着くまで待つ。
// 作り直しの最中に入力すると ratzilla 0.3.0 が旧サイズの差分を新しい grid に書く。
async function waitForStableGrid(page: Page) {
  let last = "";
  let since = 0;
  await expect
    .poll(
      async () => {
        const shape = await page.evaluate(() => {
          const rows = document.querySelectorAll("#grid pre").length;
          const cells = document.querySelectorAll("#grid pre > *").length;
          return `${rows}x${cells}`;
        });
        if (shape !== last) {
          last = shape;
          since = Date.now();
        }
        return Date.now() - since;
      },
      { intervals: [100], timeout: 10_000 },
    )
    .toBeGreaterThan(600);
}

async function openMenu(page: Page) {
  const errors: string[] = [];
  page.on("console", (msg) => {
    const text = msg.text();
    if (msg.type() === "error" && /panicked|\[metropolis_worker\]/.test(text)) {
      errors.push(text);
    }
  });
  page.on("pageerror", (err) => {
    // Metropolis を抜けた後に届く worker の応答は、解放済みの Closure を呼ぶ。
    if (err.message.includes("after being dropped")) return;
    errors.push(`pageerror: ${err.message}`);
  });
  // 外部 CDN のフォントに成否を左右させない。
  await page.route("https://cdnjs.cloudflare.com/**", (route) =>
    route.fulfill({ status: 200, contentType: "text/css", body: "" }),
  );
  await page.goto("/index.html");
  await expect.poll(() => gridText(page)).toMatch(MENU);
  await waitForStableGrid(page);
  return errors;
}

async function expectGame(page: Page, marker: RegExp) {
  // メニューにもゲーム名があるので、先に画面が切り替わったことを待つ。
  await expect.poll(() => gridText(page)).not.toMatch(MENU);
  await expect.poll(() => gridText(page)).toMatch(marker);
  await expect.poll(() => gridText(page)).toMatch(BACK_BUTTON);
  await expect.poll(() => rowWidths(page)).toHaveLength(1);
}

async function expectMenu(page: Page) {
  await expect.poll(() => gridText(page)).toMatch(MENU);
  await expect.poll(() => rowWidths(page)).toHaveLength(1);
}

/** 左上の「◀戻る」の画面座標。 */
async function backButtonPoint(page: Page) {
  const row = await page.locator("#grid pre").first().boundingBox();
  if (!row) throw new Error("grid row not found");
  return { x: row.x + 20, y: row.y + row.height / 2 };
}

for (const [key, marker] of GAMES) {
  test(`game ${key} opens by key and returns by click`, async ({ page }) => {
    const errors = await openMenu(page);
    await page.keyboard.press(key);
    await expectGame(page, marker);

    const { x, y } = await backButtonPoint(page);
    await page.mouse.click(x, y);
    await expectMenu(page);
    expect(errors).toEqual([]);
  });
}

test("input keeps working after the viewport is resized", async ({ page }) => {
  const errors = await openMenu(page);
  await page.setViewportSize({ width: 900, height: 700 });
  await waitForStableGrid(page);

  await page.keyboard.press("1");
  await expectGame(page, GAMES[0][1]);

  const { x, y } = await backButtonPoint(page);
  await page.mouse.click(x, y);
  await expectMenu(page);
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
    await expectMenu(page);
    expect(errors).toEqual([]);
  });
});
