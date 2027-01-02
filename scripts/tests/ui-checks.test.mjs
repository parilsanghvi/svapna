// UI-4 test cases, steps 1 and 2 (docs/specs/ui4-limits-and-checks-tests.md): the browser checker on small planted pages, in real Edge; `node --test scripts/tests/ui-checks.test.mjs`.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import {
  appendFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { connect } from "node:net";
import { networkInterfaces, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { after, before, test } from "node:test";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright-core";
import { STATES } from "../../app/preview/states.ts";
import { exceptionList } from "./ui-access.mjs";
import { appPolicy, buildPreview, check, themeReaders } from "./ui-checks.mjs";

const REPO = resolve(import.meta.dirname, "../..");
const DIR = join(import.meta.dirname, "ui-checks-pages");
const GOOD = { show: [".composer textarea", "Send"] };
// GitHub's temp folder has a short name (RUNNER~1), from which Vite can't build a copied tree.
const LAB = realpathSync.native(mkdtempSync(join(tmpdir(), "svapna-ui4-")));
const LOOKS = {
  "1000x700": "1000x700",
  "1440x900": "1440x900",
  "2560x1440": "2560x1440",
  "2560x1440-doubled": "2560x1440 doubled",
  "720x480": "720x480",
  "720x480-doubled": "720x480 doubled",
  "1000x700-doubled": "1000x700 doubled",
};
let policy = "";
let built = "";
let elsewhere;
let folders = 0;
const folder = (name) => {
  const dir = join(LAB, `${name}-${folders++}`);
  mkdirSync(dir);
  return dir;
};

// Every page the checker opens, seen from the browser it launches; LOAD tells a page how often its state was opened before.
let seen;
let tryLoads = 1e9;
const launch = chromium.launch;
const stateOf = (url) => /[?&]s=(.*)$/.exec(url)?.[1] ?? "";
const watched = {
  async launch(options) {
    const browser = await launch.call(chromium, options);
    const log = { browser, loads: [], open: 0, most: 0 };
    seen = log;
    const newContext = browser.newContext.bind(browser);
    browser.newContext = async (o) => {
      const context = await newContext(o);
      await context.addInitScript(
        "window.FRAME = window.requestAnimationFrame.bind(window);",
      );
      const newPage = context.newPage.bind(context);
      context.newPage = async () => {
        const page = await newPage();
        log.open++;
        log.most = Math.max(log.most, log.open);
        let load;
        page.on("close", () => {
          log.open--;
          if (load) {
            load.end = Date.now();
          }
        });
        const goto = page.goto.bind(page);
        page.goto = async (url, ...rest) => {
          if (!load) {
            const state = stateOf(url);
            const before = log.loads.filter((l) => l.state === state).length;
            load = { state, url, start: Date.now(), end: Infinity };
            log.loads.push(load);
            await page.addInitScript(
              `window.LOAD = ${before}; window.TRY = ${tryLoads};`,
            );
          }
          return goto(url, ...rest);
        };
        return page;
      };
      return context;
    };
    return browser;
  },
};
chromium.launch = watched.launch;

async function run(names, options = {}) {
  const states = Array.isArray(names)
    ? Object.fromEntries(names.map((n) => [n, GOOD]))
    : names;
  const out = options.out ?? folder("shots");
  const { ok, lines } = await check({
    dir: DIR,
    policy,
    motion: {},
    pages: 2,
    states,
    ...options,
    out,
  });
  const at = (kind, name) =>
    lines.find((l) => l.startsWith(`${kind} ${name}:`));
  return {
    ok,
    lines,
    out,
    loads: seen?.loads,
    most: seen?.most,
    passed: (name) => !at("FAIL", name) && !at("ALONE", name),
    fail: (name) => at("FAIL", name) ?? "",
    alone: (name) => at("ALONE", name) ?? "",
  };
}

// Each planted state fails with its own words, and GOOD beside it passes.
function fails(r, wanted) {
  assert.equal(r.ok, false);
  assert.ok(r.passed("good"), r.fail("good"));
  const wrong = [];
  for (const [name, ...words] of wanted) {
    for (const word of words) {
      const line = r.fail(name);
      if (word instanceof RegExp ? !word.test(line) : !line.includes(word)) {
        wrong.push(`${name} lacks ${word}: ${line || "it passed"}`);
      }
    }
  }
  assert.deepEqual(wrong, []);
}

const TYPES = { html: "text/html", js: "text/javascript", css: "text/css" };
// A plain server for a folder; without one it only notes what reaches it.
async function serve(dir) {
  const got = [];
  const server = createServer((req, res) => {
    got.push(req.url);
    const file = dir && join(dir, new URL(req.url, "http://x").pathname);
    if (!file || !existsSync(file)) {
      res.writeHead(dir ? 404 : 200).end();
      return;
    }
    const type = TYPES[file.split(".").pop()] ?? "text/plain";
    res.writeHead(200, { "content-type": type }).end(readFileSync(file));
  });
  server.on("upgrade", (req, socket) => {
    got.push(req.url);
    socket.destroy();
  });
  await new Promise((done) => {
    server.listen(0, "127.0.0.1", done);
  });
  return { got, port: server.address().port, close: () => server.close() };
}

// A browser and a server for one test; both are closed however it ends, or the process would never exit.
async function withSite(dir, use) {
  const site = await serve(dir);
  try {
    const browser = await launch.call(chromium, { channel: "msedge" });
    try {
      return await use(
        browser,
        `http://127.0.0.1:${site.port}/preview/index.html?s=`,
      );
    } finally {
      await browser.close();
    }
  } finally {
    site.close();
  }
}

// The page's lines, its pieces of text, and those of them in view: the chat's list drops rows far out of view when it likes.
function textNow() {
  const root = document.querySelector("#root");
  const list = document.querySelector(".rows")?.getBoundingClientRect();
  const pieces = [];
  const inView = [];
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const el = walk.currentNode.parentElement;
    const r = el.getBoundingClientRect();
    pieces.push(walk.currentNode.data);
    const box = el.closest(".rows") ? list : { top: 0, bottom: innerHeight };
    if (r.height > 0 && r.bottom > box.top && r.top < box.bottom) {
      inView.push(walk.currentNode.data);
    }
  }
  return { lines: root.innerText.split("\n"), pieces, inView };
}

// What each state's text gains, or loses in view, in the second after its ready mark; `opened` lets a test meddle with a page.
const lateText = (dir, states, opened = async () => undefined) =>
  withSite(dir, async (browser, url) => {
    const names = [...states];
    const wrong = [];
    const open = async () => {
      const page = await browser.newPage({
        viewport: { width: 1000, height: 700 },
      });
      await page.clock.setFixedTime("2026-12-10T12:30:00Z");
      return page;
    };
    const visit = async (page, name) => {
      await page.goto(url + name);
      await page.waitForSelector("html[data-ready]", { state: "attached" });
      await opened(page, name);
      const first = await page.evaluate(textNow);
      await page.waitForTimeout(1000);
      const last = await page.evaluate(textNow);
      const had = first.lines;
      const came = last.lines.filter((l) => {
        const at = had.indexOf(l);
        return at < 0 || had.splice(at, 1).length === 0;
      });
      const left = first.inView.filter((l) => !last.pieces.includes(l));
      if (came.length + left.length > 0) {
        const what = [...came, ...left.map((l) => `${l} (left)`)];
        wrong.push(`${name}: ${what.slice(0, 3).join(" / ")}`);
      }
    };
    const work = async () => {
      let page = await open();
      for (let name = names.shift(); name; name = names.shift()) {
        try {
          await visit(page, name);
        } catch (e) {
          if (!/crashed/.test(e.message)) {
            throw e;
          }
          await page.close();
          page = await open();
          await visit(page, name).catch((again) => {
            throw new Error(`${name}, second try: ${again.message}`);
          });
        }
      }
    };
    await Promise.all([work(), work()]);
    return wrong;
  });

// The real preview page as built, with a script or style planted beside it.
function plantedBuild(js = "", css = "") {
  const dir = folder("built");
  cpSync(built, dir, { recursive: true });
  writeFileSync(join(dir, "plant.js"), js);
  writeFileSync(join(dir, "plant.css"), css);
  const index = join(dir, "preview/index.html");
  writeFileSync(
    index,
    readFileSync(index, "utf8").replace(
      "</title>",
      '</title><script src="/plant.js"></script><link rel="stylesheet" href="/plant.css" />',
    ),
  );
  return dir;
}

// A copy of what the checker needs, so that a fault can go into the preview page's source or the config.
function tree({ preview = "", modules = true } = {}) {
  const root = folder("tree");
  mkdirSync(join(root, "scripts/tests"), { recursive: true });
  mkdirSync(join(root, "app/src-tauri"), { recursive: true });
  for (const file of [
    "scripts/package.json",
    "scripts/tests/ui-checks.mjs",
    "scripts/tests/ui-parts.mjs",
    "scripts/tests/ui-access.mjs",
    "scripts/tests/ui-keyboard.mjs",
    "scripts/tests/ui-colours.json",
    "scripts/tests/ui-exceptions.json",
    "app/package.json",
    "app/tsconfig.json",
    "app/vite.config.ts",
    "app/src-tauri/tauri.conf.json",
    "app/src",
    "app/preview",
  ]) {
    cpSync(join(REPO, file), join(root, file), { recursive: true });
  }
  const link = (dir) =>
    symlinkSync(join(REPO, dir), join(root, dir), "junction");
  link("app/node_modules");
  if (modules) {
    link("scripts/node_modules");
  }
  if (preview) {
    appendFileSync(join(root, "app/preview/preview.tsx"), `\n${preview}\n`);
  }
  return root;
}

// The command line, in a temporary folder of its own; `ms` ends a run that should have stopped by itself.
function cli(args, { root = REPO, file, env = {}, ms = 120_000 } = {}) {
  const temp = folder("temp");
  const summary = join(temp, "summary.md");
  const child = spawn(
    process.execPath,
    [file ?? join(root, "scripts/tests/ui-checks.mjs"), ...args],
    {
      cwd: root,
      env: {
        ...process.env,
        TEMP: temp,
        TMP: temp,
        RUNNER_TEMP: temp,
        GITHUB_STEP_SUMMARY: summary,
        ...env,
      },
    },
  );
  let text = "";
  child.stdout.on("data", (d) => (text += d));
  child.stderr.on("data", (d) => (text += d));
  const timer = setTimeout(() => {
    text += "\nSTOPPED BY THE TEST";
    spawnSync("taskkill", ["/PID", `${child.pid}`, "/T", "/F"]);
  }, ms);
  return new Promise((done) => {
    child.on("close", (code) => {
      clearTimeout(timer);
      done({
        code,
        text,
        temp,
        summary: existsSync(summary) ? readFileSync(summary, "utf8") : "",
      });
    });
  });
}

// Edge processes whose command line names `dir`, as this run's own profile does.
function edgesIn(dir) {
  const name = dir.split(/[\\/]/).pop();
  const { stdout } = spawnSync(
    "powershell",
    [
      "-NoProfile",
      "-Command",
      `@(Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like '*${name}*' }).Count`,
    ],
    { encoding: "utf8" },
  );
  return Number(stdout.trim());
}

before(async () => {
  policy = await appPolicy();
  built = folder("real");
  await buildPreview(built);
  elsewhere = await serve();
  tryLoads = (await run(["good"])).loads.length;
});
after(() => {
  elsewhere?.close();
  rmSync(LAB, { recursive: true, force: true, maxRetries: 5 });
});

test("U4-01 GOOD passes", async () => {
  const r = await run(["good", "good-2", "good-3"]);
  assert.equal(r.ok, true, r.lines.join("\n"));
  assert.match(r.lines.at(-1), /3 states/);
  assert.deepEqual(
    r.lines.slice(0, -1).filter((l) => !l.startsWith("LEFT OUT ")),
    [],
  );
  assert.equal(r.loads.length, 3 * tryLoads);
});

test("U4-03 two runs at once, each on 127.0.0.1 only", async () => {
  const logs = [];
  const one = (name) => {
    const going = run([name], { pages: 1 });
    return going.then((r) => {
      logs.push(new URL(r.loads[0]?.url ?? seen.loads[0].url).origin);
      return r;
    });
  };
  const open = run(["never", "good"], { readyMs: 4000, pages: 1 });
  await new Promise((done) => setTimeout(done, 2500));
  const port = Number(new URL(seen.loads[0].url).port);
  const lan = Object.values(networkInterfaces())
    .flat()
    .find((n) => n.family === "IPv4" && !n.internal)?.address;
  const answers = (host) =>
    new Promise((done) => {
      const socket = connect({ host, port, timeout: 1000 });
      socket.on("connect", () => done(true));
      socket.on("error", () => done(false));
      socket.on("timeout", () => done(false));
    }).then((yes) => yes);
  assert.equal(await answers("127.0.0.1"), true);
  if (lan) {
    assert.equal(await answers(lan), false, `answers on ${lan}`);
  }
  const second = await one("good");
  assert.equal(second.ok, true, second.lines.join("\n"));
  const first = await open;
  assert.ok(first.passed("good"), first.fail("good"));
  assert.notEqual(new URL(logs[0]).port, `${port}`);
});

test("U4-04, 05 console and page errors", async () => {
  const r = await run([
    "good",
    "log-early",
    "log-resize",
    "log-dark",
    "log-warn",
    "throws",
    "throws-now",
    "rejects",
  ]);
  fails(r, [
    ["log-early", "planted early"],
    ["log-resize", "planted on resize"],
    ["log-dark", "planted in dark"],
    ["throws", "planted throw"],
    ["throws-now", "planted at once"],
    ["rejects", "planted rejection"],
  ]);
  assert.ok(r.passed("log-warn"), r.fail("log-warn"));
});

test("U4-04 a console error names its theme", async () => {
  const r = await run(["good", "log-dark"]);
  fails(r, [["log-dark", /\bdark, /]]);
});

test("U4-06 a React warning, and U4-37's code for a fault", async () => {
  const root = tree({
    preview: `import { createElement } from "react";
createRoot(document.createElement("div")).render(
  createElement("ul", null, [createElement("li"), createElement("li")]),
);`,
  });
  const r = await cli(["--only", "chat"], { root });
  assert.match(r.text, /unique "key" prop/);
  assert.equal(r.code, 1);
  assert.match(r.summary, /unique "key" prop/);
});

test("U4-07 a request to another port", async () => {
  elsewhere.got.length = 0;
  const to = (name) => `${name}&port=${elsewhere.port}`;
  const kinds = ["fetch", "image", "script", "frame", "window"];
  const open = await run(["good", ...kinds.map((k) => to(`go-${k}`))], {
    policy: "",
  });
  fails(
    open,
    kinds.map((k) => [
      to(`go-${k}`),
      `asked for http://127.0.0.1:${elsewhere.port}/${k}`,
    ]),
  );
  const real = await run(["good", "own-image", "go-ipc", to("go-fetch")]);
  fails(real, [
    ["go-ipc", "asked for http://ipc.localhost/ipc"],
    [to("go-fetch"), /asked for|Content Security Policy/],
  ]);
  assert.ok(real.passed("own-image"), real.fail("own-image"));
  assert.deepEqual(elsewhere.got, []);
});

test("U4-08 a WebSocket elsewhere", async () => {
  elsewhere.got.length = 0;
  const near = `socket-elsewhere&port=${elsewhere.port}`;
  const r = await run(["good", near, "socket-public"], { policy: "" });
  fails(r, [
    [near, `ws://127.0.0.1:${elsewhere.port}/socket`],
    ["socket-public", "wss://svapna.invalid/socket"],
  ]);
  assert.deepEqual(elsewhere.got, []);
});

test("U4-09 to 12, 15, 22 layout and movement faults", async () => {
  const r = await run([
    "good",
    "send-absent",
    "send-hidden",
    "send-no-size",
    "send-covered",
    "send-below",
    "send-half",
    "other-half",
    "wide-page",
    "wide-body",
    "wide-main",
    "head-3-at-1000",
    "head-3-at-1440",
    "head-3-at-720",
    "head-1",
    "spins",
    "spins-after",
    "spins-script",
    "spins-politely",
    "slides",
    "stays-wide",
    "turns-narrow",
    "wide-doubled",
  ]);
  fails(r, [
    ["send-absent", "Send: not on the page"],
    ["send-hidden", "Send: "],
    ["send-no-size", "Send: "],
    ["send-covered", "Send: ", "under"],
    ["send-below", /\d+x\d+ (light|dark), Send: /],
    ["send-half", "Send"],
    ["other-half", "Other"],
    ["wide-page", "HTML scrolls sideways"],
    ["wide-body", "BODY scrolls sideways"],
    ["wide-main", "DIV scrolls sideways"],
    ["head-3-at-1000", "1000x700", ".chat-header-inner"],
    ["head-3-at-1440", "1440x900", ".chat-header-inner"],
    ["head-3-at-720", "720x480", ".chat-header-inner"],
    ["spins", "moves under reduced motion: spins"],
    ["spins-after", "moves under reduced motion: spins-after"],
    ["spins-script", "moves under reduced motion: scripted"],
    ["slides", "moves under reduced motion: slides", "1440x900"],
    ["stays-wide", "720x480", "sidebar is shown"],
    ["turns-narrow", "1000x700", "sidebar is hidden"],
    ["wide-doubled", "1000x700 doubled", "sidebar is shown"],
  ]);
  for (const name of ["head-1", "spins-politely"]) {
    assert.ok(r.passed(name), r.fail(name));
  }
  assert.doesNotMatch(r.fail("wide-body"), /HTML scrolls/);
  assert.doesNotMatch(r.fail("wide-main"), /HTML scrolls|BODY scrolls/);
});

test("U4-13 a state that never loads: the real limit is 15 s", async () => {
  const quick = ["log-early", "throws", "rejects", "send-below", "send-half"];
  const r = await run(["never", "good", ...quick]);
  fails(r, [["never", "not ready within 15 s"]]);
  for (const load of r.loads.filter((l) => l.state === "never")) {
    const took = load.end - load.start;
    assert.ok(took >= 14_900 && took < 25_000, `gave up after ${took} ms`);
  }
});

test(
  "U4-13 the state's own action finds nothing",
  { timeout: 90_000 },
  async () => {
    const r = await run(
      { good: GOOD, "no-field": { ...GOOD, fill: "Absent field" } },
      { readyMs: 3000, deadlineMs: 45_000 },
    );
    fails(r, [["no-field", "Absent field"]]);
  },
);

test("U4-14 an unknown state name", async () => {
  const r = await run({ nosuch: GOOD }, { dir: built, readyMs: 3000 });
  assert.match(r.fail("nosuch"), /no such state: nosuch/);
  assert.match(r.fail("nosuch"), /not ready/);
});

test(
  "U4-16 a state left out by the deadline",
  { timeout: 60_000 },
  async () => {
    const names = Array.from({ length: 12 }, (_, i) => `slow&n=${i}`);
    const start = Date.now();
    const r = await run(names, { deadlineMs: 5000 });
    assert.equal(r.ok, false);
    assert.ok(Date.now() - start < 15_000);
    const named = names.filter((n) => r.fail(n) !== "");
    assert.ok(named.length >= 10, r.lines.join("\n"));
    for (const n of named) {
      assert.match(r.fail(n), /not run within 5 s/);
    }
  },
);

test(
  "U4-16 the deadline before the motion checks",
  { timeout: 60_000 },
  async () => {
    const r = await run(["slow", "slow&n=1"], {
      deadlineMs: 2000,
      motion: { "motion-a": () => [] },
    });
    assert.equal(r.ok, false);
    assert.match(r.fail("motion-a"), /not run/);
  },
);

test("U4-11 a list, a pane or a dialog that scrolls sideways", async () => {
  const names = ["good", "wide-rows", "wide-settings", "wide-sidebar"];
  const r = await run({
    ...Object.fromEntries(names.map((n) => [n, GOOD])),
    "wide-dialog": { show: ["OK"] },
  });
  fails(r, [
    ["wide-rows", /DIV scrolls sideways: \d+ in \d+ rows/],
    ["wide-settings", /DIV scrolls sideways: \d+ in \d+ settings-body/],
    ["wide-sidebar", /DIV scrolls sideways: \d+ in \d+ sidebar/, "1000x700"],
    ["wide-dialog", "DIV scrolls sideways: 301 in 300 dialog"],
  ]);
});

test("U4-12 no width to hold a column to", async () => {
  const r = await run(["good", "no-width"]);
  fails(r, [["no-width", "--content-width has no width"]]);
});

test("U4-54 a status line that stops short, without a column", async () => {
  const r = await run(["good", "no-column", "line-short", "line-late"]);
  fails(r, [
    ["line-short", "1000x700 light, status line 0 to 990"],
    ["line-late", "1000x700 light, status line 10 to 1000"],
  ]);
  assert.ok(r.passed("no-column"), r.fail("no-column"));
});

test("U4-15 a movement of 120 ms that ends before the first look", async () => {
  const r = await run(["good", "brief-style", "brief-script", "brief-gone"]);
  fails(r, [
    ["brief-style", "moves under reduced motion: brief"],
    ["brief-script", "moves under reduced motion: scripted"],
    ["brief-gone", "moves under reduced motion: brief"],
  ]);
});

test("U4-18 nothing passes by matching nothing", async () => {
  seen = undefined;
  const none = await run({
    good: GOOD,
    bare: { show: [] },
    "wide-only": { show: [], wide: ["New chat"] },
  });
  const empty = await run({}, { motion: {} });
  assert.equal(empty.ok, false);
  assert.equal(none.ok, false, "an entry with no named controls passed");
  assert.match(none.fail("bare"), /names no control/);
  assert.match(none.fail("wide-only"), /names no control/);
  assert.equal(seen, undefined, "a page was opened");
});

test("U4-19 a control for the wide layout only", async () => {
  const wide = { ...GOOD, wide: ["New chat"] };
  const r = await run({ good: wide, "no-new-chat": wide });
  fails(r, [["no-new-chat", "New chat: not on the page", "1000x700"]]);
});

test("U4-20 every look happens", async () => {
  const r = await run(["good", ...Object.keys(LOOKS).map((l) => `look-${l}`)]);
  for (const [look, text] of Object.entries(LOOKS)) {
    const line = r.fail(`look-${look}`);
    const found = [
      ...line.matchAll(/(\d+x\d+(?: doubled)?) (?:light|dark),/g),
    ].map((m) => m[1]);
    assert.deepEqual([...new Set(found)], [text]);
    // Both themes at both ends, and Tab's one walk at the sizes it takes; which come first in the line varies.
    const more = Number(/and (\d+) more/.exec(line)?.[1] ?? 0);
    assert.equal(found.length + more, look.endsWith("doubled") ? 4 : 5, line);
  }
});

test("U4-21 narrow is loaded afresh", async () => {
  const r = await run(["was-wide"]);
  assert.equal(r.ok, true, r.lines.join("\n"));
});

test("U4-21, 87 one wide and one narrow load for the looks, and one each for Tab", async () => {
  const r = await run(["good", "good-2"]);
  assert.deepEqual(r.loads.map((l) => l.state).sort(), [
    ...Array(4).fill("good"),
    ...Array(4).fill("good-2"),
  ]);
});

test("U4-21 each size at both ends, in light and in dark", async () => {
  // Seven sizes, and Tab's own walks where it scrolls Send to the end: three in light, one in dark.
  const ends = {
    "light-top": 7,
    "light-end": 10,
    "dark-top": 7,
    "dark-end": 8,
  };
  const r = await run([
    "good",
    ...Object.keys(ends).map((e) => `at-${e}`),
    ...list("breaks", 2),
  ]);
  for (const [end, faults] of Object.entries(ends)) {
    const line = r.fail(`at-${end}`);
    const [theme, other] = end.startsWith("dark")
      ? ["dark", "light"]
      : ["light", "dark"];
    const more = Number(/and (\d+) more/.exec(line)?.[1] ?? 0);
    assert.equal(line.split(` ${theme}, `).length - 1 + more, faults, line);
    assert.ok(!line.includes(` ${other}, `), line);
  }
});

const FAR = { show: [...GOOD.show, "Far down"] };
const farStates = (names) => Object.fromEntries(names.map((n) => [n, FAR]));

test("U4-52 a control that scrolls, seen from one end", async () => {
  const seenOnce = ["good", "far-drawn-late"];
  const never = ["far-covered", "far-middle", "far-cut", "far-absent"];
  const r = await run(
    farStates([
      ...seenOnce,
      ...never,
      "far-covered-in-dark",
      "far-covered-in-light",
      "far-absent-in-dark",
    ]),
  );
  fails(r, [
    ["far-covered", "Far down: at", "under sheet"],
    ["far-middle", "Far down: at"],
    ["far-cut", "Far down: at"],
    ["far-absent", "Far down: not on the page"],
    ["far-covered-in-dark", " dark, Far down: at"],
    ["far-covered-in-light", " light, Far down: at", "under sheet"],
    ["far-absent-in-dark", " dark, Far down: not on the page"],
  ]);
  assert.ok(r.passed("far-drawn-late"), r.fail("far-drawn-late"));
  assert.doesNotMatch(r.fail("far-covered-in-dark"), / light, /);
  assert.doesNotMatch(r.fail("far-absent-in-dark"), / light, /);
  assert.doesNotMatch(r.fail("far-covered-in-light"), / dark, /);
});

test("U4-53 a control that doesn't scroll, unseen from one end", async () => {
  const r = await run(["good", "box-covered-at-top", "box-covered-at-end"]);
  fails(r, [
    ["box-covered-at-top", ".composer textarea: at", "under sheet"],
    ["box-covered-at-end", ".composer textarea: at", "under sheet"],
  ]);
});

test("U4-53 a control that doesn't scroll, absent at one end", async () => {
  const r = await run(["good", "send-absent-at-end"]);
  fails(r, [["send-absent-at-end", "Send: not on the page"]]);
});

test("U4-53 a name that two controls have", async () => {
  const r = await run(["good", "send-twice"]);
  fails(r, [["send-twice", "Send: 2 controls have this name"]]);
});

test("U4-53 a box that scrolls at some sizes only", async () => {
  const reset = { show: [...GOOD.show, "Reset"] };
  const r = await run({ good: GOOD, "reset-covered-at-end": reset });
  const line = r.fail("reset-covered-at-end");
  fails(r, [["reset-covered-at-end", "Reset: at", "under sheet"]]);
  assert.doesNotMatch(line, /(1000x700|720x480)[^|]*, Reset: /);
  // Six looks, and Tab's four walks.
  assert.match(line, /and 6 more/);
});

test("U4-55 a look waits until the page has answered the scroll", async () => {
  const r = await run(["good", "slow-frames"]);
  // Fourteen looks, and Tab's four walks.
  fails(r, [["slow-frames", "Send: at", "(end)", "and 14 more"]]);
  assert.doesNotMatch(r.fail("slow-frames"), /\(top\)/);
});

test("U4-23 ready, not a fixed wait", async () => {
  const acts = { show: [".composer textarea", "Save"], fill: "Name" };
  const r = await run({
    "late-control": GOOD,
    "settles-late": GOOD,
    acts,
  });
  assert.equal(r.ok, true, r.lines.join("\n"));
});

test(
  "U4-24, 31, 94 the real page: every state and the motion checks",
  { timeout: 1_800_000 },
  async (t) => {
    const r = await run(STATES, {
      dir: built,
      motion: undefined,
      exceptions: await exceptionList(),
      pages: 4,
      deadlineMs: 1_700_000,
    });
    t.diagnostic(r.lines.join("\n"));
    assert.equal(r.ok, true, r.lines.join("\n"));
    for (const name of [
      "key",
      "shell",
      "settings",
      "long-chat",
      "memory-list",
    ]) {
      assert.equal(triesOf(r, name), 1, name);
    }
    assert.match(
      r.lines.at(-1),
      new RegExp(`${Object.keys(STATES).length + 5} states`),
    );
  },
);

test(
  "U4-24 nothing arrives after the ready mark",
  { timeout: 600_000 },
  async () => {
    assert.deepEqual(await lateText(built, Object.keys(STATES)), []);
  },
);

const crash = async (page) => {
  const cdp = await page.context().newCDPSession(page);
  // The answer never comes from a page that is gone.
  void cdp.send("Page.crash").catch(() => undefined);
  await page.waitForEvent("crash");
};

test("U4-24 a page that crashes is replaced, and its state tried once more", async () => {
  const tried = [];
  const wrong = await lateText(built, ["table", "chat"], async (page, name) => {
    tried.push(name);
    if (name === "table" && tried.filter((n) => n === name).length === 1) {
      await crash(page);
      await page.evaluate(() => 1);
    }
    if (name === "table") {
      await page.evaluate(() => {
        setTimeout(() => document.querySelector("#root").append("late"), 300);
      });
    }
  });
  assert.deepEqual(tried.sort(), ["chat", "table", "table"]);
  assert.equal(wrong.length, 1, wrong.join());
  assert.match(wrong[0], /^table: .*late/);
});

test("U4-24 text that leaves counts only if it was in view", async () => {
  const at = { chat: "0", shell: "-500px" };
  const wrong = await lateText(built, Object.keys(at), (page, name) =>
    page.evaluate((top) => {
      const el = document.createElement("p");
      el.textContent = "passing";
      el.style.cssText = `position:fixed;top:${top};margin:0`;
      document.querySelector("#root").append(el);
      setTimeout(() => el.remove(), 300);
    }, at[name]),
  );
  assert.deepEqual(wrong, ["chat: passing (left)"]);
});

test("U4-24 a state that crashes twice fails, and all is closed", async () => {
  let browser;
  let origin;
  let tries = 0;
  await assert.rejects(
    lateText(built, ["table"], async (page) => {
      tries++;
      browser = page.context().browser();
      origin = new URL(page.url()).origin;
      await crash(page);
    }),
    /table, second try: .*crashed/,
  );
  assert.equal(tries, 2);
  assert.equal(browser.isConnected(), false, "Edge is still open");
  await assert.rejects(fetch(origin), "the server still answers");
});

test("U4-25 the date stands still, timers don't", async () => {
  const still = await run(["date-still"]);
  assert.equal(still.ok, true, still.lines.join("\n"));
  const date = async () =>
    /date (\d+)/.exec((await run(["log-date"])).fail("log-date"))?.[1];
  const first = await date();
  assert.ok(first);
  assert.equal(await date(), first);
});

test("U4-26 service workers are blocked", async () => {
  await withSite(DIR, async (browser, url) => {
    const page = await browser.newPage();
    const [said] = await Promise.all([
      page.waitForEvent("console", (m) => m.text().startsWith("answered")),
      page.goto(`${url}worker`),
    ]);
    assert.equal(said.text(), "answered from the worker");
  });
  const r = await run(["worker"], { policy: "" });
  assert.match(r.fail("worker"), /answered from the server/);
});

test("U4-27 the app's real content policy", async () => {
  const conf = JSON.parse(
    readFileSync(join(REPO, "app/src-tauri/tauri.conf.json"), "utf8"),
  );
  const { csp } = conf.app.security;
  const rules = policy.split(";").map((r) => r.trim());
  assert.deepEqual(
    rules.sort(),
    Object.entries(csp)
      .map(([k, v]) => `${k} ${v}`)
      .sort(),
  );
  const sent = await run(["own-header"], { policy: "img-src 'self'" });
  assert.match(sent.fail("own-header"), /policy \[img-src 'self'\]/);
  const dir = folder("inline");
  cpSync(DIR, dir, { recursive: true });
  appendFileSync(
    join(dir, "preview/index.html"),
    "<script>window.a = 1;</script>",
  );
  const inline = await run(["good"], { dir });
  assert.match(inline.fail("good"), /Content Security Policy/);
  const root = tree();
  csp["img-src"] = "'none'";
  writeFileSync(
    join(root, "app/src-tauri/tauri.conf.json"),
    JSON.stringify(conf),
  );
  const copy = await import(
    pathToFileURL(join(root, "scripts/tests/ui-checks.mjs")).href
  );
  assert.match(await copy.appPolicy(), /img-src 'none'/);
});

test("U4-28 no more pages at once than asked, four unless asked", async () => {
  const names = Array.from({ length: 6 }, (_, i) => `never&n=${i}`);
  const r = await run(names, { readyMs: 1500 });
  assert.equal(r.most, 2);
  const code = readFileSync(join(import.meta.dirname, "ui-checks.mjs"), "utf8");
  assert.match(code, /^ {2}pages = 4,$/m);
  assert.doesNotMatch(code, /pages:/);
});

const list = (kind, n) => Array.from({ length: n }, (_, i) => `${kind}&n=${i}`);
const triesOf = (r, name) =>
  r.loads.filter((l) => l.state === name).length / tryLoads;

test("U4-29 one failure is tried again, once", async () => {
  const mends = await run(["good", "mends"]);
  assert.equal(mends.ok, true, mends.lines.join("\n"));
  assert.notEqual(mends.alone("mends"), "");
  assert.equal(mends.fail("mends"), "");
  assert.equal(triesOf(mends, "mends"), 2);
  assert.equal(triesOf(mends, "good"), 1);
  const breaks = await run(["good", "breaks"]);
  fails(breaks, [["breaks", "Send"]]);
  assert.equal(breaks.alone("breaks"), "");
  assert.equal(triesOf(breaks, "breaks"), 2);
  const dark = await run(["good", "mends-dark"]);
  assert.equal(dark.ok, true, dark.lines.join("\n"));
  assert.match(dark.alone("mends-dark"), /dark/);
  assert.equal(dark.lines.filter((l) => l.includes("mends-dark")).length, 1);
});

test("U4-29 five are tried again, six are not", async () => {
  const mixed = [...list("mends", 3), ...list("breaks", 2)];
  const some = await run(["good", ...mixed]);
  assert.equal(some.ok, false);
  for (const name of mixed) {
    assert.equal(triesOf(some, name), 2, name);
    assert.equal(some.alone(name) !== "", name.startsWith("mends"), name);
    assert.equal(some.fail(name) !== "", name.startsWith("breaks"), name);
  }
  const all = await run(["good", ...list("mends", 5)]);
  assert.equal(all.ok, true, all.lines.join("\n"));
  assert.equal(all.lines.filter((l) => l.startsWith("ALONE")).length, 5);
  const six = await run(["good", ...list("mends", 6)]);
  assert.equal(six.ok, false);
  for (const name of list("mends", 6)) {
    assert.equal(triesOf(six, name), 1, name);
    assert.notEqual(six.fail(name), "");
  }
});

test("U4-30 alone, one after the other", async () => {
  const r = await run(list("never", 2), { readyMs: 1500 });
  const retries = list("never", 2).map((n) =>
    r.loads.filter((l) => l.state === n).slice(tryLoads),
  );
  const [a, b] = retries.sort((x, y) => x[0].start - y[0].start);
  assert.equal(b.length, tryLoads);
  assert.ok(b[0].start >= Math.max(...a.map((l) => l.end)));
});

test("U4-30 the deadline during a retry", { timeout: 60_000 }, async () => {
  const names = list("never", 3);
  const r = await run(names, { readyMs: 1500, deadlineMs: 6500 });
  assert.equal(r.ok, false);
  for (const name of names) {
    assert.match(r.fail(name), /not ready|not run/);
  }
});

test("U4-32 motion checks run alone, after the rest", async () => {
  const spans = [];
  const one = async (page) => {
    const start = Date.now();
    await page.waitForTimeout(500);
    spans.push([start, Date.now()]);
    return [];
  };
  const r = await run([...list("good", 3), "table"], {
    motion: { "motion-a": one, "motion-b": one },
  });
  assert.equal(r.ok, true, r.lines.join("\n"));
  assert.equal(spans.length, 2);
  const motionLoads = r.loads.slice(-2);
  const rest = Math.max(...r.loads.slice(0, -2).map((l) => l.end));
  assert.ok(motionLoads[0].start >= rest);
  assert.ok(motionLoads[1].start >= motionLoads[0].end);
});

async function motion(name, js, css) {
  const r = await run(
    {},
    {
      dir: plantedBuild(js, css),
      motion: undefined,
      only: [name],
    },
  );
  return r.fail(name) || (r.ok ? "passed" : r.lines.join("\n"));
}

test("U4-33 the motion checks can see an animation", async () => {
  assert.equal(await motion("motion-is-seen", "", ""), "passed");
  assert.match(
    await motion(
      "motion-is-seen",
      "Element.prototype.animate = () => ({ cancel() {}, finish() {}, addEventListener() {}, finished: Promise.resolve() });",
      "* { animation: none !important; transition: none !important; }",
    ),
    /0 moves, not 1/,
  );
  assert.match(
    await motion(
      "motion-is-seen",
      'Object.defineProperty(document, "visibilityState", { get: () => "hidden" });',
    ),
    /the page is hidden/,
  );
});

const FADE = "@keyframes planted { from { opacity: 0; } }";
test("U4-34 a chat that animates", { timeout: 300_000 }, async () => {
  assert.match(
    await motion(
      "motion-nothing-moves",
      "",
      `${FADE} .chat-header { animation: planted 120ms; }`,
    ),
    /opening a long chat: [1-9]/,
  );
  assert.match(
    await motion(
      "motion-nothing-moves",
      `addEventListener("scroll", (e) => e.target.querySelector?.(".row")?.animate({ opacity: [0, 1] }, 120), true);
       addEventListener("DOMContentLoaded", () => { Element.prototype.scrollBy = function (x, y) { this.scrollTop += y; this.querySelector(".row")?.animate({ opacity: [0, 1] }, 120); }; });`,
    ),
    /scrolling it: [1-9]/,
  );
});

test("U4-35 a button that is dead at first", { timeout: 300_000 }, async () => {
  assert.match(
    await motion(
      "motion-first-frame",
      "",
      `@keyframes dead { from, to { pointer-events: none; } } [data-ask-live] button { animation: dead 200ms; }`,
    ),
    /nothing to press in the first frame|sent 0 times/,
  );
});

test("U4-36 a fold's line that moves", { timeout: 300_000 }, async () => {
  const onLine = (act) =>
    `addEventListener("click", (e) => { const line = e.target.closest?.(".row.tool .fold"); if (line) { ${act} } }, true);`;
  const rows = {
    jumps: [
      onLine(
        `setTimeout(() => requestAnimationFrame(() => { line.style.translate = "0 20px"; requestAnimationFrame(() => { line.style.translate = ""; }); }), 200);`,
      ),
      /the line moved by/,
    ],
    ends: [
      onLine(`setTimeout(() => { line.style.translate = "0 9px"; }, 100);`),
      /the line moved by/,
    ],
    shut: [onLine("e.stopPropagation(); e.preventDefault();"), /not open/],
  };
  for (const [js, words] of Object.values(rows)) {
    assert.match(await motion("motion-fold-stays", js), words);
  }
});

test(
  "T-CU-66 a list that jumps, a list that stays shut and a line that stays",
  { timeout: 300_000 },
  async () => {
    const name = "motion-folder-stays";
    const onLine = (act) =>
      `addEventListener("click", (e) => { const line = e.target.closest?.(".picked-up .fold"); if (line) { ${act} } }, true);`;
    assert.match(
      await motion(
        name,
        onLine(`setTimeout(() => { line.style.translate = "0 9px"; }, 100);`),
      ),
      /the list by Enter: .+ moved by 9/,
    );
    assert.match(
      await motion(name, onLine("e.stopPropagation(); e.preventDefault();")),
      /Enter left the list shut/,
    );
    assert.match(
      await motion(
        name,
        `addEventListener("DOMContentLoaded", () => setInterval(() => { const box = document.querySelector(".composer"); if (box) { box.style.translate = document.querySelector(".rows .working") ? "" : "0 9px"; } }, 20));`,
      ),
      /the line for looking goes: .+ moved by 9/,
    );
  },
);

test("U4-36 few frames", { timeout: 300_000 }, async () => {
  const slow = (ms) =>
    `const raf = requestAnimationFrame.bind(window); window.requestAnimationFrame = (f) => window.tops ? setTimeout(() => raf(f), ${ms}) : raf(f);`;
  assert.match(
    await motion("motion-fold-stays", slow(300)),
    /only [1-4] frames/,
  );
  assert.equal(await motion("motion-fold-stays", slow(100)), "passed");
});

test("U4-37, 40 a passing run from the command line", async () => {
  const status = () =>
    spawnSync("git", ["-C", REPO, "status", "--porcelain"]).stdout.toString();
  const was = status();
  const out = folder("out");
  const r = await cli(["--only", "chat,table", "--out", out]);
  assert.equal(r.code, 0, r.text);
  assert.match(r.summary, /2 states in \d+ s, Edge \d+\./);
  assert.deepEqual(readdirSync(out).sort(), [
    "chat-dark.png",
    "chat-light.png",
    "table-dark.png",
    "table-light.png",
  ]);
  for (const file of readdirSync(out)) {
    const png = readFileSync(join(out, file));
    assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1000, 700]);
  }
  assert.equal(status(), was);
  assert.equal(edgesIn(r.temp), 0);
  assert.deepEqual(
    readdirSync(r.temp).filter((f) => /^(svapna|playwright)/.test(f)),
    [],
  );
});

test("U4-40 without --out the shots go to a temporary folder, named last", async () => {
  const r = await cli(["--only", "chat"]);
  assert.equal(r.code, 0, r.text);
  const last = r.text.trim().split("\n").at(-1);
  assert.ok(last.includes(r.temp), last);
  assert.ok(existsSync(join(r.temp, "svapna-ui-checks/chat-light.png")));
});

test("U4-37 a run that can't start", { timeout: 180_000 }, async () => {
  const none = folder("no-edge");
  const noEdge = await cli(["--only", "chat"], {
    env: {
      PROGRAMFILES: none,
      "PROGRAMFILES(X86)": none,
      LOCALAPPDATA: none,
      HOMEDRIVE: none,
    },
  });
  assert.notEqual(noEdge.code, 0);
  assert.match(noEdge.text, /msedge/);
  assert.doesNotMatch(noEdge.text, /STOPPED BY THE TEST|[Dd]ownloading/);
  const noPackage = await cli(["--only", "chat"], {
    root: tree({ modules: false }),
  });
  assert.notEqual(noPackage.code, 0);
  assert.match(noPackage.text, /playwright-core/);
  const noBuild = await cli(["--only", "chat"], {
    root: tree({ preview: "const (" }),
  });
  assert.notEqual(noBuild.code, 0);
  assert.match(noBuild.text, /preview\.tsx/);
  const option = await cli(["--onyl", "chat"], { ms: 20_000 });
  assert.notEqual(option.code, 0);
  assert.match(option.text, /onyl/);
});

test("U4-38 --only", async () => {
  const r = await run(["good", "good-2", "breaks"], {
    only: ["good", "good-2"],
  });
  assert.equal(r.ok, true, r.lines.join("\n"));
  assert.match(r.lines.at(-1), /2 states/);
  assert.deepEqual([...new Set(r.loads.map((l) => l.state))].sort(), [
    "good",
    "good-2",
  ]);
  seen = undefined;
  for (const only of [["nosuch"], ["good", "nosuch"]]) {
    const wrong = await run(["good"], { only });
    assert.equal(wrong.ok, false);
    assert.match(wrong.lines.join("\n"), /nosuch/);
  }
  assert.equal(seen, undefined, "a page was opened");
  const line = await cli(["--only", "chat,nosuch"], { ms: 20_000 });
  assert.equal(line.code, 1, line.text);
});

test("U4-38 an empty --only", async () => {
  const r = await cli(["--only", ""], { ms: 20_000 });
  assert.doesNotMatch(
    r.text,
    /STOPPED BY THE TEST/,
    "it began to run every state",
  );
  assert.notEqual(r.code, 0);
});

test("U4-39 Edge dies half way", { timeout: 60_000 }, async () => {
  const names = list("slow", 4);
  const going = run(names, { motion: { "motion-a": () => [] } });
  await new Promise((done) => setTimeout(done, 3500));
  const session = await seen.browser.newBrowserCDPSession();
  await session.send("Browser.crash").catch(() => undefined);
  const r = await going;
  assert.equal(r.ok, false);
  for (const name of [...names, "motion-a"]) {
    assert.notEqual(r.fail(name), "", `${name} isn't named`);
  }
});

test("U4-41 shots of each failing look", async () => {
  const r = await run(["good", "look-720x480-doubled", "mends"]);
  const files = readdirSync(r.out);
  const has = (...words) =>
    files.some((f) => words.every((w) => f.includes(w)));
  for (const end of ["top", "end"]) {
    const shot = `look-720x480-doubled-light-720x480-doubled-${end}-FAILED.png`;
    assert.ok(files.includes(shot), files.join());
  }
  assert.ok(has("mends-", "1000x700"), files.join());
  assert.ok(has("good-light") && has("good-dark"), files.join());
});

test("U4-41 a shot of a state that never got ready", async () => {
  const r = await run(["good", "never"], { readyMs: 1500 });
  const files = readdirSync(r.out);
  for (const load of ["wide", "narrow"]) {
    assert.ok(files.includes(`never-${load}-FAILED.png`), files.join());
  }
});

test("U4-41 an error text over two lines", async () => {
  const r = await run(["good", "throws-lines"]);
  assert.match(r.fail("throws-lines"), /first \| line/);
  assert.ok(
    r.lines.every((l) => !l.includes("\n")),
    r.lines.join("\n"),
  );
});

test("U4-51 a file that reads the theme", async () => {
  assert.deepEqual(await themeReaders(), []);
  const app = folder("app");
  const files = {
    "src/tokens.css": "@media (prefers-color-scheme: dark) {}",
    "src/tests/a.test.tsx": 'matchMedia("(prefers-color-scheme: dark)");',
    "src/styles.css": ".a { color: red; }",
    "src/ui/A.tsx": 'matchMedia("(prefers-color-scheme: dark)");',
    "src/b.css": ".b { color-scheme: dark; }",
    "preview/c.ts": 'root.style.colorScheme = "dark";',
  };
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(join(app, file, ".."), { recursive: true });
    writeFileSync(join(app, file), text);
  }
  assert.deepEqual((await themeReaders(app)).sort(), [
    "preview/c.ts",
    "src/b.css",
    "src/ui/A.tsx",
  ]);
  const root = tree({ preview: 'matchMedia("(prefers-color-scheme: dark)");' });
  const r = await cli(["--only", "chat"], { root });
  assert.equal(r.code, 1, r.text);
  assert.match(r.summary, /FAIL preview\/preview\.tsx reads the theme/, r.text);
});

// Checks put in ui-shots.mjs's place for its own; each says when it starts and how many run at that moment.
const PLANTED_SHOTS = `
let now = 0;
const tries = {};
const planted = (name, steps) => ({
  name, s: "chat", w: 1000, h: 700,
  steps: async (page) => {
    now++;
    tries[name] = (tries[name] ?? 0) + 1;
    console.log("RAN " + name + " with " + (now - 1));
    try {
      return await steps(page, tries[name]);
    } finally {
      now--;
    }
  },
});
const crash = async (page) => {
  const cdp = await page.context().newCDPSession(page);
  void cdp.send("Page.crash").catch(() => undefined);
  await page.waitForEvent("crash");
  await page.evaluate(() => 1);
};
SHOTS.splice(0, SHOTS.length,
  planted("crash-once", async (page, n) => (n === 1 ? crash(page) : null) ?? []),
  planted("crash-always", crash),
  planted("fault", async () => ["planted fault"]),
  planted("slow", async (page) => (await page.waitForTimeout(6000), [])),
);
`;

test("U4-56 a feature check whose page crashed is tried once more, alone", async () => {
  const root = tree();
  const file = join(root, "scripts/tests/ui-shots.mjs");
  const text = readFileSync(join(REPO, "scripts/tests/ui-shots.mjs"), "utf8");
  const mark = "const only = values.only";
  assert.equal(text.split(mark).length, 2);
  writeFileSync(
    file,
    text.replace(mark, () => PLANTED_SHOTS + mark),
  );
  const site = await serve(built);
  let r;
  try {
    const url = `http://127.0.0.1:${site.port}`;
    r = await cli(["--url", url, "--pages", "2"], { root, file, ms: 90_000 });
  } finally {
    site.close();
  }
  const ran = (name) =>
    [...r.text.matchAll(new RegExp(`RAN ${name} with (\\d+)`, "g"))].map(
      (m) => m[1],
    );
  assert.equal(r.code, 1, r.text);
  assert.equal(ran("fault").length, 1, "a found fault was tried again");
  assert.equal(ran("slow").length, 1);
  assert.equal(ran("crash-once").length, 2, r.text);
  assert.equal(ran("crash-always").length, 2, r.text);
  assert.equal(ran("crash-once")[1], "0", "not alone");
  assert.equal(ran("crash-always")[1], "0", "not alone");
  assert.match(r.text, /PASS crash-once/);
  assert.match(r.text, /FAIL fault: planted fault/);
  assert.match(r.text, /FAIL crash-always: .*crashed/);
  const last = "4 checks, 2 failed, tried again: ";
  for (const said of [r.text, r.summary]) {
    const names = said.split(last)[1]?.split("\n")[0].trim().split(", ").sort();
    assert.deepEqual(names, ["crash-always", "crash-once"], said);
  }
});

test("U4-48, 49 the built app holds nothing of the checks", async () => {
  const dist = folder("dist");
  const done = spawnSync(
    process.execPath,
    [
      "node_modules/vite/bin/vite.js",
      "build",
      "--outDir",
      dist,
      "--emptyOutDir",
    ],
    { cwd: join(REPO, "app"), encoding: "utf8" },
  );
  assert.equal(done.status, 0, done.stderr);
  const files = readdirSync(dist, {
    recursive: true,
    withFileTypes: true,
  }).filter((f) => f.isFile());
  assert.ok(files.some((f) => f.name.endsWith(".js")));
  for (const f of files) {
    const text = readFileSync(join(f.parentPath, f.name), "latin1");
    for (const word of [
      "playwright",
      "axe-core",
      "svapna preview",
      "dataset.ready",
      "data-ready",
      "gate-card-judge",
    ]) {
      assert.ok(!text.includes(word), `${f.name} holds ${word}`);
    }
  }
});

// Step 2 (AC): the planted pages are in ui-checks-pages/preview/access.js.
const DIALOG = { show: ["OK"] };
const SIZES = ["1000x700", "1440x900", "2560x1440", "720x480"];
const LEFT_OUT = /^LEFT OUT /;
const statesOf = (names) =>
  Object.fromEntries(
    names.map((n) => [
      n,
      /^(dialog|esc|stays|faint-in-dialog)/.test(n) ? DIALOG : GOOD,
    ]),
  );
// Every wanted row has only faults of its own rules, and every other row passes.
async function judged(wanted, passing = [], options = {}) {
  const names = wanted.map(([name]) => name);
  const r = await run(statesOf(["good", ...names, ...passing]), options);
  if (wanted.length > 0) {
    fails(r, wanted);
  }
  const alarms = ["good", ...passing].filter((n) => !r.passed(n));
  assert.deepEqual(
    alarms.map((n) => r.fail(n) || r.alone(n)),
    [],
  );
  return r;
}
// The looks and rules a state's line names.
const looksIn = (line) => [
  ...new Set(
    [
      ...line.matchAll(
        /(\d+x\d+(?: doubled)? (?:light|dark)|\d+ wide, all of it, (?:light|dark)), /g,
      ),
    ].map((m) => m[1]),
  ),
];
const rulesIn = (line) => [
  ...new Set([...line.matchAll(/, ([a-z]+(?:-[a-z]+)*): /g)].map((m) => m[1])),
];
const only = (r, name, ...rules) =>
  assert.deepEqual(rulesIn(r.fail(name)).sort(), rules.sort(), r.fail(name));

test("U4-63 a colour that is too faint fails the command", async () => {
  const root = tree();
  const file = join(root, "app/src/tokens.css");
  const css = readFileSync(file, "utf8");
  assert.ok(css.includes("--muted: #6b6862"));
  writeFileSync(file, css.replace("--muted: #6b6862", "--muted: #b4b4b4"));
  const r = await cli(["--only", "chat"], { root });
  assert.equal(r.code, 1, r.text);
  assert.match(
    r.summary,
    /FAIL colours: --muted on --bg in light is 2\.07:1, not 4\.5:1/,
  );
});

test("U4-64 text that is too faint as drawn", async () => {
  const faint = [
    "faint",
    "faint-just",
    "faint-half",
    "faint-far",
    "faint-in-dialog",
    "large-too-small",
  ];
  const r = await judged(
    faint.map((n) => [n, "color-contrast: p: "]),
    ["large-enough"],
  );
  for (const name of faint) {
    only(r, name, "color-contrast");
  }
  assert.match(r.fail("faint-far"), /^[^,]*: (720|1000) wide, all of it, /);
});

test("U4-65 every look is checked", async () => {
  const at = SIZES.map((s) => `faint-look-on-${s}`);
  const r = await judged([
    ...at.map((n) => [n, "color-contrast: p: "]),
    ["faint-dark", "color-contrast: p: "],
    ["faint-light", "color-contrast: p: "],
    ["faint-far", "color-contrast: p: "],
  ]);
  for (const size of SIZES) {
    assert.deepEqual(looksIn(r.fail(`faint-look-on-${size}`)), [
      `${size} light`,
    ]);
  }
  assert.deepEqual(looksIn(r.fail("faint-dark")).sort(), [
    "1000 wide, all of it, dark",
    "720 wide, all of it, dark",
  ]);
  assert.doesNotMatch(r.fail("faint-light"), / dark, /);
  const far = r.fail("faint-far");
  assert.deepEqual(rulesIn(far), ["color-contrast"]);
  assert.match(far, /and 1 more$/);
  assert.equal(looksIn(far).length, 3);
});

test("U4-66 a control without a name", async () => {
  const rows = {
    "name-none": "button-name",
    "name-icon": "button-name",
    "name-field": "label",
    "name-choice": "select-name",
    "name-tick": "label",
    "name-link": "link-name",
    "name-picture": "image-alt",
  };
  const r = await judged(Object.entries(rows), ["name-label"]);
  for (const [name, rule] of Object.entries(rows)) {
    only(r, name, rule);
  }
});

test("U4-67 roles and states", async () => {
  const rows = {
    "role-none": "aria-roles",
    "state-none": "aria-valid-attr",
    "state-wrong": "aria-valid-attr-value",
    "state-missing": "aria-required-attr",
    "role-alone": "aria-required-parent",
    "hidden-button": "aria-hidden-focus",
  };
  const r = await judged(Object.entries(rows));
  for (const [name, rule] of Object.entries(rows)) {
    only(r, name, rule);
  }
});

test("U4-68 only WCAG 2.1 A and AA", async () => {
  await judged(
    [],
    ["advice-heading", "advice-tiny", "advice-disabled", "advice-hidden"],
  );
});

test("U4-69 what can't be decided is listed", async () => {
  const r = await run(["good", "unsure"]);
  assert.equal(r.ok, true, r.lines.join("\n"));
  const unsure = (from) => from.lines.filter((l) => l.startsWith("UNSURE"));
  assert.equal(unsure(r).length, 1, r.lines.join("\n"));
  assert.match(unsure(r)[0], /^UNSURE unsure, color-contrast: p: /);
  assert.equal(triesOf(r, "unsure"), 1);
  const both = await judged([["unsure-and-none", "button-name: "]]);
  only(both, "unsure-and-none", "button-name");
  assert.equal(unsure(both).length, 1);
  const good = await run(["good"]);
  assert.deepEqual(unsure(good), []);
});

test("U4-70 the content policy stays as strict", async () => {
  const r = await judged([
    ["name-none", "button-name: "],
    ["no-axe", "stopped: "],
  ]);
  assert.match(r.fail("no-axe"), /axe/);
  const text = readFileSync(join(import.meta.dirname, "ui-checks.mjs"), "utf8");
  assert.doesNotMatch(text, /bypassCSP|setBypassCSP/);
});

test("U4-71 a look moves no focus", async () => {
  const r = await run(["good", "logs-focus"]);
  fails(r, [["logs-focus", "focus moved in a walk"]]);
  assert.doesNotMatch(r.fail("logs-focus"), /in a look/);
  const watched = await run(["logs-looks"]);
  assert.equal(watched.ok, true, watched.lines.join("\n"));
});

test("U4-72 a page with one of each raises no alarm", async () => {
  await judged([], ["all-kinds"]);
});

test("U4-73 a wrong order", async () => {
  const r = await judged([
    ["order-swapped", 'tab-order: button "Three" came, button "Two" was due'],
    ["order-middle", 'tab-order: button "Two" came, button "New chat" was due'],
    [
      "order-wraps-late",
      'tab-order: button "Two" came again, button "New chat" was due',
    ],
  ]);
  for (const name of ["order-swapped", "order-middle", "order-wraps-late"]) {
    only(r, name, "tab-order");
  }
});

test("U4-74 a stop reached twice or never", async () => {
  const r = await judged([
    ["order-skips", 'tab-order: button "Three" came, button "Two" was due'],
    ["order-back-once", 'tab-order: button "One" came again, pre '],
    ["order-no-focus", `tab-order: div "Press" can't be reached`],
    [
      "order-nothing",
      'tab-order: the focus went to nothing, button "Two" was due',
    ],
  ]);
  for (const name of ["order-skips", "order-back-once", "order-no-focus"]) {
    only(r, name, "tab-order");
  }
});

test("a group of lines that the arrow keys go through is one stop", async () => {
  const r = await judged(
    [
      ["moved-none", 'tab-order: div.moved "OakElmAsh" has 0 stops, not one'],
      ["moved-two", 'tab-order: div.moved "OakElmAsh" has 2 stops, not one'],
    ],
    ["moved-one"],
  );
  for (const name of ["moved-none", "moved-two"]) {
    only(r, name, "tab-order");
  }
});

test("U4-97 a scrolling box that Tab jumps over", async () => {
  const r = await judged([
    ["scroll-box-skipped", 'tab-order: button "Far down" came, pre '],
  ]);
  only(r, "scroll-box-skipped", "tab-order");
});

test("U4-97 a scrolling box taken out of the order", async () => {
  await judged([["scroll-box-off", /tab-order: .*pre /]]);
});

test("U4-98 what is left out, and only that", async () => {
  const r = await judged(
    [["name-other", "label-content-name-mismatch: "]],
    ["name-other-row"],
  );
  only(r, "name-other", "label-content-name-mismatch");
  assert.deepEqual(
    r.lines.filter((l) => LEFT_OUT.test(l)).map((l) => l.split(": ")[0]),
    [
      "LEFT OUT scrollable-region-focusable",
      'LEFT OUT label-content-name-mismatch on [role="treeitem"]',
    ],
  );
  for (const line of r.lines.filter((l) => LEFT_OUT.test(l))) {
    assert.match(line, /: \S.{10,}$/);
  }
});

test("U4-75, 77 a trap", async () => {
  const r = await judged(
    [
      ["trap-field", 'tab-trap: the focus stays on textarea "Message"'],
      ["trap-two", 'tab-trap: the focus goes round at button "Two"'],
      ["trap-last", 'tab-trap: the focus stays on button.send "Send"'],
      ["trap-nothing-after", "tab-order: the focus went to nothing"],
    ],
    ["mode-key"],
  );
  for (const name of ["trap-field", "trap-two", "trap-last"]) {
    only(r, name, "tab-trap");
  }
});

test("U4-76 one stop for a group", async () => {
  const r = await judged(
    [
      ["tree-all", 'tab-order: ul "Trees" has 3 stops, not one'],
      ["tree-no-row", 'tab-order: ul "Trees" has 0 stops, not one'],
      [
        "group-skipped",
        'tab-order: button "After" came, input "size yes" was due',
      ],
    ],
    ["group-picked", "group-none", "group-two", "group-disabled", "tree-one"],
  );
  for (const name of ["tree-all", "tree-no-row", "group-skipped"]) {
    only(r, name, "tab-order");
  }
});

test("U4-76 a list worked from a text field", async () => {
  const none = 'tab-order: div.trees "Trees" has 0 stops, not one';
  const r = await judged(
    [
      ["list-typed-alone", none],
      ["list-typed-undeclared", none],
      ["list-typed-off", none],
      ["list-typed-all", 'tab-order: div.trees "Trees" has 3 stops, not one'],
    ],
    ["list-typed"],
  );
  for (const name of ["list-typed-undeclared", "list-typed-all"]) {
    only(r, name, "tab-order");
  }
});

test("U4-78 focus out of view", async () => {
  const r = await judged([
    ["view-off", 'tab-view: button.off-below "Two" is out of view'],
    ["view-cut", 'tab-view: button "Cut" is '],
    ["view-under", 'tab-view: button "Two" is under div.bar'],
    ["view-clear", `tab-view: button "Two" can't be seen`],
  ]);
  for (const name of ["view-off", "view-cut", "view-under", "view-clear"]) {
    only(r, name, "tab-view");
  }
});

test("U4-78 a control half under a bar", async () => {
  await judged([["view-half", /tab-(view|ring): button "Two"/]]);
});

test("U4-79 the ring", async () => {
  const r = await judged([
    ["ring-none", 'tab-ring: button.no-ring "Two" has no ring'],
    ["ring-same", 'tab-ring: button.same-ring "Two": a ring of 1.0:1'],
    ["ring-cut", 'tab-ring: button "Cut": its ring is cut off by div'],
    ["ring-edge", 'tab-ring: button.at-edge "Edge": its ring is cut off by'],
    ["ring-dark", 'tab-ring: button.no-ring-dark "Two" has no ring'],
  ]);
  for (const name of ["ring-none", "ring-same", "ring-cut", "ring-edge"]) {
    only(r, name, "tab-ring");
  }
  assert.deepEqual(looksIn(r.fail("ring-dark")), ["1440x900 dark"]);
});

test("U4-79 a clear outline is no ring", async () => {
  await judged([["ring-clear", 'tab-ring: button.clear-ring "Two"']]);
});

test("U4-79 a ring cut off on every side by a box of the control's size", async () => {
  await judged([["ring-hugged", 'tab-ring: button "Hugged"']]);
});

test("U4-79 a control too tall for its scroller, and one an outer box cuts", async () => {
  const cut = 'tab-ring: button "Outer": its ring is cut off by div.outer-box';
  const r = await judged([["ring-outer", cut]], ["ring-tall"]);
  only(r, "ring-outer", "tab-ring");
});

test("U4-79 an outline that is there without the focus too", async () => {
  await judged([
    ["ring-always", 'tab-ring: button.always-ringed "Two"'],
    ["ring-around-always", 'tab-ring: button.no-ring "Inside"'],
  ]);
});

test("U4-80 rings drawn in other ways", async () => {
  await judged(
    [["ring-box-still", 'tab-ring: button.no-ring "Boxed" has no ring']],
    ["ring-inside", "ring-row", "ring-box"],
  );
});

test("U4-81 an open dialog holds the keyboard", async () => {
  await judged(
    [
      ["dialog-leaks", "tab-dialog: Tab leaves it for "],
      ["dialog-skips", 'tab-order: button "Cancel" came, button "Later" was'],
    ],
    ["dialog-one", "dialog-two", "dialog-three"],
  );
});

test("U4-82, 83 Esc and a dialog", async () => {
  const r = await judged(
    [
      ["esc-dead", "tab-dialog: Esc doesn't close it"],
      ["esc-lost", "tab-dialog: after Esc the focus is on nothing"],
      ["esc-off", "tab-dialog: after Esc the focus is on button.off-below"],
      ["esc-both", "tab-dialog: Esc closes the one under it too"],
      ["stays-closes", "tab-dialog: Esc closes it or takes its focus away"],
      ["stays-loses", "tab-dialog: Esc closes it or takes its focus away"],
    ],
    ["esc-box", "esc-heading", "stays-open"],
  );
  for (const name of ["esc-dead", "esc-lost", "esc-off", "stays-closes"]) {
    only(r, name, "tab-dialog");
  }
});

test("U4-84 the slid-over sidebar", async () => {
  const rows = [
    ["side-leaks", "tab-dialog: Tab leaves it for "],
    ["side-status", 'tab-dialog: Tab leaves it for button.inner-ring "Details'],
    ["side-esc-dead", "tab-dialog: Esc doesn't close it"],
    ["side-lost", "tab-dialog: after Esc the focus is on nothing"],
    ["side-other", 'button.send "Send", not on its button'],
    ["side-none", "tab-dialog: no button shows the sidebar"],
    ["side-shut", "tab-dialog: the sidebar doesn't open"],
  ];
  const r = await judged(rows);
  for (const [name] of rows) {
    only(r, name, "tab-dialog");
    assert.deepEqual(looksIn(r.fail(name)), ["720x480 light"]);
  }
});

test("U4-85 a positive tabindex", async () => {
  const r = await judged([
    [
      "index-third",
      'tab-index: button "Three" has a tabindex of 3',
      "tab-order: ",
    ],
    ["index-first", 'tab-index: button "New chat" has a tabindex of 1'],
  ]);
  only(r, "index-first", "tab-index");
});

test("U4-86 a long chat", async () => {
  const r = await judged(
    [
      [
        "long-list-skips",
        'tab-order: button "Row 6" came, button "Row 5" was due',
      ],
    ],
    ["long-list"],
  );
  only(r, "long-list-skips", "tab-order");
});

// B2 TB6: a long list is one stop, so nothing is left out of the walk; New chat is stop 1, so row 59 is stop 60.
test("U4-99 every stop is walked, and more than 150 fail", async () => {
  const r = await judged(
    [
      ["stops-151", "tab-trap: no end after 150 stops"],
      ["row-60-no-ring", 'tab-ring: button.no-ring "Row 60"'],
      ["row-100-no-ring", 'tab-ring: button.no-ring "Row 100"'],
      ["row-100-same-ring", 'tab-ring: button.same-ring "Row 100"'],
      ["row-100-see-through", 'tab-view: button.see-through "Row 100"'],
      ["stops-first", "tab-ring: ", "New chat"],
    ],
    ["stops-150"],
  );
  only(r, "stops-151", "tab-trap");
  assert.ok(!r.lines.some((l) => l.startsWith("CUT ")));
});

test("U4-99 a list that arrows move through is one stop, however long", async () => {
  const r = await judged([], ["one-stop-200"]);
  assert.ok(r.passed("one-stop-200"), r.fail("one-stop-200"));
});

test("U4-87 every size, on a fresh load", async () => {
  const at = (kind) => SIZES.map((s) => `${kind}-look-on-${s}`);
  const r = await judged([
    ...at("trap").map((n) => [n, "tab-trap: the focus stays on textarea"]),
    ...at("ring").map((n) => [n, 'tab-ring: button.send.no-ring "Send"']),
  ]);
  for (const size of SIZES) {
    const look = `${size} ${size === "1440x900" ? "dark" : "light"}`;
    for (const kind of ["trap", "ring"]) {
      assert.deepEqual(looksIn(r.fail(`${kind}-look-on-${size}`)), [look]);
    }
  }
});

test("U4-88 the walk always ends", async () => {
  const start = Date.now();
  await judged([
    ["grows", "tab-trap: no end after 150 stops"],
    ["vanishes", "tab-order: "],
  ]);
  assert.ok(Date.now() - start < 120_000);
});

const except = (state, rule, reason = "24 Dec, planted") => ({
  state,
  rule,
  reason,
});
const excusedBy = (r) => r.lines.filter((l) => l.startsWith("EXCUSED"));

test("U4-89 an exception excuses its own fault only", async () => {
  const one = await run(["good", "name-none"], {
    exceptions: [except("name-none", "button-name")],
  });
  assert.equal(one.ok, true, one.lines.join("\n"));
  assert.equal(excusedBy(one).length, 1);
  assert.match(
    excusedBy(one)[0],
    /^EXCUSED name-none, button-name, since 24 Dec, planted: .*button/,
  );
  assert.equal(triesOf(one, "name-none"), 1);
  const both = ["many-faults", "many-faults&n=1"];
  const r = await run(["good", "ring-none", "name-none", ...both], {
    exceptions: [
      except("ring-none", "tab-ring"),
      except("many-faults", "button-name"),
    ],
  });
  fails(r, [
    ["name-none", "button-name: "],
    ["many-faults", "color-contrast: ", "tab-ring: ", "console error: "],
    ["many-faults&n=1", "button-name: "],
  ]);
  assert.doesNotMatch(r.fail("many-faults"), /button-name/);
  assert.ok(r.passed("ring-none"), r.fail("ring-none"));
  assert.equal(excusedBy(r).length, 2);
});

test("U4-90 a wrong entry stops the run before a page opens", async () => {
  seen = undefined;
  const rows = [
    [except("good", "button-name", " "), /no reason/],
    [except("good", ""), /no rule/],
    [except("nosuch", "button-name"), /"nosuch".*no such state/],
    [except("*", "button-name"), /no such state/],
  ];
  for (const [entry, words] of rows) {
    const r = await run(["good"], { exceptions: [entry] });
    assert.equal(r.ok, false);
    assert.match(r.lines.join("\n"), words);
  }
  const elsewhere = await run(["good", "good-2"], {
    only: ["good"],
    exceptions: [except("nosuch", "button-name")],
  });
  assert.equal(elsewhere.ok, false);
  assert.equal(seen, undefined, "a page was opened");
});

const stale = (state, rule) =>
  `FAIL exception for ${state}, ${rule}: no such fault, so stale`;

test("U4-91 a stale exception", async () => {
  const states = ["good", "name-none", "faint-dark"];
  for (const [state, rule] of [
    ["good", "button-name"],
    ["good", "buton-name"],
    ["good", "console error"],
  ]) {
    const r = await run(states.slice(0, 1), {
      exceptions: [except(state, rule)],
    });
    assert.equal(r.ok, false);
    assert.ok(r.lines.includes(stale(state, rule)), r.lines.join("\n"));
  }
  const r = await run(states, {
    exceptions: [
      except("name-none", "color-contrast"),
      except("faint-dark", "color-contrast"),
    ],
  });
  assert.ok(r.lines.includes(stale("name-none", "color-contrast")));
  assert.match(r.fail("name-none"), /button-name: /);
  assert.ok(r.passed("faint-dark"), r.fail("faint-dark"));
  assert.equal(r.lines.filter((l) => l.includes("stale")).length, 1);
});

test("U4-92 an exception for a state that wasn't looked at", async () => {
  const other = await run(["good", "name-none"], {
    only: ["good"],
    exceptions: [except("name-none", "button-name")],
  });
  assert.equal(other.ok, true, other.lines.join("\n"));
  assert.doesNotMatch(other.lines.join("\n"), /name-none/);
  const own = await run(["good", "name-none"], {
    only: ["good"],
    exceptions: [except("good", "button-name")],
  });
  assert.equal(own.ok, false);
  assert.ok(own.lines.includes(stale("good", "button-name")));
  const never = await run(["good", "never"], {
    readyMs: 1500,
    exceptions: [except("never", "button-name")],
  });
  assert.match(never.fail("never"), /not ready/);
  const late = await run(["slow", "slow&n=1"], {
    deadlineMs: 2000,
    exceptions: [except("slow&n=1", "button-name")],
  });
  assert.match(late.fail("slow&n=1"), /not run/);
  for (const r of [never, late]) {
    assert.doesNotMatch(r.lines.join("\n"), /stale/);
  }
});

test("U4-93 the command reads the exceptions file", async () => {
  const root = tree();
  const file = join(root, "scripts/tests/ui-exceptions.json");
  writeFileSync(file, JSON.stringify([except("chat", "button-name")]));
  const r = await cli(["--only", "chat"], { root });
  assert.equal(r.code, 1, r.text);
  assert.ok(r.summary.includes(stale("chat", "button-name")), r.text);
  rmSync(file);
  const none = await cli(["--only", "chat"], { root });
  assert.notEqual(none.code, 0);
  assert.match(none.text, /ui-exceptions\.json/);
});

test("U4-95 accessibility faults and the second try", async () => {
  const once = await run(["good", "heals-trap"]);
  assert.equal(once.ok, true, once.lines.join("\n"));
  assert.match(once.alone("heals-trap"), /tab-trap: /);
  assert.equal(triesOf(once, "heals-trap"), 2);
  const names = list("name-none", 6);
  const six = await run(["good", ...names]);
  for (const name of names) {
    assert.match(six.fail(name), /button-name: /);
    assert.equal(triesOf(six, name), 1);
  }
});

test("U4-96 a fault can't hide behind others", async () => {
  const r = await judged([
    [
      "many-faults",
      "console error: planted among others",
      'tab-ring: button.no-ring "Two" has no ring',
      "color-contrast: p: ",
      "button-name: ",
    ],
  ]);
  const files = readdirSync(r.out).filter((f) => f.endsWith("-FAILED.png"));
  assert.ok(
    files.some((f) => f.startsWith("many-faults")),
    files.join(),
  );
});

// A waiting card's long command with the focus: its height, four of its lines, and whether its middle and both ends are in view.
function commandBox(max) {
  const box = document.querySelector(".ask-card:has(.ask-foot) .ask-block");
  box.style.maxHeight = max;
  box.focus();
  const r = box.getBoundingClientRect();
  const x = r.left + r.width / 2;
  return {
    height: Math.round(r.height),
    four: Math.round(4 * parseFloat(getComputedStyle(box).lineHeight)),
    whole: [r.top + 3, r.top + r.height / 2, r.bottom - 3].every((y) =>
      box.contains(document.elementFromPoint(x, y)),
    ),
  };
}

test("U4-121 the command box fits above the pinned buttons, and no smaller than it must", async () => {
  await withSite(built, async (browser, url) => {
    const at = async (width, height, px, max = "") => {
      const page = await browser.newPage({ viewport: { width, height } });
      await page.goto(`${url}ask-tall`);
      await page.waitForSelector("html[data-ready]", { state: "attached" });
      await page.evaluate((size) => {
        document.documentElement.style.fontSize = `${size}px`;
      }, px);
      await page.waitForTimeout(500);
      const box = await page.evaluate(commandBox, max);
      await page.close();
      return box;
    };
    for (const [width, height, px, tall] of [
      [1440, 900, 14, true],
      [1000, 700, 14, true],
      [720, 480, 14, false],
      [1000, 700, 28, false],
      [720, 480, 28, false],
    ]) {
      const box = await at(width, height, px);
      const where = `${width}x${height}, ${px} px: ${JSON.stringify(box)}`;
      assert.ok(box.whole, where);
      assert.equal(box.height === 320, tall, where);
      assert.ok(box.height >= box.four && box.height <= 320, where);
    }
    assert.equal((await at(720, 480, 14, "320px")).whole, false);
  });
});

const LAYOUTS = [
  [1440, 900, 14],
  [1000, 700, 14],
  [720, 480, 14],
  [1000, 700, 28],
  [720, 480, 28],
];

// Runs `look` in the page of a state at every size, and hands its answer to `judge`.
async function laidOut(states, look, judge, settled = () => true) {
  await withSite(built, async (browser, url) => {
    for (const state of states) {
      for (const [width, height, px] of LAYOUTS) {
        const page = await browser.newPage({ viewport: { width, height } });
        await page.addInitScript((size) => {
          document.addEventListener("readystatechange", () => {
            document.documentElement.style.fontSize = `${size}px`;
          });
        }, px);
        await page.goto(`${url}${state}`);
        await page.waitForSelector("html[data-ready]", { state: "attached" });
        await page.waitForTimeout(500);
        await page
          .waitForFunction(settled, null, { timeout: 10_000 })
          .catch(() => undefined);
        const at = await page.evaluate(look);
        await page.close();
        judge(
          at,
          `${state}, ${width}x${height}, ${px} px: ${JSON.stringify(at)}`,
        );
      }
    }
  });
}

test("T-B2-39 the find bar is one line above the chat and covers nothing", async () => {
  await laidOut(
    ["find", "find-code", "find-result"],
    () => {
      const box = (s) => document.querySelector(s).getBoundingClientRect();
      const parts = [
        ...document.querySelectorAll(
          ".find-bar input, .find-bar .find-count, .find-bar button",
        ),
      ].map((el) => el.getBoundingClientRect());
      const pane = box(".rows");
      const now = document
        .querySelector(".find-boxes > div")
        ?.getBoundingClientRect();
      return {
        parts: parts.length,
        oneLine:
          Math.max(...parts.map((r) => r.top)) <
          Math.min(...parts.map((r) => r.bottom)),
        inside: parts.every((r) => r.left >= 0 && r.right <= innerWidth),
        above: box(".find-place").bottom <= pane.top + 1,
        now:
          now !== undefined && now.bottom > pane.top && now.top < pane.bottom,
        marks: CSS.highlights.get("find-now")?.size ?? 0,
      };
    },
    (at, where) => {
      assert.deepEqual(
        at,
        {
          parts: 5,
          oneLine: true,
          inside: true,
          above: true,
          now: true,
          marks: 1,
        },
        where,
      );
    },
    () => document.querySelector(".find-boxes > div") !== null,
  );
});

test("T-B2-51 the search page has its box and first rows in view, and nothing wider than the page", async () => {
  await laidOut(
    ["search", "search-many"],
    () => {
      const page = document.querySelector(".search-page");
      const seen = page.getBoundingClientRect();
      const rects = (s) =>
        [...page.querySelectorAll(s)].map((el) => el.getBoundingClientRect());
      const input = rects("input")[0];
      return {
        top: page.scrollTop,
        input: input.top >= seen.top && input.bottom <= seen.bottom,
        rows: rects(".search-chat, .search-line").filter(
          (r) => r.top >= seen.top && r.bottom <= seen.bottom,
        ).length,
        wide: page.scrollWidth > page.clientWidth,
      };
    },
    (at, where) => {
      assert.ok(at.top === 0 && at.input && !at.wide, where);
      assert.ok(at.rows >= 2, where);
    },
  );
});

test("T-B2-67 the file list has a place of its own, with whole names", async () => {
  await laidOut(
    ["files", "files-one", "files-cut", "files-card"],
    () => {
      const list = document.querySelector(".file-list");
      const at = list.getBoundingClientRect();
      const box = document
        .querySelector(".composer textarea")
        .getBoundingClientRect();
      const pane = document.querySelector(".rows").getBoundingClientRect();
      const rows = [...list.querySelectorAll(".file-row")];
      const whole = rows.filter((row) => {
        const r = row.getBoundingClientRect();
        return r.top >= at.top - 1 && r.bottom <= at.bottom + 1;
      });
      const cut = (el) => el.scrollWidth > el.clientWidth + 1;
      return {
        rows: rows.length,
        whole: whole.length,
        box: box.top >= at.bottom - 1 && box.bottom <= innerHeight,
        above: pane.bottom <= at.top + 1,
        scrolls: list.scrollWidth <= list.clientWidth + 1,
        names: rows.every((row) => {
          const name = row.querySelector(".file-name");
          const folder = row.querySelector(".file-folder");
          return (
            !cut(name) ||
            folder.textContent === "" ||
            folder.getBoundingClientRect().width > 0
          );
        }),
        bar: getComputedStyle(
          list.querySelector('.file-row[aria-selected="true"]'),
        ).boxShadow,
        half: [...document.querySelectorAll(".rows [data-card] button")].some(
          (el) => {
            const r = el.getBoundingClientRect();
            return r.top < pane.bottom - 1 && r.bottom > pane.bottom + 1;
          },
        ),
      };
    },
    (at, where) => {
      assert.ok(at.box && at.above && at.scrolls && at.names, where);
      assert.ok(at.whole >= Math.min(at.rows, 3), where);
      assert.notEqual(at.bar, "none", where);
      assert.equal(at.half, false, where);
    },
  );
});
