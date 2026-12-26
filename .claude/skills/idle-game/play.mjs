// 別のエージェントに試作を遊ばせるための道具。スマホの縦画面で開き、HTTP で押す・なぞる・画面を見る。
//   trunk build && python3 -m http.server -d dist 8181 &
//   node .claude/skills/idle-game/play.mjs http://127.0.0.1:8181/ [ポート]
//   1枚で完結する HTML なら、ファイルのパスをそのまま渡せる（dist/index.html は真っ白になるので URL で開く）
//   初回だけ: pnpm install && pnpm e2e:install（手元の Chrome を使うなら CHROME_PATH=<実行ファイル>）
//   /shot                           画面の写真を撮り、保存先を返す
//   /tap?x=195&y=600&n=5&gap=120    n 回押す
//   /drag?x=40&y=600&x2=350&y2=600  なぞる
//   /wait?s=5                       待つ
// どの返事にも、開いてからの秒数と、ページで起きたエラーが付く。
import { chromium } from "@playwright/test";
import http from "node:http";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const [target, port = "9100"] = process.argv.slice(2);
if (!target) throw new Error("試作の URL か HTML ファイルを渡してください");
const url = /^https?:/.test(target) ? target : pathToFileURL(resolve(target)).href;
const shots = mkdtempSync(join(tmpdir(), "idle-play-"));
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH,
  args: process.getuid?.() === 0 ? ["--no-sandbox"] : [],
});
const page = await browser.newPage({ viewport: { width: 390, height: 844 }, hasTouch: true });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(url);
const opened = Date.now();

const actions = {
  "/shot": async () => {
    const path = join(shots, `${Date.now()}.png`);
    await page.screenshot({ path });
    return path;
  },
  "/tap": async (n) => {
    for (let i = 0; i < (n("n") || 1); i++) {
      await page.touchscreen.tap(n("x"), n("y"));
      await page.waitForTimeout(n("gap") || 120);
    }
    return "ok";
  },
  "/drag": async (n) => {
    await page.mouse.move(n("x"), n("y"));
    await page.mouse.down();
    await page.mouse.move(n("x2"), n("y2"), { steps: 8 });
    await page.mouse.up();
    return "ok";
  },
  "/wait": async (n) => {
    await page.waitForTimeout(n("s") * 1000);
    return "ok";
  },
};

http
  .createServer(async (req, res) => {
    const { pathname, searchParams } = new URL(req.url, "http://localhost");
    const action = actions[pathname];
    let body = `使えるのは ${Object.keys(actions).join(" ")}`;
    if (action) {
      body = await action((k) => Number(searchParams.get(k))).catch((e) => `失敗: ${e}`);
    }
    const seconds = Math.round((Date.now() - opened) / 1000);
    res.end(`${body}\n${seconds}秒 エラー=${JSON.stringify(errors.slice(-3))}\n`);
  })
  .listen(Number(port), "127.0.0.1", () => console.log(`ready http://127.0.0.1:${port}`));
