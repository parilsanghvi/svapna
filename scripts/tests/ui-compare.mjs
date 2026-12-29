// UI-3 (U3-01, U3-02, U3-18 to U3-20, U3-23, U3-36): a tip against its base commit. Start Vite on app/ of both, then: node ui-compare.mjs --playwright <dir> --base <url> --tip <url> --from <commit> [--dist <built app>]
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    playwright: { type: "string" },
    base: { type: "string" },
    tip: { type: "string" },
    from: { type: "string" },
    dist: { type: "string" },
    only: { type: "string", default: "" },
  },
});

const git = (...args) =>
  execFileSync("git", args, {
    cwd: import.meta.dirname,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });

// UI-3 SP6, N4, WL (U3-18, U3-19): the app's reach and its words, from both commits' files.
function sources() {
  const wrong = [];
  const root = git("rev-parse", "--show-toplevel").trim();
  const at = (ref) => {
    const show = (path) => git("-C", root, "show", `${ref}:${path}`);
    const find = (pattern, ...paths) => {
      try {
        return git("-C", root, "grep", "-hE", pattern, ref, "--", ...paths);
      } catch (e) {
        if (e.status === 1) {
          return "";
        }
        throw e;
      }
    };
    const types = show("app/src/relay/types.ts");
    const { dependencies, devDependencies } = JSON.parse(
      show("app/package.json"),
    );
    return {
      methods: /ALLOWED_METHODS = \[[^\]]*\]/.exec(types)?.[0],
      commands: /generate_handler!\s*\[[^\]]*\]/.exec(
        show("app/src-tauri/src/lib.rs"),
      )?.[0],
      storage: find(
        "localStorage|sessionStorage|indexedDB|document\\.cookie",
        "app/src",
        ":!app/src/tests",
      ),
      packages: JSON.stringify({ dependencies, devDependencies }),
      copy: show("app/src/model/copy.ts").split("\n"),
    };
  };
  if (values.dist !== undefined) {
    const name = "lucide-license.txt";
    const built = readFileSync(join(values.dist, name), "utf8");
    if (built !== readFileSync(join(root, "app/public", name), "utf8")) {
      wrong.push(`the built ${name} is not the source's`);
    }
  }
  const [base, tip] = [at(values.from), at("HEAD")];
  for (const part of ["methods", "commands", "storage", "packages"]) {
    if (base[part] === undefined || base[part] !== tip[part]) {
      wrong.push(`${part}: ${base[part]} became ${tip[part]}`);
    }
  }
  const left = [...tip.copy];
  for (const line of base.copy) {
    const i = left.indexOf(line);
    if (i < 0) {
      wrong.push(`copy.ts lost: ${line.trim()}`);
    } else {
      left.splice(i, 1);
    }
  }
  return wrong;
}

// IC1's signs, which UI-3 hides from a screen reader or draws as icons.
const SIGN = /^[▸▾✓×⚙⋯◧]\s*/u;
const ONLY_SIGN = /^[▸▾✓×⚙⋯◧+]$/u;

const press = (name, at = 0) => ({
  name: `${name} ${at}`,
  run: async (page) => {
    const look = () =>
      page.evaluateHandle(
        ([want, i]) => {
          const all = [...document.querySelectorAll("button")].filter((b) => {
            const label = b.getAttribute("aria-label") ?? b.textContent;
            const said = label.trim().replace(/^[▸▾✓×⚙⋯◧]\s*/u, "");
            return want.endsWith("…")
              ? said.startsWith(want.slice(0, -1))
              : said === want;
          });
          return all[i] ?? null;
        },
        [name, at],
      );
    let button = (await look()).asElement();
    if (button === null) {
      // The rows far from the view aren't drawn, so look again from the top.
      await page.evaluate(() => {
        document.querySelector(".rows")?.scrollTo(0, 0);
      });
      await page.waitForTimeout(300);
      button = (await look()).asElement();
    }
    if (button === null) {
      throw new Error(`no button ${name} ${at}`);
    }
    await button.focus();
    await page.keyboard.press("Enter");
  },
});
const keys = (key) => ({ name: key, run: (page) => page.keyboard.press(key) });
// Each state, and what is done in it by key; a tree is taken before and after.
const STATES = {
  settings: [
    press("Move down", 0),
    press("Add", 0),
    press("Save", 1),
    press("Remove", 1),
    press("Remove", 3),
    press("Add", 2),
    press("Discard changes"),
    press("Remove", 8),
    keys("Escape"),
  ],
  "settings-auto": [],
  "settings-held": [],
  "settings-held-60": [],
  "settings-held-2": [],
  "settings-unreadable": [],
  form: [
    press("Edit", 0),
    press("Edit", 3),
    press("Add your own", 0),
    press("Add your own", 2),
    press("Remove", 0),
    press("Tick all"),
    press("More settings"),
    press("Skip"),
    keys("Escape"),
  ],
  "form-again": [press("Remove", 0), press("Edit", 0), press("Close")],
  chat: [
    press("More for svapna"),
    keys("Escape"),
    press("Ask"),
    keys("ArrowDown"),
    keys("Escape"),
    press("Allow once Y"),
    press("Details"),
  ],
  shell: [press("Deny N")],
  "check-ask": [press("Allow once Y")],
  init: [press("No N")],
  running: [press("Remove"), press("Stop")],
  stopped: [],
  table: [
    press("Discard"),
    keys("Escape"),
    press("Discard"),
    press("Cancel"),
    press("Read 1 file, Searched once"),
  ],
  notices: [press("Acknowledge"), press("Dismiss")],
  "many-notices": [press("Copy"), press("Dismiss")],
  empty: [],
  deleted: [],
  held: [press("Open settings")],
  installing: [],
  installed: [press("Details")],
  setup: [press("Skip")],
  "setup-waiting": [],
  onboarding: [press("Stop")],
  "onboarding-limit": [],
  draft: [press("Review the draft")],
  gate: [],
  "gate-judge": [],
  "gate-card": [press("Keep working")],
  "gate-card-far": [press("The checks still fail…")],
  "gate-strip": [
    press("Tests passed…"),
    press("Tests passed…"),
    press("Usage"),
    press("Tests not run…"),
  ],
  review: [press("Tests and check config…"), press("Keep in the private copy")],
  "review-inspect": [],
  "review-open": [press("Bring back")],
  "review-whole": [],
  "review-failed": [],
  "review-running": [],
  "review-folded": [],
  "review-left-out": [],
  delete: [press("Cancel")],
  key: [press("Save key"), keys("Escape")],
  died: [],
  "connect-error": [press("Try again")],
  "project-question": [keys("Escape")],
  "auto-notice": [press("Not now")],
};

// U3-20, U3-23: the dialogs and the live permission card keep their place and look, light and dark.
const LOOKS = {
  chat: "[data-ask-live]",
  shell: "[data-ask-live]",
  "check-ask": "[data-ask-live]",
  init: "[data-ask-live]",
  delete: "dialog[open]",
  key: "dialog[open]",
  died: "dialog[open]",
  "connect-error": "dialog[open]",
  "project-question": "dialog[open]",
  "auto-notice": "dialog[open]",
};

function lookOf(selector) {
  const root = document.querySelector(selector);
  if (root === null) {
    return [];
  }
  return [root, ...root.querySelectorAll("h2, p, button, input, pre")].map(
    (el) => {
      const { left, top, width, height } = el.getBoundingClientRect();
      const css = getComputedStyle(el);
      const look = [
        "border-top",
        "border-right",
        "border-bottom",
        "border-left",
        "border-radius",
        "box-shadow",
        "padding",
        "color",
        "background-color",
        "font-size",
        "font-weight",
      ].map((k) => css.getPropertyValue(k));
      return {
        what: `${el.tagName} ${el.textContent.slice(0, 30)}`,
        box: [left, top, width, height],
        look: look.join(" | "),
      };
    },
  );
}

async function looks(browser, url, state, colorScheme) {
  const context = await browser.newContext({
    viewport: { width: 1440, height: 900 },
    colorScheme,
    locale: "en-GB",
    timezoneId: "UTC",
  });
  const page = await context.newPage();
  await page.goto(`${url}/preview/index.html?s=${state}`);
  await page.locator(LOOKS[state]).waitFor();
  await page.waitForTimeout(900);
  const got = await page.evaluate(lookOf, LOOKS[state]);
  await context.close();
  return got;
}

function sameLook(base, tip) {
  if (base.length === 0 || base.length !== tip.length) {
    return [`${base.length} elements at base, ${tip.length} at tip`];
  }
  return base.flatMap((b, i) => {
    const t = tip[i];
    const moved = b.box.some((v, k) => Math.abs(v - t.box[k]) > 1);
    return b.what === t.what && b.look === t.look && !moved
      ? []
      : [
          `${b.what}:\n    base ${b.box} ${b.look}\n    tip  ${t.box} ${t.look}`,
        ];
  });
}

// What a screen reader is given, in order. A paragraph and a plain box read the same, so only their text counts.
async function heard(cdp) {
  const { nodes } = await cdp.send("Accessibility.getFullAXTree");
  const byId = new Map(nodes.map((n) => [n.nodeId, n]));
  const skipped = ["paragraph", "generic", "none", "InlineTextBox"];
  const lines = [];
  const walk = (node, group) => {
    const role = node.role?.value ?? "";
    let inside = group;
    if (!node.ignored && !skipped.includes(role)) {
      const name = (node.name?.value ?? "").replace(SIGN, "").trim();
      const states = (node.properties ?? [])
        .filter((p) => !["url", "labelledby", "describedby"].includes(p.name))
        .map((p) => `${p.name}=${p.value.value ?? ""}`)
        .sort();
      const text = role === "StaticText";
      const sign = text && ONLY_SIGN.test((node.name?.value ?? "").trim());
      if (sign || (text && name === "")) {
        return;
      }
      lines.push(
        [
          role,
          name,
          node.description?.value ?? "",
          node.value?.value ?? "",
          states.join(" "),
          text ? "" : `in ${group}`,
        ].join(" | "),
      );
      if (["group", "radiogroup", "form", "region"].includes(role)) {
        inside = `${role} ${name}`;
      }
    }
    for (const id of node.childIds ?? []) {
      const child = byId.get(id);
      if (child !== undefined) {
        walk(child, inside);
      }
    }
  };
  walk(nodes[0], "");
  return lines;
}

const focused = (page) =>
  page.evaluate(() => {
    const el = document.activeElement;
    if (el === null || el === document.body) {
      return "body";
    }
    const label =
      el.getAttribute("aria-label") ??
      el.labels?.[0]?.textContent ??
      el.textContent;
    const same = [
      ...document.querySelectorAll("button, input, textarea, a, [tabindex]"),
    ].indexOf(el);
    const said = label.trim().replace(/^[▸▾✓×⚙⋯◧]\s*/u, "");
    return `${el.tagName} ${el.type ?? ""} ${said} #${same}`;
  });

// The one difference of size UI-3 means: many notices under the status line scroll in a box, so more rows of the chat are drawn.
const NO_SCROLL_BOX =
  ".status-notices { max-height: none !important; overflow: visible !important }";

async function walk(browser, url, state, [width, height]) {
  const context = await browser.newContext({
    viewport: { width, height },
    locale: "en-GB",
    timezoneId: "UTC",
  });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  const got = { trees: {}, focus: [] };
  // Without this a review diff is drawn only near the screen, and one on that edge comes and goes from run to run.
  await page.addInitScript(() => delete window.IntersectionObserver);
  await page.addInitScript((css) => {
    document.addEventListener("DOMContentLoaded", () => {
      const style = document.createElement("style");
      style.textContent = css;
      document.head.append(style);
    });
  }, NO_SCROLL_BOX);
  await page.goto(`${url}/preview/index.html?s=${state}`);
  await page.waitForTimeout(900);
  got.trees.start = await heard(cdp);
  await page.evaluate(() => document.activeElement?.blur());
  const seen = new Set();
  for (let i = 0; i < 400; i++) {
    await page.keyboard.press("Tab");
    await page.waitForTimeout(60);
    const now = await focused(page);
    if (seen.has(now)) {
      break;
    }
    seen.add(now);
    got.focus.push(now);
  }
  for (const step of STATES[state]) {
    await step.run(page);
    await page.waitForTimeout(150);
    got.focus.push(`after ${step.name}: ${await focused(page)}`);
    got.trees[step.name] = await heard(cdp);
  }
  await context.close();
  return got;
}

// The one difference of order UI-3 means: in the save bar, Discard changes now follows the status text.
function settled(base) {
  const at = base.findIndex((l) => l.startsWith("button | Discard changes |"));
  const status = base.findIndex((l, i) => i > at && l.startsWith("status |"));
  if (at < 0 || status < 0) {
    return base;
  }
  const words = base[status + 1]?.startsWith("StaticText |") ? 1 : 0;
  return [
    ...base.slice(0, at),
    ...base.slice(status, status + 1 + words),
    ...base.slice(at, status),
    ...base.slice(status + 1 + words),
  ];
}

function differ(what, base, tip) {
  if (base.length === 0) {
    return [`${what}: nothing at base`];
  }
  const at = Array.from({
    length: Math.max(base.length, tip.length),
  }).findIndex((_, i) => base[i] !== tip[i]);
  return at < 0
    ? []
    : [`${what}, line ${at}:\n    base ${base[at]}\n    tip  ${tip[at]}`];
}

const only = values.only.split(",").filter((x) => x !== "");
const wrong = sources();
console.log(`${wrong.length === 0 ? "SAME" : "FAIL"} sources`);
const { chromium } = await import(
  pathToFileURL(join(values.playwright, "index.mjs")).href
);
const browser = await chromium.launch({ channel: "msedge" });
try {
  for (const state of Object.keys(STATES)) {
    if (only.length > 0 && !only.includes(state)) {
      continue;
    }
    for (const size of [
      [1440, 900],
      [720, 480],
    ]) {
      const [base, tip] = await Promise.all(
        [values.base, values.tip].map((url) => walk(browser, url, state, size)),
      );
      const found = [
        ...differ("focus", base.focus, tip.focus),
        ...Object.keys(base.trees).flatMap((step) =>
          differ(step, settled(base.trees[step]), tip.trees[step]),
        ),
      ];
      const label = `${state} at ${size.join("x")}`;
      console.log(
        `${found.length === 0 ? "SAME" : "FAIL"} ${label}: ${base.focus.length} stops, ${base.trees.start.length} lines`,
      );
      wrong.push(...found.map((f) => `${label}, ${f}`));
    }
    for (const scheme of state in LOOKS ? ["light", "dark"] : []) {
      const [base, tip] = await Promise.all(
        [values.base, values.tip].map((url) =>
          looks(browser, url, state, scheme),
        ),
      );
      const found = sameLook(base, tip);
      const label = `${state}, look in ${scheme}`;
      console.log(`${found.length === 0 ? "SAME" : "FAIL"} ${label}`);
      wrong.push(...found.map((f) => `${label}, ${f}`));
    }
  }
} finally {
  await browser.close();
}
for (const line of wrong) {
  console.log(line);
}
process.exit(wrong.length > 0 ? 1 : 0);
