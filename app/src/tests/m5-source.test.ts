// What the Memory page's code and tests may hold (m5-memory-view-tests.md T-M5-01, 02, 159).
import ts from "typescript";
import { describe, expect, test } from "vitest";
import { ALLOWED_METHODS } from "../relay/types";
import { M5 } from "./m5-copy";

const read = (pattern: Record<string, unknown>) =>
  Object.entries(pattern) as [string, string][];
const suites = read(
  import.meta.glob(["./m5-*.{ts,tsx}", "./m5b-*.tsx"], {
    query: "?raw",
    import: "default",
    eager: true,
  }),
);
const screens = read(
  import.meta.glob("../ui/memory/*.tsx", {
    query: "?raw",
    import: "default",
    eager: true,
  }),
);
const code = read(
  import.meta.glob(["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"], {
    query: "?raw",
    import: "default",
    eager: true,
  }),
);
const source = (name: string) =>
  code.find(([path]) => path.endsWith(name))?.[1] ?? "";

function walk(name: string, text: string, see: (node: ts.Node) => void): void {
  const visit = (node: ts.Node) => {
    see(node);
    ts.forEachChild(node, visit);
  };
  visit(
    ts.createSourceFile(
      name,
      text,
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX,
    ),
  );
}

describe("T-M5-01 the harness runs at $0 and the oracle is independent (MX8)", () => {
  test("no M5 test takes an expected value from the app's copy or limits, a key or the window's API", () => {
    expect(suites.length).toBeGreaterThan(8);
    for (const [name, text] of suites) {
      const from = Array.from(text.matchAll(/from\s+"([^"]+)"/g), (m) => m[1]);
      for (const path of from) {
        expect(path, name).not.toMatch(
          /model\/(copy|memoryCopy|memoryFormCopy)$|\/limits$/i,
        );
        expect(path, name).not.toMatch(/^@tauri-apps/);
      }
      expect(text, name).not.toMatch(/process\.(env)\b/);
    }
  });

  test("no new Tauri command", () => {
    const commands = new Set<string>();
    for (const [name, text] of code) {
      if (/memory/i.test(name)) {
        for (const m of text.matchAll(/\binvoke\w*\(\s*"([^"]+)"/g)) {
          commands.add(String(m[1]));
        }
      }
    }
    expect([...commands]).toEqual([]);
  });
});

const M5A = [
  "getStatus",
  "scopes",
  "graph",
  "node",
  "history",
  "version",
  "deleted",
  "outsideChange",
  "outsideFile",
  "checkOutside",
  "acknowledge",
  "revert",
  "startFresh",
  "recheck",
  "checkCodeRefs",
  "cancelCheck",
].map((m) => `memory.${m}`);
const M5B = [
  "head",
  "create",
  "edit",
  "pin",
  "relink",
  "group",
  "deletePreview",
  "delete",
  "restorePreview",
  "restore",
].map((m) => `memory.${m}`);
const LATER = ["counts", "chatNotices"].map((m) => `memory.${m}`);

const SENDS = new Set(
  code
    .filter(([name]) => !name.includes("relay/types"))
    .flatMap(([, text]) =>
      Array.from(text.matchAll(/"(memory\.[a-zA-Z]+)"/g), (m) => String(m[1])),
    )
    .filter((m) => m !== "memory.status"),
);

describe("T-M5-02 the methods the app may send, and the ones it does (MX1)", () => {
  test("both allow-lists hold memory's 28", () => {
    const allowed = ALLOWED_METHODS.filter((m) => m.startsWith("memory."));
    expect(allowed.toSorted()).toEqual([...M5A, ...M5B, ...LATER].toSorted());
    const [[, rust]] = read(
      import.meta.glob("../../src-tauri/src/relay.rs", {
        query: "?raw",
        import: "default",
        eager: true,
      }),
    ) as [[string, string]];
    for (const m of allowed) {
      const name = m
        .replace(/([a-z])([A-Z])/g, "$1_$2")
        .replace(".", "_")
        .toUpperCase();
      expect(rust).toMatch(new RegExp(`method::${name}\\b`));
    }
  });

  test("the window's code sends M5a's 16, M5b's 10 and no other", () => {
    expect(M5B).toHaveLength(10);
    expect([...SENDS].toSorted()).toEqual([...M5A, ...M5B].toSorted());
  });
});

const ONES: [RegExp, string][] = [
  [/\b(more )memories\b/g, "$1memory"],
  [/^memories$/, "memory"],
  [/\b(more )?projects\b/g, "$1project"],
  [/\b(more )?changes\b/g, "$1change"],
  [/\b(more )?files\b/g, "$1file"],
  [/\b(more )?problems\b/g, "$1problem"],
];
const words = (id: string): string[] =>
  M5[id as keyof typeof M5].split(/ [/·] /);
const APPROVED = Object.keys(M5).flatMap((id) =>
  words(id).flatMap((w) => [
    w,
    ...ONES.map(([many, one]) => w.replace(many, one)),
  ]),
);
const wordy = (s: string) => /[A-Za-z]{2}/.test(s);

function literals(name: string, text: string): string[] {
  const all: string[] = [];
  walk(name, text, (n) => {
    const { parent } = n;
    if (
      (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n)) &&
      !ts.isImportDeclaration(parent) &&
      !ts.isLiteralTypeNode(parent)
    ) {
      all.push(n.text);
    } else if (
      ts.isTemplateHead(n) ||
      ts.isTemplateMiddle(n) ||
      ts.isTemplateTail(n)
    ) {
      all.push(n.text);
    }
  });
  return all;
}

// The ids M5c draws; none is excused once the app sends the method it needs.
const NEEDS = {
  "memory.chatNotices": ["SN-7", "SN-8"],
  "memory.counts": ["TR-11", "ND-13", "ND-14"],
};
const NOT_YET = Object.entries(NEEDS).flatMap(([method, ids]) =>
  SENDS.has(method) ? [] : ids,
);
// Put together from parts by the app; the forms' cases read them on the screen.
const IN_PARTS = ["FM-6", "FM-7", "FM-14", "DR-5", "DR-14"];

describe("T-M5-159 every string is the approved one (M5-A9, M5-A10)", () => {
  const copy = ["memoryCopy.ts", "memoryFormCopy.ts"].flatMap((f) =>
    literals(f, source(`model/${f}`)),
  );

  test("the app has no string that isn't in the appendix", () => {
    const wire = ["svapna key", "UTC"];
    const said = copy.filter(
      (s) => wordy(s) && (/[ .…?]/.test(s) || /^[A-Z]/.test(s)),
    );
    expect(said.length).toBeGreaterThan(150);
    const strange = said.filter(
      (s) => !wire.includes(s) && !APPROVED.some((a) => a.includes(s.trim())),
    );
    expect(strange).toEqual([]);
  });

  test("every string so far is in the app, word for word", () => {
    const app = [...copy, ...literals("copy.ts", source("model/copy.ts"))].map(
      (s) => s.trim(),
    );
    const pieces = (w: string) =>
      w
        .split(/<[a-z ]+>|"|(?<=[.:])\s+|\.$/)
        .map((x) => x.replace(/^[.,\d\s]+/, "").trim())
        .filter(wordy);
    const missing = Object.keys(M5)
      .filter((id) => !id.startsWith("TL-"))
      .filter((id) =>
        words(id)
          .flatMap(pieces)
          .some((x) => !app.some((s) => s.includes(x))),
      );
    expect(missing).toEqual([...NOT_YET, ...IN_PARTS]);
  });

  test("the screens hold no words of their own", () => {
    const own: string[] = [];
    for (const [name, text] of screens) {
      walk(name, text, (n) => {
        if (ts.isJsxText(n) && wordy(n.text)) {
          own.push(n.text.trim());
        }
      });
    }
    expect(own).toEqual([]);
  });

  test("none claims what svapna can't", () => {
    for (const w of Object.values(M5)) {
      expect(w).not.toMatch(/sandbox|guarantee|\bproved\b/i);
    }
  });

  test("every string so far is looked for on the screen by a case", () => {
    const cases = suites
      .filter(([name]) => /\.test\.tsx$|m5b-fixtures/.test(name))
      .map(([, text]) => text.replace(/\bhides\((?:[^()]|\([^()]*\))*\)/g, ""))
      .join("\n");
    const unasked = Object.keys(M5).filter(
      (id) =>
        !id.startsWith("TL-") &&
        !NOT_YET.includes(id) &&
        !cases.includes(`"${id}"`),
    );
    expect(unasked).toEqual([]);
  });
});

test("T-M5-123 every problem code has its words in a case (PB2)", () => {
  const [[, union]] = read(
    import.meta.glob("../generated/MemoryProblemCode.ts", {
      query: "?raw",
      import: "default",
      eager: true,
    }),
  ) as [[string, string]];
  const codes = Array.from(union.matchAll(/"([a-zA-Z]+)"/g), (m) => m[1]);
  expect(codes).toHaveLength(42);
  for (const where of ["m5-outside", "m5-problems"]) {
    const cases = suites.find(([name]) => name.includes(where))?.[1] ?? "";
    expect(codes.filter((x) => !cases.includes(`"${String(x)}"`))).toEqual([]);
  }
});
