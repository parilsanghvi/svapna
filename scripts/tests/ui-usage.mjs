// T-USE-66, 58 (b6 G, R): the Usage page and the stop line of preview/models.html at their worst, on demand: `node scripts/tests/ui-usage.mjs [--channel=msedge] [--out=folder]`.
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";
import { appPolicy, buildPreview, serve } from "./ui-checks.mjs";
import { faint, inks } from "./ui-models.mjs";

const PAGE = "preview/models.html";
const SIZES = [
  { name: "wide", w: 1100, h: 700, more: "", form: "table" },
  { name: "small-big", w: 720, h: 480, more: "&worst&big", form: "stack" },
  { name: "wide-big", w: 1400, h: 900, more: "&worst&big", form: "stack" },
];
const VIEWS = SIZES.flatMap((size) => [
  { ...size, scheme: "light" },
  { ...size, name: `${size.name}-dark`, scheme: "dark" },
  { ...size, name: `${size.name}-contrast`, scheme: "dark", forced: true },
]);
const PAGES = [
  "h-page",
  "h-page-dream",
  "h-page-worst",
  "h-page-refused",
  "h-page-empty",
  "h-page-records",
  "h-page-file",
];
const STOPS = ["h-stop", "h-stop-solved"];

// Runs in the page: what every scene must hold.
function fits() {
  const wrong = [];
  const box = (el) => el.getBoundingClientRect();
  const say = (el) =>
    (el.getAttribute("aria-label") ?? el.textContent.trim()).slice(0, 40) ||
    el.className;
  const shown = (query) =>
    [...document.querySelectorAll(query)].filter((el) => el.checkVisibility());
  const reach = (el) => {
    el.scrollIntoView({ block: "nearest" });
    const r = box(el);
    const isIn =
      r.width > 0 &&
      r.left >= -1 &&
      r.top >= -1 &&
      r.right <= innerWidth + 1 &&
      r.bottom <= innerHeight + 1;
    const at = document.elementFromPoint(
      r.left + r.width / 2,
      r.top + r.height / 2,
    );
    if (!isIn || at === null || !(el.contains(at) || at.contains(el))) {
      wrong.push(`${say(el)} can't be reached`);
    }
  };
  for (const el of shown(
    "html, .main, .rows, .status-line, .settings-scroll, .settings-inner, .usage-page, .usage-page section, .save-bar",
  )) {
    if (el.scrollWidth > el.clientWidth + 1) {
      wrong.push(`${el.className || el.tagName} scrolls sideways`);
    }
  }
  const inner = document.querySelector(".usage-page .settings-inner");
  for (const el of shown(
    ".usage-table th, .usage-table td, .usage-pairs dt, .usage-pairs dd",
  )) {
    const text = document.createRange();
    text.selectNodeContents(el);
    const lines = new Set([...text.getClientRects()].map((r) => r.top)).size;
    const isNumber = el.matches("td, dd");
    const r = text.getBoundingClientRect();
    if (isNumber && lines !== 1) {
      wrong.push(`${say(el)} stands on ${lines} lines`);
    }
    if (r.right > box(inner).right + 1 || r.left < box(inner).left - 1) {
      wrong.push(`${say(el)} leaves the column`);
    }
  }
  for (const line of shown(".usage-pairs > div")) {
    const [term, number] = [...line.children].map((el) => {
      const text = document.createRange();
      text.selectNodeContents(el);
      return text.getBoundingClientRect();
    });
    if (term.right > number.left && term.bottom > number.top + 1) {
      wrong.push(`${say(line)} overlaps`);
    }
  }
  for (const el of shown(
    ".usage-page button:enabled, .usage-page textarea, .status-line button.usage",
  )) {
    reach(el);
  }
  const page = document.querySelector(".usage-page");
  if (page !== null) {
    const scroll = [".settings-scroll", ".settings-body"]
      .map((name) => box(page.querySelector(name)))
      .find((r) => r.height > 0);
    if (scroll.height < 180) {
      wrong.push(`${Math.round(scroll.height)} px stay for the content`);
    }
    const bar = document.querySelector(".usage-page .save-bar");
    if (bar !== null && box(bar).top < scroll.bottom - 1) {
      wrong.push("the bar covers the content");
    }
    const primary = shown("button.primary").map((el) => el.textContent.trim());
    if (primary.join() !== (bar === null ? "" : "Save limits")) {
      wrong.push(`the primary buttons are: ${primary.join(", ")}`);
    }
  }
  return wrong;
}

// Runs in the page: which form the numbers of each provider take.
const forms = () =>
  [...document.querySelectorAll(".usage-table")].map((table) => {
    const isTable = table.checkVisibility();
    const isStack = table.nextElementSibling.checkVisibility();
    return isTable === isStack ? "both or none" : isTable ? "table" : "stack";
  });

// Runs in the page: what tells the chosen period apart without colour.
const outlines = () =>
  [...document.querySelectorAll(".usage-periods button")].map((el) => {
    const { borderColor, borderStyle, outlineStyle, outlineColor } =
      getComputedStyle(el);
    return {
      isOn: el.getAttribute("aria-pressed") === "true",
      look: `${borderStyle} ${borderColor} ${outlineStyle} ${outlineColor}`,
    };
  });

// Runs in the page: where the focus is, and whether a ring shows there.
const ring = () => {
  const el = document.activeElement;
  const on = (one) => getComputedStyle(one);
  const around = [el, el.parentElement].filter((one) => one !== null);
  return {
    name: el.getAttribute("aria-label") ?? el.textContent.trim(),
    label: el.labels?.[0]?.textContent ?? "",
    hasRing: around.some(
      (one) =>
        (on(one).outlineStyle !== "none" &&
          parseFloat(on(one).outlineWidth) > 0) ||
        on(one).boxShadow !== "none",
    ),
  };
};

// Runs in the page: whether the stop's words are whole and its button stands beside or under them.
function stop(names) {
  const wrong = [];
  const box = (el) => el.getBoundingClientRect();
  const button = [...document.querySelectorAll(".rows button")].find((el) =>
    names.includes(el.textContent.trim()),
  );
  if (button === undefined) {
    return ["the stop has no button"];
  }
  button.scrollIntoView({ block: "nearest" });
  const rows = box(document.querySelector(".rows"));
  if (box(button).bottom > rows.bottom + 1) {
    wrong.push("the stop's button is covered");
  }
  const walk = document.createTreeWalker(
    document.querySelector(".rows"),
    NodeFilter.SHOW_TEXT,
  );
  let words = null;
  while (words === null && walk.nextNode()) {
    if (
      /reached your limit|Stopped at your limit/.test(walk.currentNode.data)
    ) {
      words = walk.currentNode.parentElement;
    }
  }
  if (words === null) {
    return ["the stop has no words"];
  }
  if (
    words.scrollWidth > words.clientWidth + 1 &&
    getComputedStyle(words).display !== "inline"
  ) {
    wrong.push("the stop's words are cut");
  }
  const text = document.createRange();
  text.selectNodeContents(words);
  const [a, b] = [text.getBoundingClientRect(), box(button)];
  if (
    a.left < b.right - 1 &&
    b.left < a.right - 1 &&
    a.top < b.bottom - 1 &&
    b.top < a.bottom - 1 &&
    ![...text.getClientRects()].every(
      (r) =>
        r.right <= b.left + 1 ||
        r.left >= b.right - 1 ||
        r.bottom <= b.top + 1 ||
        r.top >= b.bottom - 1,
    )
  ) {
    wrong.push("the stop's button covers its words");
  }
  return wrong;
}

const drawn = () =>
  new Promise((done) => {
    requestAnimationFrame(() => requestAnimationFrame(() => done()));
  });

async function open(run, scene, view) {
  const context = await run.browser.newContext({
    viewport: { width: view.w, height: view.h },
    colorScheme: view.scheme ?? "light",
    forcedColors: view.forced === true ? "active" : "none",
    reducedMotion: "reduce",
    deviceScaleFactor: 1,
  });
  const page = await context.newPage();
  const wrong = [];
  page.on("pageerror", (e) => wrong.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") {
      wrong.push(m.text().slice(0, 200));
    }
  });
  await page.goto(`${run.origin}/${PAGE}?s=${scene}${view.more ?? ""}`);
  await page.waitForSelector("html[data-ready=yes]", {
    state: "attached",
    timeout: 15_000,
  });
  return { context, page, wrong };
}

async function look(run, scene, view) {
  const { context, page, wrong } = await open(run, scene, view);
  try {
    if (view.forced !== true) {
      const places = ".usage-page, .rows, .status-line";
      wrong.push(...faint(await page.evaluate(inks, places)));
    }
    if (run.out !== undefined) {
      await page.screenshot({
        path: join(run.out, `${scene}-${view.name}.png`),
      });
    }
    if (scene === "h-page-worst") {
      const all = await page.evaluate(forms);
      if (all.length !== 2 || all.some((form) => form !== view.form)) {
        wrong.push(`the forms are ${all.join(", ")}, not ${view.form}`);
      }
    }
    if (view.forced === true && PAGES.includes(scene)) {
      const all = await page.evaluate(outlines);
      const on = all.filter(({ isOn }) => isOn);
      if (
        on.length !== 1 ||
        all.some(({ isOn, look: one }) => !isOn && one === on[0].look)
      ) {
        wrong.push("the chosen period has no outline of its own");
      }
    }
    wrong.push(...(await page.evaluate(fits)));
    if (STOPS.includes(scene)) {
      wrong.push(
        ...(await page.evaluate(stop, ["Change daily limit", "Continue"])),
      );
    }
    for (const fold of await page.getByText("By job", { exact: true }).all()) {
      if (await fold.isVisible()) {
        await fold.click();
      }
    }
    wrong.push(...(await page.evaluate(fits)).map((w) => `opened: ${w}`));
    return wrong;
  } finally {
    await context.close();
  }
}

// The window one pixel at a time: each provider's form changes once each way, at the same width.
async function change(run, scene) {
  const { context, page, wrong } = await open(run, scene, { w: 1400, h: 700 });
  try {
    const at = async (w) => {
      await page.setViewportSize({ width: w, height: 700 });
      await page.evaluate(drawn);
      return page.evaluate(forms);
    };
    const count = (await at(1400)).length;
    for (let i = 0; i < count; i += 1) {
      let [low, high] = [480, 1400];
      if ((await at(low))[i] !== "stack" || (await at(high))[i] !== "table") {
        wrong.push(`table ${i} has one form from ${low} to ${high}`);
        continue;
      }
      while (high - low > 1) {
        const middle = Math.floor((low + high) / 2);
        if ((await at(middle))[i] === "stack") {
          low = middle;
        } else {
          high = middle;
        }
      }
      const widths = Array.from({ length: 61 }, (_, n) => high + 30 - n);
      const turns = [];
      for (const way of [widths, [...widths].reverse()]) {
        const seen = [];
        for (const w of way) {
          seen.push({ w, form: (await at(w))[i] });
        }
        turns.push(
          seen
            .filter(({ form }, n) => n > 0 && form !== seen[n - 1].form)
            .map(({ w, form }) => (form === "stack" ? w + 1 : w)),
        );
      }
      if (turns.some((all) => all.length !== 1 || all[0] !== high)) {
        wrong.push(`table ${i} turns at ${JSON.stringify(turns)}`);
      }
    }
    return wrong;
  } finally {
    await context.close();
  }
}

// By keyboard alone: back to the chat, from the status line to the page, a period, "By job", a field, Save, and back.
async function keyboard(run) {
  const { context, page, wrong } = await open(run, "h-page", {
    w: 720,
    h: 480,
    more: "&big",
  });
  const tabTo = async (name) => {
    for (let i = 0; i < 60; i += 1) {
      await page.keyboard.press("Tab");
      const at = await page.evaluate(ring);
      if ([at.name, at.label].some((one) => one.startsWith(name))) {
        if (!at.hasRing) {
          wrong.push(`${name} has no ring`);
        }
        return;
      }
    }
    throw new Error(`Tab doesn't reach ${name}`);
  };
  try {
    await page.keyboard.press("Escape");
    await page.locator(".usage-page").waitFor({
      state: "detached",
      timeout: 5_000,
    });
    await tabTo("Usage");
    await page.keyboard.press("Enter");
    await page.locator(".usage-page").waitFor({ timeout: 5_000 });
    await tabTo("Yesterday");
    await page.keyboard.press("Enter");
    await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Enter");
    await tabTo("By job");
    await page.keyboard.press("Enter");
    if ((await page.locator(".usage-job:visible").count()) === 0) {
      wrong.push('"By job" doesn\'t open with Enter');
    }
    await tabTo("Calls");
    await page.keyboard.press("Control+A");
    await page.keyboard.type("600");
    await tabTo("Save limits");
    await tabTo("Discard changes");
    await page.keyboard.press("Enter");
    await tabTo("Back");
    await page.keyboard.press("Enter");
    await page.locator(".usage-page").waitFor({
      state: "detached",
      timeout: 5_000,
    });
    return wrong;
  } catch (e) {
    return [...wrong, String(e).split("\n")[0]];
  } finally {
    await context.close();
  }
}

const { values } = parseArgs({
  options: {
    channel: { type: "string", default: "msedge" },
    out: { type: "string" },
  },
});
if (values.out !== undefined) {
  mkdirSync(values.out, { recursive: true });
}
const dir = mkdtempSync(join(tmpdir(), "svapna-usage-"));
let server;
let browser;
let faults = 0;
try {
  await buildPreview(dir, PAGE);
  server = await serve(dir, await appPolicy());
  browser = await chromium.launch({
    channel: values.channel,
    ignoreDefaultArgs: ["--hide-scrollbars"],
  });
  const origin = `http://127.0.0.1:${server.address().port}`;
  const run = { browser, origin, out: values.out };
  const jobs = [
    ...[...PAGES, ...STOPS].flatMap((scene) =>
      VIEWS.map((view) => [
        `${scene} ${view.name}`,
        () => look(run, scene, view),
      ]),
    ),
    ["h-page by one pixel", () => change(run, "h-page")],
    ["h-page-worst by one pixel", () => change(run, "h-page-worst")],
    ["by keyboard", () => keyboard(run)],
  ];
  const total = jobs.length;
  const work = async () => {
    for (let job = jobs.shift(); job !== undefined; job = jobs.shift()) {
      const [name, does] = job;
      const wrong = [...new Set(await does())];
      if (wrong.length > 0) {
        faults += 1;
        console.log(`FAIL ${name}: ${wrong.join(" | ")}`);
      }
    }
  };
  await Promise.all(Array.from({ length: 4 }, work));
  console.log(`${total} looks, ${faults} with faults`);
  process.exitCode = faults > 0 ? 1 : 0;
} finally {
  await browser?.close();
  server?.close();
  rmSync(dir, { recursive: true, force: true });
}
