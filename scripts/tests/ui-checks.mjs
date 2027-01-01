// UI-4 BC (#101): opens every state of the preview page in Edge and fails on a page error, a layout fault, a chance movement or an accessibility fault (AC, #251); `node scripts/tests/ui-checks.mjs [--only a,b] [--out folder]`.
import {
  appendFileSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
} from "node:fs";
import { readdir, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { extname, join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { chromium } from "playwright-core";
import {
  axeLook,
  axeSource,
  colourFaults,
  colourList,
  exceptionFaults,
  exceptionList,
  LEFT_OUT,
} from "./ui-access.mjs";
import { installWalk, keyboardFaults } from "./ui-keyboard.mjs";
import {
  firstFrame,
  folderStays,
  foldStays,
  installSeen,
  movesOf,
  nothingMoves,
  oneColumn,
  watchMoves,
} from "./ui-parts.mjs";

const APP = resolve(import.meta.dirname, "../../app");
const TYPES = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
};

// BC4: width, height and text size; one page is resized through each list, and loaded afresh for the next, across UI-3 NL1's limit.
const LOADS = [
  {
    narrow: false,
    looks: [
      [1000, 700, 1],
      [1440, 900, 1],
      [2560, 1440, 1],
      [2560, 1440, 2],
    ],
  },
  {
    narrow: true,
    looks: [
      [720, 480, 1],
      [720, 480, 2],
      [1000, 700, 2],
    ],
  },
];
// AC3: the same sizes for the Tab key, on loads of their own; the theme can only change the ring.
const WALKS = [
  {
    narrow: false,
    looks: [
      [1000, 700, "light"],
      [1440, 900, "dark"],
      [2560, 1440, "light"],
    ],
  },
  { narrow: true, looks: [[720, 480, "light"]] },
];
const COLUMNS = [
  {
    column: ".rows-inner",
    parts: [".chat-header-inner", ".composer-box"],
    bar: ".rows",
  },
  {
    column: ".settings-inner",
    parts: [
      ".page-strip .settings-head-inner",
      ".settings-head .settings-head-inner",
      ".save-bar-inner",
    ],
    bar: ".settings-body",
  },
];

// BC8, UI-3 IC4: these run with motion on, one at a time; the first proves that a movement would be seen.
const MOTION = {
  "motion-is-seen": async (page) => {
    await watchMoves(page);
    const state = await page.evaluate(() => document.visibilityState);
    return [
      ...(state === "visible" ? [] : [`the page is ${state}`]),
      ...(await movesOf(page, "opening the mode menu", 1, () =>
        page.locator(".composer button.mode").click(),
      )),
    ];
  },
  "motion-first-frame": firstFrame,
  "motion-nothing-moves": nothingMoves,
  "motion-fold-stays": foldStays("end", "mouse"),
  "motion-folder-stays": folderStays,
};

// The app's own content policy, so a page that breaks it fails here too.
export async function appPolicy() {
  const conf = JSON.parse(
    await readFile(join(APP, "src-tauri/tauri.conf.json"), "utf8"),
  );
  return Object.entries(conf.app.security.csp)
    .map(([rule, value]) => `${rule} ${value}`)
    .join("; ");
}

// BC4: what reads the theme anywhere but tokens.css; with one, a page switched to dark could differ from one opened in dark.
export async function themeReaders(app = APP) {
  const readers = [];
  for (const folder of ["src", "preview"]) {
    const files = await readdir(join(app, folder), { recursive: true });
    for (const file of files) {
      const path = `${folder}/${file.replaceAll("\\", "/")}`;
      if (
        /\.(tsx?|css|html)$/.test(path) &&
        !path.startsWith("src/tests/") &&
        path !== "src/tokens.css" &&
        /prefers-color-scheme|color-?scheme/i.test(
          await readFile(join(app, path), "utf8"),
        )
      ) {
        readers.push(path);
      }
    }
  }
  return readers;
}

// React's development build, since its warnings are console errors; the speed check (UI-4 SP) takes the release build.
export async function buildPreview(
  outDir,
  page = "preview/index.html",
  mode = "development",
) {
  process.env.NODE_ENV = mode;
  const vite = createRequire(join(APP, "package.json")).resolve("vite");
  const { build } = await import(pathToFileURL(vite).href);
  await build({
    root: APP,
    mode,
    logLevel: "warn",
    build: {
      outDir,
      emptyOutDir: true,
      minify: mode === "production",
      modulePreload: false,
      rollupOptions: { input: join(APP, page) },
    },
  });
}

export async function serve(dir, policy) {
  const root = resolve(dir) + sep;
  const server = createServer(async (req, res) => {
    try {
      const { pathname } = new URL(req.url, "http://127.0.0.1");
      if (pathname === "/favicon.ico") {
        res.writeHead(204).end();
        return;
      }
      const file = resolve(join(root, decodeURIComponent(pathname)));
      if (!file.startsWith(root)) {
        throw new Error("outside the folder");
      }
      const body = await readFile(file);
      res.writeHead(200, {
        "content-type": TYPES[extname(file)] ?? "application/octet-stream",
        "content-security-policy": policy,
        "cache-control": "max-age=3600",
      });
      res.end(body);
    } catch {
      res.writeHead(404).end();
    }
  });
  await new Promise((done) => {
    server.listen(0, "127.0.0.1", done);
  });
  return server;
}

const drawn = (page) =>
  page.evaluate(
    () =>
      new Promise((done) => {
        requestAnimationFrame(() => requestAnimationFrame(done));
      }),
  );

const SCROLLED = [".rows", ".settings-body", ".settings-scroll"];
const SCROLLERS = [...SCROLLED, ".sidebar ul", '[role="dialog"]'];

// The rules of one look: BC3, BC4 and BC8; `controls` says of each named one where it is and why it isn't seen.
function look({ names, narrow, columns, scrolled }) {
  const wrong = window.fits();
  const controls = {};
  const shown = document.querySelector(".sidebar") !== null;
  if (shown === narrow) {
    wrong.push(`the sidebar is ${shown ? "shown" : "hidden"} at this size`);
  }
  for (const what of window.moved.splice(0)) {
    wrong.push(`moves under reduced motion: ${what}`);
  }
  const line = document.querySelector(".statusbar")?.getBoundingClientRect();
  if (line && (line.left !== 0 || line.right !== window.innerWidth)) {
    wrong.push(`status line ${line.left} to ${line.right}`);
  }
  // An open dialog can cover a control of the same name behind it.
  const front = document.querySelector('[role="dialog"]') ?? document;
  for (const name of names) {
    const [el, ...more] = window.allNamed(name, front);
    const unseen =
      more.length > 0
        ? [`${name}: ${more.length + 1} controls have this name`]
        : window.seen(el, name);
    const inside = scrolled.some((s) => {
      const box = el?.closest(s);
      return (
        box &&
        box.scrollHeight > box.clientHeight &&
        /auto|scroll/.test(getComputedStyle(box).overflowY)
      );
    })
      ? "scrolls"
      : "fixed";
    controls[name] = { place: el ? inside : "absent", unseen };
  }
  for (const { column, parts, bar } of columns) {
    if (document.querySelector(column) !== null) {
      const there = parts.filter(
        (p) => document.querySelector(p)?.getClientRects().length > 0,
      );
      const low = bar === ".settings-body" && window.settingsView();
      const scroller = low && low.matches(".settings-scroll");
      const at = scroller ? ".settings-scroll" : bar;
      wrong.push(...window.oneColumn({ column, parts: there, bar: at }));
    }
  }
  return { wrong, controls };
}

// BC4: a control that scrolls must be seen from one end, any other from both.
function unseenOf(top, end) {
  return Object.keys(top).flatMap((name) => {
    const ends = [top[name], end[name]];
    const fixed = ends.some((e) => e.place === "fixed");
    const enough = !fixed && ends.some((e) => e.unseen.length === 0);
    return enough
      ? []
      : ends.flatMap((e, i) =>
          e.unseen.map((why) => `${why} (${i === 0 ? "top" : "end"})`),
        );
  });
}

// Notes every animation once, also one that ends between two looks.
function noteMoves() {
  window.moved = [];
  const seen = new WeakSet();
  const note = () => {
    for (const a of document.getAnimations()) {
      if (!seen.has(a)) {
        seen.add(a);
        const el = a.effect?.target;
        window.moved.push(el?.className || el?.tagName);
      }
    }
  };
  const frame = () => {
    note();
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  for (const event of ["animationstart", "transitionrun"]) {
    document.addEventListener(event, note, true);
  }
}

// One worker's browser profile: kept between loads, so that the page's script is parsed once; `wrong` is the list of the load now running.
async function openWorker({ browser, origin }) {
  const context = await browser.newContext({
    deviceScaleFactor: 1,
    locale: "en-GB",
    timezoneId: "UTC",
    serviceWorkers: "block",
  });
  const worker = { context, wrong: [] };
  await context.route(
    (url) => url.origin !== origin,
    (route) => {
      worker.wrong.push(`asked for ${route.request().url()}`);
      return route.abort();
    },
  );
  await context.routeWebSocket(/.*/, (socket) => {
    worker.wrong.push(`opened a socket to ${socket.url()}`);
    return socket.close();
  });
  await context.addInitScript(() => localStorage.clear());
  await context.addInitScript(installSeen);
  await context.addInitScript(installWalk);
  await context.addInitScript(noteMoves);
  await context.addInitScript(`window.oneColumn = ${oneColumn};`);
  // The fixed date brings its own timers; the page keeps the browser's real frames.
  await context.addInitScript(() => {
    window.browserFrames = [requestAnimationFrame, cancelAnimationFrame];
  });
  await context.clock.setFixedTime("2026-12-10T12:30:00Z");
  await context.addInitScript(() => {
    [window.requestAnimationFrame, window.cancelAnimationFrame] =
      window.browserFrames;
  });
  return worker;
}

// Opens one state on a page of its own and hands back what went wrong, page errors and refused requests included.
async function visit(run, worker, state, size, motion, steps, name) {
  const wrong = [];
  const now = { look: "", shot: false };
  worker.wrong = wrong;
  let page;
  try {
    page = await worker.context.newPage();
    await page.setViewportSize({ width: size[0], height: size[1] });
    await page.emulateMedia({
      colorScheme: "light",
      reducedMotion: motion ? "no-preference" : "reduce",
    });
    page.on("console", (m) => {
      if (m.type() === "error") {
        wrong.push(`${now.look}console error: ${m.text().split("\n")[0]}`);
      }
    });
    page.on("pageerror", (e) =>
      wrong.push(`${now.look}page error: ${e.message}`),
    );
    await page.goto(`${run.origin}/preview/index.html?s=${state}`);
    const ready = await page
      .waitForSelector("html[data-ready]", {
        state: "attached",
        timeout: run.readyMs,
      })
      .catch(() => null);
    if (ready === null) {
      run.unread.add(state);
      wrong.push(`not ready within ${run.readyMs / 1000} s`);
    } else {
      await steps(page, wrong, now);
    }
  } catch (e) {
    run.unread.add(state);
    wrong.push(`stopped: ${String(e.message ?? e).split("\n")[0]}`);
  } finally {
    if (page && wrong.length > 0 && !now.shot) {
      const path = join(run.out, `${name}-FAILED.png`);
      await page.screenshot({ path, timeout: 5000 }).catch(() => undefined);
    }
    await page?.close().catch(() => undefined);
  }
  return wrong;
}

// AC4: a fault of an AC rule, unless the state has an exception for that rule.
function access(run, state, wrong, look, { rule, what }) {
  const excused = run.exceptions.find(
    (e) => e.state === state && e.rule === rule,
  );
  if (excused !== undefined) {
    run.excused.set(excused, [...(run.excused.get(excused) ?? []), what]);
    return false;
  }
  wrong.push({ rule, text: `${look}${rule}: ${what}` });
  return true;
}

// AC2 for what the page shows now, a tall look for the contrast alone; says whether anything was wrong.
async function rules(run, state, page, wrong, look, tall) {
  const { faults, unsure } = await axeLook(page, tall);
  for (const { rule, what, hidden } of unsure) {
    if (tall || !hidden) {
      const key = `${state}, ${rule}`;
      run.unsure.set(key, (run.unsure.get(key) ?? new Set()).add(what));
    }
  }
  return (
    faults.filter((fault) => access(run, state, wrong, look, fault)).length > 0
  );
}

// AC2: one more look as tall as all that scrolls, since axe-core can't judge the contrast of a text out of view.
async function tallLook(run, state, page, wrong, now, width) {
  const height = await page.evaluate((scrolled) => {
    const more = [...document.querySelectorAll(scrolled.join(","))].map(
      (el) => el.scrollHeight - el.clientHeight,
    );
    return Math.min(window.innerHeight + Math.max(0, ...more), 16_000);
  }, SCROLLERS);
  await page.setViewportSize({ width, height });
  for (const scheme of ["light", "dark"]) {
    now.look = `${width} wide, all of it, ${scheme}, `;
    await page.emulateMedia({ colorScheme: scheme });
    await drawn(page);
    await rules(run, state, page, wrong, now.look, true);
  }
}

const throughStops = (run, state, walk) => async (page, wrong, now) => {
  for (const [i, [width, height, scheme]] of walk.looks.entries()) {
    now.look = `${width}x${height} ${scheme}, `;
    await page.setViewportSize({ width, height });
    await page.emulateMedia({ colorScheme: scheme });
    await drawn(page);
    const last = i === walk.looks.length - 1;
    const { faults, cut } = await keyboardFaults(page, {
      narrow: walk.narrow,
      last,
    });
    if (cut !== null) {
      run.cut.set(state, cut);
    }
    for (const fault of faults) {
      access(run, state, wrong, now.look, fault);
    }
  }
};

// Light and dark share a page, since the theme is CSS alone (themeReaders).
const throughLooks = (run, state, load) => async (page, wrong, now) => {
  const { show, wide = [], fill } = run.states[state];
  if (fill !== undefined) {
    const field = page.getByLabel(fill, { exact: true });
    await field.fill("changed", { timeout: run.readyMs }).catch(() => {
      throw new Error(`no field ${fill} to fill`);
    });
  }
  const base = await page.evaluate(() =>
    parseFloat(getComputedStyle(document.documentElement).fontSize),
  );
  await page.evaluate(run.axe);
  const names = {
    names: load.narrow ? show : [...show, ...wide],
    narrow: load.narrow,
  };
  for (const [width, height, times] of load.looks) {
    const size = `${width}x${height}${times === 1 ? "" : " doubled"}`;
    await page.setViewportSize({ width, height });
    let before;
    for (const [scheme, top, second] of [
      ["light", 0, false],
      ["light", 1e7, true],
      ["dark", 1e7, false],
      ["dark", 0, true],
    ]) {
      now.look = `${size} ${scheme}, `;
      await page.emulateMedia({ colorScheme: scheme });
      await page.evaluate(
        ([px, to, scrolled]) => {
          document.documentElement.style.fontSize = `${px}px`;
          for (const s of scrolled) {
            document.querySelector(s)?.scrollTo(0, to);
          }
        },
        [base * times, top, SCROLLED],
      );
      await drawn(page);
      const { wrong: found, controls } = await page.evaluate(look, {
        ...names,
        columns: COLUMNS,
        scrolled: SCROLLED,
      });
      if (second) {
        const ends = top > 0 ? [before, controls] : [controls, before];
        found.push(...unseenOf(...ends));
      }
      before = controls;
      const unseen = Object.values(controls).some(
        (at) => at.place === "fixed" && at.unseen.length > 0,
      );
      const broken =
        times === 1 &&
        scheme === "light" &&
        top === 0 &&
        (await rules(run, state, page, wrong, now.look, false));
      const failed = found.length > 0 || unseen || broken;
      if (failed || (top > 0 && !load.narrow && width === 1000)) {
        const end = top > 0 ? "end" : "top";
        const name = failed ? `-${size.replace(" ", "-")}-${end}-FAILED` : "";
        now.shot ||= failed;
        await page.screenshot({
          path: join(run.out, `${state}-${scheme}${name}.png`),
        });
      }
      wrong.push(...found.map((f) => now.look + f));
    }
  }
  await page.evaluate((px) => {
    document.documentElement.style.fontSize = `${px}px`;
  }, base);
  await tallLook(run, state, page, wrong, now, load.looks[0][0]);
};

// Every page load of one state, as functions still to call; a motion check has one.
function loadsOf(run, state) {
  const motion = run.motion[state];
  if (motion !== undefined) {
    return [
      (worker) =>
        visit(
          run,
          worker,
          "table",
          [1440, 900],
          true,
          async (page, wrong) => {
            wrong.push(...(await motion(page)));
          },
          state,
        ),
    ];
  }
  const walks = (run.states[state]?.dragged === true ? [] : WALKS).map(
    (walk) => (worker) =>
      visit(
        run,
        worker,
        state,
        walk.looks[0],
        false,
        throughStops(run, state, walk),
        `${state}-tab-${walk.narrow ? "narrow" : "wide"}`,
      ),
  );
  const looks = LOADS.map(
    (load) => (worker) =>
      visit(
        run,
        worker,
        state,
        load.looks[0],
        false,
        throughLooks(run, state, load),
        `${state}-${load.narrow ? "narrow" : "wide"}`,
      ),
  );
  return [...looks, ...walks];
}

// The first three faults, and one of each rule that has none among them.
function shortened(wrong) {
  const text = (w) => (typeof w === "string" ? w : w.text);
  const some = wrong.filter(
    (w, i) => i < 3 || wrong.findIndex((o) => o.rule === w.rule) === i,
  );
  const more = wrong.length - some.length;
  return some.map(text).join(" | ") + (more > 0 ? ` | and ${more} more` : "");
}

// Runs every state and hands back { ok, lines }: `lines` names each failure, each state that passed only alone, and each that never ran.
export async function check({
  dir,
  states,
  out,
  only = [],
  policy = "",
  motion = MOTION,
  exceptions = [],
  pages = 4,
  readyMs = 15_000,
  deadlineMs = 1_500_000,
}) {
  const all = [...Object.keys(states), ...Object.keys(motion)];
  const unknown = only.filter((name) => !all.includes(name));
  if (unknown.length > 0 || all.length === 0) {
    return { ok: false, lines: [`FAIL no such state: ${unknown.join(", ")}`] };
  }
  const wanted = only.length > 0 ? all.filter((n) => only.includes(n)) : all;
  const bare = wanted.filter((n) => states[n]?.show.length === 0);
  if (bare.length > 0) {
    return { ok: false, lines: bare.map((n) => `FAIL ${n}: names no control`) };
  }
  const entries = exceptionFaults(exceptions, Object.keys(states));
  if (entries.length > 0) {
    return { ok: false, lines: entries.map((e) => `FAIL ${e}`) };
  }
  const axe = await axeSource();
  mkdirSync(out, { recursive: true });
  for (const old of readdirSync(out)) {
    if (old.endsWith("-FAILED.png")) {
      rmSync(join(out, old));
    }
  }
  const started = Date.now();
  const server = await serve(dir, policy);
  // Headless Edge hides scrollbars unless told not to; the app's window shows them.
  const browser = await chromium
    .launch({
      channel: "msedge",
      ignoreDefaultArgs: ["--hide-scrollbars"],
    })
    .catch((e) => {
      server.close();
      throw e;
    });
  const origin = `http://127.0.0.1:${server.address().port}`;
  const run = {
    browser,
    origin,
    readyMs,
    states,
    motion,
    out,
    axe,
    exceptions,
    excused: new Map(),
    cut: new Map(),
    unsure: new Map(),
    unread: new Set(),
  };
  const faults = new Map();
  const left = new Map(wanted.map((name) => [name, loadsOf(run, name)]));
  const todo = new Map([...left].map(([name, loads]) => [name, loads.length]));
  let late = false;
  let died = false;
  const deadline = setTimeout(() => {
    late = true;
    void browser.close();
  }, deadlineMs);
  const over = () => late || !browser.isConnected();
  const work = async (jobs) => {
    const worker = await openWorker(run).catch((e) => {
      if (!over()) {
        throw e;
      }
    });
    if (worker === undefined) {
      return;
    }
    for (let job = jobs.shift(); job && !over(); job = jobs.shift()) {
      const [name, load] = job;
      const wrong = await load(worker);
      if (!over()) {
        faults.set(name, [...(faults.get(name) ?? []), ...wrong]);
        todo.set(name, todo.get(name) - 1);
      }
    }
    await worker.context.close().catch(() => undefined);
  };
  const jobsOf = (names) =>
    names.flatMap((name) => left.get(name).map((load) => [name, load]));
  const isMotion = (name) => motion[name] !== undefined;
  const lines = [];
  try {
    const together = jobsOf(wanted.filter((name) => !isMotion(name)));
    await Promise.all(Array.from({ length: pages }, () => work(together)));
    await work(jobsOf(wanted.filter(isMotion)));
    const failed = wanted.filter((name) => faults.get(name)?.length > 0);
    if (failed.length <= 5 && !over()) {
      for (const name of failed) {
        const first = faults.get(name);
        faults.set(name, []);
        todo.set(name, left.get(name).length);
        await work(jobsOf([name]));
        const again = faults.get(name);
        if (todo.get(name) === 0 && again.length === 0) {
          lines.push(
            `ALONE ${name}: passed only when run again, ${shortened(first.slice(0, 1))}`,
          );
        } else {
          faults.set(name, again.length > 0 ? again : first);
        }
      }
    }
  } finally {
    clearTimeout(deadline);
    died = !late && !browser.isConnected();
    await browser.close().catch(() => undefined);
    server.close();
  }
  let ok = true;
  for (const name of wanted) {
    const wrong = faults.get(name) ?? [];
    if (wrong.length > 0) {
      ok = false;
      lines.push(`FAIL ${name}: ${shortened(wrong)}`);
    } else if (todo.get(name) > 0) {
      ok = false;
      const why = died ? ", Edge stopped" : ` within ${deadlineMs / 1000} s`;
      lines.push(`FAIL ${name}: not run${why}`);
    }
  }
  for (const entry of exceptions) {
    const { state, rule, reason } = entry;
    const excused = [...new Set(run.excused.get(entry))];
    if (excused.length > 0) {
      lines.push(
        `EXCUSED ${state}, ${rule}, since ${reason}: ${excused.join(" | ")}`,
      );
    } else if (
      wanted.includes(state) &&
      todo.get(state) === 0 &&
      !run.unread.has(state)
    ) {
      ok = false;
      lines.push(
        `FAIL exception for ${state}, ${rule}: no such fault, so stale`,
      );
    }
  }
  for (const [where, what] of run.unsure) {
    const [first] = what;
    const more = what.size > 1 ? ` | and ${what.size - 1} more` : "";
    lines.push(`UNSURE ${where}: ${first}${more}`);
  }
  for (const [state, [walked, all]] of run.cut) {
    lines.push(`CUT ${state}: Tab walked ${walked} of ${all} stops`);
  }
  for (const { rule, on, reason } of LEFT_OUT) {
    lines.push(`LEFT OUT ${rule}${on === null ? "" : ` on ${on}`}: ${reason}`);
  }
  const seconds = Math.round((Date.now() - started) / 1000);
  lines.push(
    `${ok ? "PASS" : "FAILED"}: ${wanted.length} states in ${seconds} s, Edge ${browser.version()}`,
  );
  return { ok, lines };
}

if (import.meta.main) {
  const { values } = parseArgs({
    options: {
      only: { type: "string" },
      out: {
        type: "string",
        default: join(process.env.RUNNER_TEMP ?? tmpdir(), "svapna-ui-checks"),
      },
    },
  });
  const dir = mkdtempSync(join(tmpdir(), "svapna-preview-"));
  try {
    const { STATES } = await import("../../app/preview/states.ts");
    await buildPreview(dir);
    const readers = await themeReaders();
    const colours = colourFaults(
      await readFile(join(APP, "src/tokens.css"), "utf8"),
      await colourList(),
    );
    const { ok, lines } = await check({
      dir,
      states: STATES,
      out: values.out,
      only: values.only?.split(","),
      policy: await appPolicy(),
      exceptions: await exceptionList(),
    });
    lines.unshift(...colours.map((c) => `FAIL colours: ${c}`));
    for (const path of readers) {
      lines.unshift(`FAIL ${path} reads the theme: load light and dark apart`);
    }
    const passed = ok && readers.length === 0 && colours.length === 0;
    if (ok && !passed) {
      lines.push("FAILED: see above");
    }
    console.log([...lines, `shots in ${values.out}`].join("\n"));
    if (process.env.GITHUB_STEP_SUMMARY) {
      const list = lines.map((line) => `- ${line}`).join("\n");
      appendFileSync(
        process.env.GITHUB_STEP_SUMMARY,
        `\n### Browser checks\n\n${list}\n`,
      );
    }
    process.exitCode = passed ? 0 : 1;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
