// T-C5-26, 28 (Claude C5, #307): the scenes of preview/models.html in Edge, on demand: `node scripts/tests/ui-models.mjs [--only=a-menu,b-first] [--out=folder]`.
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";
import { contrast, readColour } from "./ui-access.mjs";
import { appPolicy, buildPreview, serve } from "./ui-checks.mjs";

const PAGE = "preview/models.html";
const LEAST = 4.5;
const VIEWS = [
  { name: "small-big", w: 720, h: 480, more: "&worst&big", scheme: "light" },
  {
    name: "small-big-dark",
    w: 720,
    h: 480,
    more: "&worst&big",
    scheme: "dark",
  },
  { name: "wide", w: 1000, h: 700, more: "", scheme: "light" },
  { name: "wide-dark", w: 1000, h: 700, more: "", scheme: "dark" },
  { name: "wide-big", w: 1000, h: 700, more: "&big", scheme: "light" },
  { name: "contrast", w: 1000, h: 700, more: "", scheme: "dark", forced: true },
];

export function scenesOf(code) {
  const from = code.indexOf("const SCENES");
  const to = code.indexOf("\n};", from);
  return [...code.slice(from, to).matchAll(/^ {2}"([a-z]-[a-z-]+)": \{/gm)]
    .map(([, name]) => name)
    .filter((name) => !name.startsWith("h-page"));
}

// Runs in the page: what is out of view, scrolls sideways, or can't be reached.
function look({ scene, isSmall }) {
  const wrong = [];
  const say = (el) =>
    (el.getAttribute("aria-label") ?? el.textContent.trim()).slice(0, 40) ||
    el.className;
  const box = (el) => el.getBoundingClientRect();
  const isIn = (r, o) =>
    r.width > 0 &&
    r.height > 0 &&
    r.left >= o.left - 1 &&
    r.top >= o.top - 1 &&
    r.right <= o.right + 1 &&
    r.bottom <= o.bottom + 1;
  const view = { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
  const isHit = (el) => {
    const r = box(el);
    const at = document.elementFromPoint(
      r.left + r.width / 2,
      r.top + r.height / 2,
    );
    return at !== null && (el.contains(at) || at.contains(el));
  };
  const dialog = [...document.querySelectorAll("dialog[open]")].at(-1) ?? null;
  const menu = document.querySelector(".model-menu");
  for (const el of [
    document.documentElement,
    ...document.querySelectorAll(
      ".main, .rows, .composer-bar, .model-menu, .status-line, dialog[open], dialog[open] form, .dream-card",
    ),
  ]) {
    if (el.scrollWidth > el.clientWidth + 1) {
      wrong.push(`${el.className || el.tagName} scrolls sideways`);
    }
  }
  if (dialog === null) {
    const bar = [...document.querySelectorAll(".composer-bar button")].filter(
      (b) => b.closest("[role=menu]") === null,
    );
    const names = bar.map((b) => b.textContent.trim());
    if (!names.some((name) => /^(Send|Stop)$/.test(name)) || bar.length < 3) {
      wrong.push(`the bar holds ${names.join(", ")}`);
    }
    for (const el of [document.querySelector(".composer textarea"), ...bar]) {
      if (!isIn(box(el), view) || !isHit(el)) {
        wrong.push(`${say(el)} is out of view`);
      }
    }
  } else {
    if (!isIn(box(dialog), view)) {
      wrong.push("the card is out of the window");
    }
    for (const el of dialog.querySelectorAll("button, input, [role=link]")) {
      el.scrollIntoView({ block: "nearest" });
      if (!isIn(box(el), view) || !(isHit(el) || el.type === "radio")) {
        wrong.push(`${say(el)} can't be reached in the card`);
      }
    }
  }
  if (menu !== null) {
    const top = box(document.querySelector(".composer-box textarea")).top;
    if (!isIn(box(menu), view) || box(menu).bottom > top + 1) {
      wrong.push("the menu leaves the window or covers the text");
    }
    for (const el of menu.querySelectorAll("button, .menu-note")) {
      el.scrollIntoView({ block: "nearest" });
      if (!isIn(box(el), box(menu))) {
        wrong.push(`${say(el)} can't be scrolled into the menu`);
      }
    }
    for (const el of menu.querySelectorAll('[aria-checked="true"]')) {
      const tick = el.querySelector("svg");
      if (tick === null || box(tick).width < 8) {
        wrong.push(`${say(el)} has no tick to see`);
      }
    }
  }
  const usage = [
    ...document.querySelectorAll(".usage > span:not(.usage-word)"),
  ];
  if (usage.length > 0) {
    const line = box(usage[0].parentElement);
    const shown = usage.filter((el) => box(el).top < line.bottom - 1);
    if (isSmall && shown.length !== 1) {
      wrong.push(`${shown.length} providers on a narrow line`);
    }
    if (!shown.includes(usage[0])) {
      wrong.push("the open chat's provider isn't the one shown");
    }
  }
  if (/^d-(many|notes).*(?<!-open|-run|-long)$/.test(scene)) {
    const rows = box(document.querySelector(".rows"));
    const answer = [...document.querySelectorAll(".answer")].at(-1);
    if (answer === undefined || box(answer).bottom > rows.bottom + 1) {
      wrong.push("the answer isn't in view");
    }
  }
  return wrong;
}

// Runs in the page: each text's colour and the first solid colour behind it; what is off is left out, as WCAG does.
export function inks(
  places = ".model-menu, dialog[open], .dream-card, .row, .composer-bar, .composer-error, .status-line",
) {
  const found = new Map();
  for (const place of document.querySelectorAll(places)) {
    const walk = document.createTreeWalker(place, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const el = walk.currentNode.parentElement;
      const words = walk.currentNode.textContent.trim();
      if (
        words === "" ||
        el.closest(':disabled, [aria-disabled="true"], .sr-only') !== null ||
        !el.checkVisibility()
      ) {
        continue;
      }
      let behind = el;
      while (
        behind.parentElement !== null &&
        /^rgba\(.*, 0\)$|^transparent$/.test(
          getComputedStyle(behind).backgroundColor,
        )
      ) {
        behind = behind.parentElement;
      }
      const ink = getComputedStyle(el).color;
      const ground = getComputedStyle(behind).backgroundColor;
      found.set(`${ink}|${ground}`, { ink, ground, words: words.slice(0, 40) });
    }
  }
  return [...found.values()];
}

export function faint(list) {
  return list.flatMap(({ ink, ground, words }) => {
    const [a, b] = [readColour(ink), readColour(ground)];
    if (a === null || b === null) {
      return [`can't read ${ink} on ${ground}`];
    }
    const ratio = contrast(a, b);
    return ratio < LEAST ? [`"${words}" has contrast ${ratio.toFixed(2)}`] : [];
  });
}

async function check(browser, origin, scene, view, out) {
  const context = await browser.newContext({
    viewport: { width: view.w, height: view.h },
    colorScheme: view.scheme,
    forcedColors: view.forced === true ? "active" : "none",
    reducedMotion: "reduce",
    deviceScaleFactor: 1,
  });
  try {
    const page = await context.newPage();
    const wrong = [];
    page.on("pageerror", (e) => wrong.push(String(e)));
    page.on("console", (m) => {
      if (m.type() === "error") {
        wrong.push(m.text().slice(0, 200));
      }
    });
    await page.goto(`${origin}/${PAGE}?s=${scene}${view.more}`);
    await page.waitForSelector("html[data-ready=yes]", {
      state: "attached",
      timeout: 15_000,
    });
    const menu = page.locator(".model-menu");
    // Without any key the first card stands over the menu, as at a first start; it is put away first.
    if (scene.startsWith("a-") && (await page.locator("dialog").count()) > 0) {
      await page.getByRole("button", { name: "Not now" }).click();
      if ((await menu.count()) === 0) {
        await page.locator(".model-anchor > button").click();
      }
    }
    if (view.forced !== true) {
      wrong.push(...faint(await page.evaluate(inks)));
    }
    if (out !== undefined) {
      await page.screenshot({ path: join(out, `${scene}-${view.name}.png`) });
    }
    if ((await menu.count()) > 0) {
      await page.keyboard.press("End");
      const isLast = await page.evaluate(() => {
        const all = [
          ...document.querySelectorAll(".model-menu button:enabled"),
        ];
        const at = document.activeElement.getBoundingClientRect();
        const menu = document
          .querySelector(".model-menu")
          .getBoundingClientRect();
        return (
          document.activeElement === all.at(-1) &&
          at.top >= menu.top - 1 &&
          at.bottom <= menu.bottom + 1
        );
      });
      if (!isLast) {
        wrong.push("End doesn't bring the last line into view");
      }
    }
    wrong.push(
      ...(await page.evaluate(look, { scene, isSmall: view.w === 720 })),
    );
    return wrong;
  } finally {
    await context.close();
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const { values } = parseArgs({
    options: {
      only: { type: "string", default: "" },
      out: { type: "string" },
    },
  });
  const only = values.only.split(",").filter((name) => name !== "");
  const file = new URL("../../app/preview/models.tsx", import.meta.url);
  const scenes = scenesOf(readFileSync(fileURLToPath(file), "utf8")).filter(
    (name) => only.length === 0 || only.includes(name),
  );
  if (values.out !== undefined) {
    mkdirSync(values.out, { recursive: true });
  }
  const dir = mkdtempSync(join(tmpdir(), "svapna-models-"));
  let server;
  let browser;
  let faults = 0;
  try {
    await buildPreview(dir, PAGE);
    server = await serve(dir, await appPolicy());
    browser = await chromium.launch({
      channel: "msedge",
      ignoreDefaultArgs: ["--hide-scrollbars"],
    });
    const origin = `http://127.0.0.1:${server.address().port}`;
    const looks = scenes.flatMap((scene) => VIEWS.map((view) => [scene, view]));
    const total = looks.length;
    const work = async () => {
      for (let one = looks.shift(); one !== undefined; one = looks.shift()) {
        const [scene, view] = one;
        const wrong = await check(browser, origin, scene, view, values.out);
        if (wrong.length > 0) {
          faults += 1;
          console.log(`FAIL ${scene} ${view.name}: ${wrong.join(" | ")}`);
        }
      }
    };
    await Promise.all(Array.from({ length: 4 }, work));
    console.log(`${total} looks, ${faults} with faults`);
    process.exitCode = total === 0 || faults > 0 ? 1 : 0;
  } finally {
    await browser?.close();
    server?.close();
    rmSync(dir, { recursive: true, force: true });
  }
}
