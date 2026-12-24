// @vitest-environment jsdom
// P2.6 U5: the open chat and the current Memory link have a colour of their own (p2.6-finished-line-tests.md T-FL-21 to T-FL-24); the computed colours are a browser check.
import { beforeAll, describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import { must } from "./a4-fixtures";
import {
  HELD,
  MEM,
  MEMP,
  openP,
  openUser,
  open5,
  sidebar,
  tap,
  useM5Env,
} from "./m5-fixtures";
import { chatRow, o9Info, readRepo } from "./o9-fixtures";

useM5Env();

type Tokens = Record<string, string>;
interface Rule {
  selector: string;
  body: string;
}

const THEMES = ["light", "dark"] as const;
const tokens: Record<(typeof THEMES)[number], Tokens> = { light: {}, dark: {} };
let sheet: Rule[] = [];

function tokensOf(css: string): Tokens {
  return Object.fromEntries(
    Array.from(css.matchAll(/(--[\w-]+):\s*([^;]+);/g)).map((m) => [
      m[1] ?? "",
      (m[2] ?? "").trim(),
    ]),
  );
}

// Splits at each comma that isn't inside brackets.
function parts(list: string): string[] {
  return list.split(/,(?![^(]*\))/).map((s) => s.trim());
}

// The rules outside every at-rule, one for each selector, in order.
function topRules(css: string): Rule[] {
  const clean = css
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/@import[^;]+;/g, "");
  const out: Rule[] = [];
  let depth = 0;
  let start = 0;
  let head = "";
  for (let i = 0; i < clean.length; i += 1) {
    if (clean[i] === "{") {
      if (depth === 0) {
        head = clean.slice(start, i).trim();
        start = i + 1;
      }
      depth += 1;
    } else if (clean[i] === "}") {
      depth -= 1;
      if (depth === 0) {
        if (!head.startsWith("@")) {
          const body = clean.slice(start, i);
          out.push(...parts(head).map((selector) => ({ selector, body })));
        }
        start = i + 1;
      }
    }
  }
  return out;
}

function weight(selector: string): number {
  const flat = selector.replace(/:(is|not|has)\(/g, " ").replace(/\)/g, " ");
  const count = (re: RegExp) => (flat.match(re) ?? []).length;
  const elements = count(/::[\w-]+/g) + count(/(^|[\s>+~])[a-z][\w-]*/g);
  const classes = count(/\.[\w-]+|\[[^\]]*\]|(?<!:):[\w-]+/g);
  return count(/#[\w-]+/g) * 10_000 + classes * 100 + elements;
}

// With `hovered`, the pointer is on the element, and so on all that holds it.
function reaches(selector: string, el: Element, hovered: boolean): boolean {
  if (selector.includes("::")) {
    return false;
  }
  return el.matches(
    selector.replaceAll(":hover", hovered ? ":is(*)" : ":not(*)"),
  );
}

// What the cascade gives `el` for one of `names`, the last and heaviest rule winning.
function given(
  el: Element,
  names: string[],
  hovered: boolean,
): string | undefined {
  let best: { value: string; weight: number } | undefined;
  for (const { selector, body } of sheet) {
    const value = Array.from(body.matchAll(/([\w-]+)\s*:\s*([^;]+);/g))
      .filter((m) => names.includes(m[1] ?? ""))
      .at(-1)?.[2];
    if (value === undefined || !reaches(selector, el, hovered)) {
      continue;
    }
    if (best === undefined || weight(selector) >= best.weight) {
      best = { value: value.trim(), weight: weight(selector) };
    }
  }
  return best?.value;
}

const fill = (el: Element, hovered = false) =>
  given(el, ["background", "background-color"], hovered);

function ink(el: Element, hovered = false): string {
  const own = given(el, ["color"], hovered);
  return own === undefined || own === "inherit"
    ? ink(must(el.parentElement), hovered)
    : own;
}

function valueOf(colour: string, theme: (typeof THEMES)[number]): string {
  const name = /^var\((--[\w-]+)\)$/.exec(colour)?.[1];
  return name === undefined ? colour : (tokens[theme][name] ?? "");
}

// WCAG 2 relative luminance and contrast.
function luminance(hex: string): number {
  expect(hex).toMatch(/^#[0-9a-f]{6}$/);
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [x = 0, y = 0] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// `root` and all in it that draws words or an icon.
function drawing(root: Element): Element[] {
  return [root, ...root.querySelectorAll("*")].filter(
    (el) =>
      el.matches("svg") ||
      Array.from(el.childNodes).some(
        (n) => n.nodeType === Node.TEXT_NODE && (n.textContent ?? "").trim(),
      ),
  );
}

const CURRENT = "var(--current)";

const withC2 = (patch: Partial<ChatInfo> = {}) =>
  open5({ chats: [o9Info("c1"), o9Info("c2", patch)], open: "c2" });

beforeAll(async () => {
  const css = await readRepo("app/src/tokens.css");
  const at = css.indexOf("@media (prefers-color-scheme: dark)");
  expect(at).toBeGreaterThan(0);
  tokens.light = tokensOf(css.slice(0, at));
  tokens.dark = { ...tokens.light, ...tokensOf(css.slice(at)) };
  sheet = topRules(await readRepo("app/src/styles.css"));
  expect(sheet.length).toBeGreaterThan(100);
});

describe.each(THEMES)("T-FL-21 a colour of its own, %s", (theme) => {
  test("it isn't the hover colour, nor the sidebar's", async () => {
    await withC2();
    const current = valueOf(CURRENT, theme);
    const hover = fill(chatRow("c1"), true);
    expect(hover).toBe("var(--selected)");
    expect(current).toMatch(/^#[0-9a-f]{6}$/);
    expect(current).not.toBe(valueOf(must(hover), theme));
    expect(current).not.toBe(valueOf(must(fill(sidebar())), theme));
  });

  test("each theme writes its own", () => {
    expect(tokens.light["--current"]).not.toBe(tokens.dark["--current"]);
  });
});

describe("T-FL-22 who uses it", () => {
  test("the open row, with and without the pointer on it, and no other row", async () => {
    await withC2();
    expect([fill(chatRow("c2")), fill(chatRow("c2"), true)]).toEqual([
      CURRENT,
      CURRENT,
    ]);
    for (const hovered of [false, true]) {
      expect(fill(chatRow("c1"), hovered)).not.toBe(CURRENT);
      expect(fill(MEM(), hovered)).not.toBe(CURRENT);
      expect(fill(MEMP("alpha"), hovered)).not.toBe(CURRENT);
    }
  });

  test("the Memory link of the page that shows, the user's and a project's", async () => {
    await withC2();
    await openUser();
    expect([fill(MEM()), fill(MEM(), true)]).toEqual([CURRENT, CURRENT]);
    expect(fill(MEMP("alpha"), true)).not.toBe(CURRENT);
    await openP();
    expect([fill(MEMP("alpha")), fill(MEMP("alpha"), true)]).toEqual([
      CURRENT,
      CURRENT,
    ]);
    expect(fill(MEM(), true)).not.toBe(CURRENT);
  });
});

describe.each(THEMES)("T-FL-23 it can be read, %s", (theme) => {
  function readable(root: Element): void {
    const all = drawing(root);
    expect(all.length).toBeGreaterThan(0);
    for (const el of all) {
      for (const hovered of [false, true]) {
        const colour = valueOf(ink(el, hovered), theme);
        expect(
          contrast(colour, valueOf(CURRENT, theme)),
          `${el.tagName} ${el.getAttribute("class") ?? ""} ${colour}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
    }
  }

  test.each<[string, Partial<ChatInfo>, string | null]>([
    ["idle", {}, null],
    ["running", { state: "running" }, ".state.running"],
    ["resuming", { state: "interrupted" }, ".state.interrupted"],
    ["stopped", { state: "stopped" }, ".state.stopped"],
    ["waiting", { state: "running", pendingAsk: true }, ".state.waiting"],
  ])("the open row, %s", async (_, patch, pill) => {
    await withC2(patch);
    const item = must(chatRow("c2").parentElement);
    if (pill !== null) {
      expect(item.querySelector(pill)).not.toBeNull();
    }
    expect(item.querySelector(".chat-created")).not.toBeNull();
    readable(item);
  });

  test("the current Memory link, its badge included", async () => {
    await open5({ status: HELD });
    await openUser();
    expect(MEM().querySelector(".badge")).not.toBeNull();
    readable(MEM());
    await openP();
    readable(MEMP("alpha"));
  });
});

test("T-FL-24 one thing in the sidebar is current: the chat, or the Memory link", async () => {
  await withC2();
  const current = () =>
    Array.from(sidebar().querySelectorAll("[aria-current]"));
  expect(current()).toEqual([chatRow("c2")]);
  await openUser();
  expect(current()).toEqual([MEM()]);
  await tap(chatRow("c1"));
  expect(current()).toEqual([chatRow("c1")]);
});
