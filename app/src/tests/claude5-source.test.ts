// Nothing more than agreed, and every approved word is held by a case (claude5-window-tests.md T-C5-29), written by the test agent.
import { describe, expect, test } from "vitest";
import { ALLOWED_METHODS } from "../relay/types";
import { WORDS } from "./claude5-copy";

const app = import.meta.glob<string>(
  ["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"],
  { query: "?raw", import: "default", eager: true },
);
const suites = import.meta.glob<string>("./claude5-*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
});
const lines = Object.entries(app).flatMap(([path, code]) =>
  code
    .split("\n")
    .filter((words) => !words.trim().startsWith("//"))
    .map((words) => ({ path: path.slice(3), words })),
);
const where = (pattern: RegExp): string[] => [
  ...new Set(lines.filter((l) => pattern.test(l.words)).map((l) => l.path)),
];

describe("T-C5-29 nothing more than agreed (UN1)", () => {
  test("the only web addresses for a key are the two providers' own", () => {
    const urls = lines.flatMap((l) =>
      Array.from(
        l.words.matchAll(/https?:\/\/[\w./-]+/g),
        ([url]) => `${l.path} ${url}`,
      ),
    );
    expect(
      urls.filter((url) => /google|anthropic|claude|key|console/i.test(url)),
    ).toEqual([
      "model/modelCopy.ts https://aistudio.google.com/apikey",
      "model/modelCopy.ts https://platform.claude.com/keys/api-keys",
    ]);
  });

  test("no thinking level, no other way to sign in, and no Fable", () => {
    expect(where(/\bthinking (level|budget)|reasoning effort/i)).toEqual([]);
    expect(
      where(/\b(sign|log) ?in with\b|\boauth\b|subscription plan/i),
    ).toEqual([]);
    expect(where(/fable/i)).toEqual([]);
  });

  test("a price stands only with the dreams", () => {
    expect(where(/\$\d/)).toEqual(["model/dreamCopy.ts"]);
  });

  test("the window can set a key only through its own command", () => {
    expect(ALLOWED_METHODS as readonly string[]).not.toContain(
      "provider.setKey",
    );
    expect(where(/"set_key"/)).toHaveLength(1);
  });
});

test("some case looks up each approved word", () => {
  const cases = Object.entries(suites)
    .filter(([path]) => !path.endsWith("claude5-copy.ts"))
    .map(([, code]) => code)
    .join("\n");
  expect(Object.keys(WORDS).filter((id) => !cases.includes(`"${id}"`))).toEqual(
    [],
  );
});

test("no case takes an expected word from the app", () => {
  for (const [path, code] of Object.entries(suites)) {
    expect(code, path).not.toMatch(
      /from "\.\.\/model\/(modelCopy|models|dreamCopy)"/,
    );
  }
});
