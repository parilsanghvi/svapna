// UI-4 SP (#252): how fast the page answers, on demand on Paril's PC: typing while an answer streams, clicks, and opening a long chat; fails when a limit is missed.
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright-core";
import { appPolicy, buildPreview, serve } from "./ui-checks.mjs";

const EACH = 100;
const OPENS = 5;
const PIECES = 50;
export const LIMITS = {
  typing: { ms: 50, of: "95th percentile", what: "a typed character" },
  toolLine: { ms: 100, of: "95th percentile", what: "opening a tool line" },
  section: { ms: 100, of: "95th percentile", what: "opening a review section" },
  shortChat: {
    ms: 100,
    of: "95th percentile",
    what: "going to a 10-turn chat",
  },
  longChat: { ms: 1000, of: "median", what: "opening a 200-turn chat" },
};

export function percentile(times, share) {
  const sorted = [...times].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil(sorted.length * share) - 1)];
}

// Runs in the page: the time from the next event of a kind until its result is on the page and painted.
function installClock() {
  window.nextTime = (kind, result) => {
    window.timed = new Promise((done) => {
      const onEvent = (e) => {
        const from = e.timeStamp;
        const look = () => {
          if (!result()) {
            requestAnimationFrame(look);
            return;
          }
          const { port1, port2 } = new MessageChannel();
          port1.onmessage = () => done(performance.now() - from);
          port2.postMessage(null);
        };
        requestAnimationFrame(look);
      };
      window.addEventListener(kind, onEvent, { capture: true, once: true });
    });
  };
  const seen = (el) => {
    const box = document.querySelector(".rows")?.getBoundingClientRect();
    const r = el?.getBoundingClientRect();
    return box && r && r.height > 0 && r.bottom > box.top && r.top < box.bottom;
  };
  window.results = {
    typed: (length) => () =>
      document.querySelector(".composer textarea").value.length === length,
    chatShown: (chatId) => () =>
      [...document.querySelectorAll(".rows p")].some(
        (p) => p.textContent === `The end of ${chatId}.` && seen(p),
      ),
    opened: () => () =>
      window.aimed.getAttribute("aria-expanded") === "true" &&
      seen(window.aimed.parentElement.nextElementSibling ?? window.aimed),
  };
}

const settled = (page) =>
  page.evaluate(
    () =>
      new Promise((done) =>
        requestAnimationFrame(() => requestAnimationFrame(done)),
      ),
  );
const time = (page) => page.evaluate(() => window.timed);

async function open(browser, origin) {
  const page = await browser.newPage({
    viewport: { width: 1440, height: 900 },
  });
  await page.addInitScript(installClock);
  await page.goto(`${origin}/preview/speed.html`);
  await page.locator(".chat-row").first().waitFor();
  await settled(page);
  return page;
}

// The long chat is the first row, then the short ones in order.
async function goTo(page, chatId, at) {
  const button = page.locator(".chat-row").nth(at);
  await button.scrollIntoViewIfNeeded();
  await settled(page);
  await page.evaluate(
    (id) => window.nextTime("click", window.results.chatShown(id)),
    chatId,
  );
  await button.click();
  return time(page);
}

async function unfold(page, button) {
  await button.scrollIntoViewIfNeeded();
  await settled(page);
  await button.evaluate((el) => {
    window.aimed = el;
    window.nextTime("click", window.results.opened());
  });
  await button.click();
  return time(page);
}

export async function measure({ browser, origin, each = EACH, opens = OPENS }) {
  const times = Object.fromEntries(Object.keys(LIMITS).map((k) => [k, []]));
  for (let i = 0; i < opens; i += 1) {
    const page = await open(browser, origin);
    times.longChat.push(await goTo(page, "long", 0));
    if (i === opens - 1) {
      await page.locator(".composer textarea").click();
      await page.evaluate((n) => window.startStream(n), PIECES);
      for (let key = 1; key <= each; key += 1) {
        await page.evaluate(
          (n) => window.nextTime("keydown", window.results.typed(n)),
          key,
        );
        await page.keyboard.press("a");
        times.typing.push(await time(page));
      }
      await page.evaluate(() => window.stopStream());
    }
    await page.close();
  }
  const page = await open(browser, origin);
  for (let i = 0; i < each; i += 1) {
    times.shortChat.push(await goTo(page, `s${i}`, i + 1));
    times.section.push(
      await unfold(page, page.locator(".review-section button").first()),
    );
    times.toolLine.push(
      await unfold(
        page,
        page.locator(".rows .fold", { hasText: "Read" }).last(),
      ),
    );
  }
  await page.close();
  return times;
}

export function verdict(times) {
  return Object.entries(LIMITS).map(([kind, { ms, of, what }]) => {
    const got = percentile(times[kind], of === "median" ? 0.5 : 0.95);
    const most = Math.max(...times[kind]);
    return { kind, what, of, limit: ms, got, most, ok: got <= ms };
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const dir = await mkdtemp(join(tmpdir(), "svapna-speed-"));
  let server;
  let browser;
  try {
    await buildPreview(dir, "preview/speed.html", "production");
    server = await serve(dir, await appPolicy());
    browser = await chromium.launch({ channel: "msedge" });
    const results = verdict(
      await measure({
        browser,
        origin: `http://127.0.0.1:${server.address().port}`,
      }),
    );
    for (const { what, of, limit, got, most, ok } of results) {
      console.log(
        `${ok ? "ok  " : "SLOW"} ${what}: ${got.toFixed(0)} ms (${of}, limit ${limit} ms, slowest ${most.toFixed(0)} ms)`,
      );
    }
    process.exitCode = results.every((r) => r.ok) ? 0 : 1;
  } finally {
    await browser?.close();
    server?.close();
    await rm(dir, { recursive: true, force: true });
  }
}
