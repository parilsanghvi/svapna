// UI-3 (U3-01, U3-02, U3-18, U3-19): a tip against its base commit. Start Vite on app/ of both, then: node ui-compare.mjs --playwright <dir> --base <url> --tip <url> --from <commit>
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    playwright: { type: "string" },
    base: { type: "string" },
    tip: { type: "string" },
    from: { type: "string" },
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

const named = (page, name, at = 0) =>
  page.locator(".main").getByRole("button", { name, exact: true }).nth(at);

const press = (name, at) => ({
  name: `${name} ${at ?? 0}`,
  run: async (page) => {
    await named(page, name, at).focus();
    await page.keyboard.press("Enter");
  },
});
const keys = (key) => ({ name: key, run: (page) => page.keyboard.press(key) });
// Each state, and what is done in it by key; a tree is taken before and after.
const STATES = {
  settings: [
    press("Move down", 0),
    press("Add", 0),
    press("Save"),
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
};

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
      const name = node.name?.value ?? "";
      const states = (node.properties ?? [])
        .filter((p) => !["url", "labelledby", "describedby"].includes(p.name))
        .map((p) => `${p.name}=${p.value.value ?? ""}`)
        .sort();
      const text = role === "StaticText";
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
    const same = [...document.querySelectorAll(el.tagName)].indexOf(el);
    return `${el.tagName} ${el.type ?? ""} ${label.trim()} #${same}`;
  });

async function walk(browser, url, state, [width, height]) {
  const context = await browser.newContext({
    viewport: { width, height },
    locale: "en-GB",
    timezoneId: "UTC",
  });
  const page = await context.newPage();
  const cdp = await context.newCDPSession(page);
  const got = { trees: {}, focus: [] };
  await page.goto(`${url}/preview/index.html?s=${state}`);
  await page.locator(".main h1").first().waitFor();
  await page.waitForTimeout(900);
  got.trees.start = await heard(cdp);
  await page.evaluate(() => document.activeElement?.blur());
  const seen = new Set();
  for (let i = 0; i < 400; i++) {
    await page.keyboard.press("Tab");
    const now = await focused(page);
    if (now === "body" || seen.has(now)) {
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
  }
} finally {
  await browser.close();
}
for (const line of wrong) {
  console.log(line);
}
process.exit(wrong.length > 0 ? 1 : 0);
