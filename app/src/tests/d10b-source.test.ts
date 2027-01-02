// What the dream screens' code may hold (d10b-dream-screens-tests.md T-D10b-01, 02).
import ts from "typescript";
import { describe, expect, test } from "vitest";
import { DREAM_COPY } from "../model/dreamCopy";
import { DREAMS_ON } from "../model/dreams";
import { ALLOWED_METHODS } from "../relay/types";
import { WORDS } from "./d10b-copy";

const read = (pattern: Record<string, unknown>) =>
  Object.entries(pattern) as [string, string][];
const suites = read(
  import.meta.glob(
    [
      "./d10b-*.{ts,tsx}",
      "./b6-dreams.test.tsx",
      "./claude5-dreams.test.tsx",
      "./claude8-cost.test.tsx",
    ],
    {
      query: "?raw",
      import: "default",
      eager: true,
    },
  ),
).filter(([name]) => !name.endsWith("d10b-copy.ts"));
const code = read(
  import.meta.glob(["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"], {
    query: "?raw",
    import: "default",
    eager: true,
  }),
);
const rust = read(
  import.meta.glob(
    ["../../src-tauri/src/*.rs", "../../../crates/daemon/src/dreams.rs"],
    { query: "?raw", import: "default", eager: true },
  ),
);
const rustFile = (name: string): string => {
  const found = rust.find(([path]) => path.endsWith(name));
  if (found === undefined) {
    throw new Error(`no ${name}`);
  }
  return found[1];
};
const parse = (name: string, text: string) =>
  ts.createSourceFile(
    name,
    text,
    ts.ScriptTarget.Latest,
    true,
    ts.ScriptKind.TSX,
  );
function walk(node: ts.Node, see: (node: ts.Node) => void): void {
  see(node);
  ts.forEachChild(node, (n) => {
    walk(n, see);
  });
}

const METHODS = [
  "pending.add",
  "pending.list",
  "pending.drop",
  "project.preferences",
  "project.setPreferences",
  "dream.settings",
  "dream.consent",
  "dream.notes",
  "dream.noteSeen",
  "dream.accept",
  "dream.reject",
  "dream.dropRejection",
  "dream.undoPreview",
  "dream.undo",
  "dream.items",
  "dream.run",
  "dream.setSettings",
  "dream.status",
  "dream.now",
  "dream.stop",
  "dream.runs",
  "dream.memory",
  "dream.marks",
  "dream.report",
  "dream.startFresh",
  "chat.deletePreview",
];

describe("T-D10b-01 the app sends only its own methods", () => {
  test("both allow-lists gain exactly these 26", () => {
    expect(new Set(METHODS).size).toBe(26);
    const gained = ALLOWED_METHODS.filter((m) =>
      /^(dream|pending)\.|^project\.(preferences|setPreferences)$|^chat\.deletePreview$/.test(
        m,
      ),
    );
    expect(gained.toSorted()).toEqual(METHODS.toSorted());
    const relay = rustFile("relay.rs");
    for (const m of METHODS) {
      const name = m
        .replace(/([a-z])([A-Z])/g, "$1_$2")
        .replace(".", "_")
        .toUpperCase();
      expect(relay).toMatch(new RegExp(`method::${name}\\b|"${m}"`));
    }
  });

  test("the app's switch is the daemon's", () => {
    const daemon = /const SWITCHED_ON: bool = (true|false);/.exec(
      rustFile("dreams.rs"),
    );
    expect(daemon?.[1]).toBe(String(DREAMS_ON));
    const [, model] = code.find(([name]) =>
      name.endsWith("model/dreams.ts"),
    ) ?? ["", ""];
    expect(model).toMatch(/export const DREAMS_ON\b[^;]*= (true|false);/);
  });

  test("a yes to dreams is sent in one place, and never by the settings", () => {
    const yes: string[] = [];
    for (const [name, text] of code) {
      walk(parse(name, text), (n) => {
        if (
          ts.isPropertyAssignment(n) &&
          n.name.getText() === "enabled" &&
          n.initializer.kind === ts.SyntaxKind.TrueKeyword
        ) {
          yes.push(name);
        }
        if (
          ts.isStringLiteral(n) &&
          n.text === "dream.setSettings" &&
          ts.isCallExpression(n.parent)
        ) {
          expect(n.parent.getText(), name).not.toMatch(/enabled:\s*true/);
        }
      });
    }
    expect(yes.length, yes.join(", ")).toBeLessThanOrEqual(1);
    const sends = code.filter(
      ([name, text]) =>
        !name.endsWith("relay/types.ts") && text.includes('"dream.consent"'),
    );
    expect(sends).toHaveLength(1);
    expect(
      sends[0]?.[1].match(/"dream\.consent"/g),
      "one place sends an answer",
    ).toHaveLength(1);
  });

  test("the pushes and the event reach the window: the relay names none it holds back", () => {
    const relay = rustFile("relay.rs");
    for (const push of ["dream.status", "dream.changed", "pending.changed"]) {
      expect(
        code.some(([, text]) => text.includes(`"${push}"`)),
        push,
      ).toBe(true);
      expect(relay).not.toMatch(
        new RegExp(`${push.replace(".", "\\.")}"[^\\n]*(continue|return)`),
      );
    }
  });

  test("no consentClosed, no new command, no notification and nothing kept in the window", () => {
    for (const [name, text] of [...code, ...rust]) {
      expect(text, name).not.toContain("consentClosed");
    }
    const dreams = code.filter(([name]) => /dream/i.test(name));
    expect(dreams.length).toBeGreaterThan(2);
    for (const [name, text] of dreams) {
      expect(text, name).not.toMatch(
        /\binvoke\w*\(|plugin-notification|new Notification|notifyWaiting|localStorage|sessionStorage|indexedDB/,
      );
    }
  });
});

describe("T-D10b-02 the words", () => {
  test("the app's words are the approved ones, key for key", () => {
    expect(DREAM_COPY).toEqual(WORDS);
  });

  test("no word of ours praises, shouts or speaks as a person", () => {
    for (const [key, words] of Object.entries(WORDS)) {
      expect(words, key).not.toMatch(
        /!|\bI\b|\b[Ww]e\b|[Gg]reat|[Ww]ell done|successfully|sandbox|guarantee|\bproved\b/,
      );
      expect(words, key).not.toMatch(
        /\p{Extended_Pictographic}|\u2014|\u2192/u,
      );
    }
  });

  test("a view of dreams holds no words of its own", () => {
    const views = code.filter(([name]) => name.includes("/ui/dreams/"));
    expect(views.length).toBeGreaterThan(3);
    const own: string[] = [];
    for (const [name, text] of views) {
      walk(parse(name, text), (n) => {
        if (ts.isJsxText(n) && /[A-Za-z]{2}/.test(n.text)) {
          own.push(`${name}: ${n.text.trim()}`);
        }
      });
    }
    expect(own).toEqual([]);
  });

  test("some case looks up each key", () => {
    const literals: string[] = [];
    const heads: string[] = [];
    for (const [name, text] of suites) {
      walk(parse(name, text), (n) => {
        if (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) {
          literals.push(n.text);
        } else if (ts.isTemplateHead(n) && n.text.includes(".")) {
          heads.push(n.text);
        }
      });
    }
    const known = new Set(literals);
    const unread = Object.keys(WORDS).filter(
      (key) =>
        !known.has(key) &&
        !known.has(key.replace(/\.(one|zero|none|more)$/, "")) &&
        !heads.some((h) => key.startsWith(h)),
    );
    expect(unread).toEqual([]);
  });

  test("no case takes an expected word from the app", () => {
    for (const [name, text] of suites) {
      if (!name.endsWith("d10b-source.test.ts")) {
        expect(text, name).not.toMatch(/from "\.\.\/model\/(dreamCopy|copy)"/);
      }
    }
  });
});
