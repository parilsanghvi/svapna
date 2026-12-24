// @vitest-environment jsdom
// UI-1 CO1 to CO4 from the files themselves (ui1-app-fixes-tests.md U1-12, U1-14); the computed colours are checked in scripts/tests/ui-shots.mjs.
import { describe, expect, test } from "vitest";
import { readRepo } from "./o9-fixtures";

type Tokens = Record<string, string>;

function tokensOf(css: string): Tokens {
  return Object.fromEntries(
    Array.from(css.matchAll(/(--[\w-]+):\s*([^;]+);/g)).map((m) => [
      m[1],
      m[2]?.trim(),
    ]),
  ) as Tokens;
}

async function themes(): Promise<{ light: Tokens; dark: Tokens }> {
  const css = await readRepo("app/src/tokens.css");
  const at = css.indexOf("@media (prefers-color-scheme: dark)");
  expect(at).toBeGreaterThan(0);
  const light = tokensOf(css.slice(0, at));
  return { light, dark: { ...light, ...tokensOf(css.slice(at)) } };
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

function contrast(a = "", b = ""): number {
  const [x = 0, y = 0] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

// The one list of colour pairs, which the browser checks use too (UI-4 AC1).
const { pairs } = JSON.parse(
  await readRepo("scripts/tests/ui-colours.json"),
) as { pairs: { ink: string; on: string[]; least: number }[] };

describe.each(["light", "dark"] as const)(
  "U1-12 contrast from the tokens, %s (CO1, CO2, CO4)",
  (theme) => {
    test("the two new tokens have their values", async () => {
      const t = (await themes())[theme];
      expect([t["--border-field"], t["--added"]]).toEqual(
        theme === "light" ? ["#85827b", "#2b6a3a"] : ["#86837b", "#7fc18b"],
      );
    });

    test.each(
      pairs.flatMap(({ ink, on, least }) =>
        on.map((bg) => [ink, bg, least] as const),
      ),
    )("%s on %s is at least %d:1", async (ink, bg, least) => {
      const t = (await themes())[theme];
      expect(contrast(t[ink], t[bg])).toBeGreaterThanOrEqual(least);
    });
  },
);

async function appFiles(): Promise<string[]> {
  const fs = (await import(/* @vite-ignore */ "node:" + "fs")) as {
    readdirSync: (path: URL, o: { recursive: true }) => string[];
  };
  const src = "../";
  return fs
    .readdirSync(new URL(src, import.meta.url), { recursive: true })
    .map((f) => f.replaceAll("\\", "/"))
    .filter((f) => /\.(css|tsx?)$/.test(f) && !/^(tests|generated)\//.test(f));
}

describe("U1-14 the accent (CO3)", () => {
  test("--accent-text is in no file of the app", async () => {
    const files = await appFiles();
    expect(files).toEqual(
      expect.arrayContaining(["styles.css", "tokens.css", "ui/App.tsx"]),
    );
    for (const f of files) {
      expect(await readRepo(`app/src/${f}`), f).not.toContain("--accent-text");
    }
  });

  test("the accent is used only by the ask card and its Allow once", async () => {
    const uses: string[] = [];
    for (const f of await appFiles()) {
      if (f === "tokens.css") {
        continue;
      }
      const source = await readRepo(`app/src/${f}`);
      if (!f.endsWith(".css")) {
        expect(source, f).not.toMatch(/--(on-)?accent/);
        continue;
      }
      for (const m of source.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
        if (/var\(--(on-)?accent/.test(m[2] ?? "")) {
          uses.push((m[1] ?? "").trim());
        }
      }
    }
    expect(uses.sort()).toEqual([
      ".row.ask-card",
      "button.accent",
      "button.accent:hover:enabled",
    ]);
    const makers: string[] = [];
    for (const f of await appFiles()) {
      if (/["' ]accent["' ]/.test(await readRepo(`app/src/${f}`))) {
        makers.push(f);
      }
    }
    expect(makers.sort()).toEqual(["ui/AskCard.tsx", "ui/parts/Button.tsx"]);
  });
});
