// @vitest-environment jsdom
// UI-3 SP5, SP1 and SP6 from the files themselves (ui3-shared-parts-tests.md U3-05 to U3-08).
import ts from "typescript";
import { describe, expect, test } from "vitest";
import { readRepo } from "./o9-fixtures";

const sources = import.meta.glob<string>(
  ["../**/*.{ts,tsx}", "!../tests/**", "!../generated/**"],
  { query: "?raw", import: "default", eager: true },
);
const files = Object.fromEntries(
  Object.entries(sources).map(([path, code]) => [path.slice(3), code]),
);

const CONTROLS = ["button", "input", "select", "textarea"];
const START = "/* The shared parts (UI-3 SP1)";
const END = "/* End of the shared parts */";

type Counts = Record<string, number>;

// For good, one element each: the composer draws pasted chips, and the provider key never enters the window's state.
const EXCEPTIONS: Record<string, Counts> = {
  "ui/Cards.tsx": { input: 1 },
  "ui/Composer.tsx": { textarea: 1 },
};

// Only until step 2 of UI-3 moves these to the parts; an entry that no longer matches fails, so step 2 empties both lists.
const NOT_MOVED: Record<string, Counts> = {
  "ui/App.tsx": { button: 5 },
  "ui/AskCard.tsx": { button: 4 },
  "ui/AutoNotice.tsx": { button: 2 },
  "ui/Cards.tsx": { button: 11 },
  "ui/Chrome.tsx": { button: 12 },
  "ui/Composer.tsx": { button: 5 },
  "ui/Confirm.tsx": { button: 2 },
  "ui/Gate.tsx": { button: 2 },
  "ui/HeldConfig.tsx": { button: 2 },
  "ui/Menu.tsx": { button: 1 },
  "ui/Onboarding.tsx": { button: 5 },
  "ui/Review.tsx": { button: 5 },
  "ui/Rows.tsx": { button: 3 },
  "ui/Tasks.tsx": { button: 5 },
  "ui/ToolGroup.tsx": { button: 1 },
  "ui/Workspace.tsx": { button: 3 },
};
const RULES_NOT_MOVED = [
  ".row-actions button",
  ".composer textarea",
  ".status-line button",
  ".notice.rules > button",
  ".notice.held-config > button:not(.copy)",
  '.notice button[aria-label="Dismiss"]',
  '.banner button[aria-label="Dismiss"]',
  ".card input",
  ".choices button",
  '.row.ask-card button[aria-pressed="true"]',
  ".menu button",
  ".task-usage > button",
  ".held-line button",
];

function raw(path: string, code: string): Counts {
  const found: Counts = {};
  if (!path.endsWith(".tsx") || path.startsWith("ui/parts/")) {
    return found;
  }
  const count = (name: string) => {
    if (CONTROLS.includes(name)) {
      found[name] = (found[name] ?? 0) + 1;
    }
  };
  const walk = (node: ts.Node): void => {
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      count(node.tagName.getText());
    }
    if (
      ts.isCallExpression(node) &&
      /(^|\.)createElement$/.test(node.expression.getText()) &&
      node.arguments[0] !== undefined &&
      ts.isStringLiteral(node.arguments[0])
    ) {
      count(node.arguments[0].text);
    }
    ts.forEachChild(node, walk);
  };
  walk(
    ts.createSourceFile(
      path,
      code,
      ts.ScriptTarget.Latest,
      true,
      ts.ScriptKind.TSX,
    ),
  );
  return found;
}

function offenders(all: Record<string, string>): Record<string, Counts> {
  return Object.fromEntries(
    Object.entries(all)
      .map(([path, code]) => [path, raw(path, code)] as const)
      .filter(([, found]) => Object.keys(found).length > 0),
  );
}

function plus(...lists: Record<string, Counts>[]): Record<string, Counts> {
  const sum: Record<string, Counts> = {};
  for (const list of lists) {
    for (const [path, counts] of Object.entries(list)) {
      sum[path] = { ...sum[path], ...counts };
    }
  }
  return sum;
}

function blockOf(css: string): [number, number] {
  const from = css.indexOf(START);
  const to = css.indexOf(END);
  if (from < 0 || to < from) {
    throw new Error("styles.css has no block for the shared parts");
  }
  return [css.indexOf("*/", from) + 2, to];
}

function selectors(css: string): string[] {
  const rules = css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{};]+)\{/g);
  return Array.from(rules)
    .flatMap((m) => (m[1] ?? "").split(/,(?![^(]*\))/))
    .map((s) => s.replace(/\s+/g, " ").trim())
    .filter((s) => s !== "" && !s.startsWith("@"));
}

// The selectors outside the parts' block that name a control.
function styled(css: string): string[] {
  const [from, to] = blockOf(css);
  return selectors(css.slice(0, from) + css.slice(to)).filter((s) =>
    /(?<![\w.#-])(button|input|select|textarea)(?![\w-])/.test(
      s.replace(/\[[^\]]*\]/g, ""),
    ),
  );
}

const styles = () => readRepo("app/src/styles.css");

describe("U3-05 no control outside the parts (SP5, A2)", () => {
  test("the app's files hold only the listed ones", () => {
    expect(Object.keys(files).length).toBeGreaterThan(30);
    expect(offenders(files)).toEqual(plus(NOT_MOVED, EXCEPTIONS));
  });

  test("the styles hold only the listed ones", async () => {
    expect(styled(await styles()).sort()).toEqual([...RULES_NOT_MOVED].sort());
  });

  test("styles with no block for the parts fail", () => {
    expect(() => styled("button {}")).toThrow("no block");
  });
});

describe("U3-06 planted offenders in a screen (SP5, A2)", () => {
  test.each([
    ["<button>x</button>", "button"],
    ["<input />", "input"],
    ["<textarea></textarea>", "textarea"],
    ["<select></select>", "select"],
    ['<button\n  type="button"\n  onClick={go}\n>\n  x\n</button>', "button"],
    ["<p>{list.map((x) => <input key={x} />)}</p>", "input"],
    ['createElement("button")', "button"],
    ['React.createElement("input", {})', "input"],
  ])("%s", (jsx, name) => {
    const code = `const planted = () => ${jsx};`;
    for (const path of ["ui/Planted.tsx", "ui/deep/er/Planted.tsx"]) {
      expect(offenders({ [path]: code })).toEqual({ [path]: { [name]: 1 } });
    }
    expect(offenders({ "ui/parts/Planted.tsx": code })).toEqual({});
  });

  test.each([
    "<Button>x</Button>",
    "<ButtonRow />",
    "<InputHelp />",
    '"<button>"',
    "<p>{/* <button> */}</p>",
  ])("%s passes", (jsx) => {
    const code = `const fine = () => ${jsx};`;
    expect(offenders({ "ui/Fine.tsx": code })).toEqual({});
  });

  test("an exception is one element, not its file", () => {
    for (const [path, name] of [
      ["ui/Cards.tsx", "input"],
      ["ui/Composer.tsx", "textarea"],
    ] as const) {
      const code = `${files[path] ?? ""}\nconst planted = () => <${name} />;`;
      expect(raw(path, code)[name]).toBe(2);
    }
  });
});

describe("U3-07 planted offenders in the styles (SP5, A2)", () => {
  const planted = (outside: string, inside = "") =>
    styled(`p {}\n${START}: here */\n${inside}\n${END}\n${outside}`);

  test.each([
    "button {}",
    ".save-bar button {}",
    ".x > input:focus {}",
    "a, select {}",
    ":is(button, a) {}",
    'input[type="radio"] {}',
    "@media (forced-colors: active) { textarea {} }",
    "p {} .y+button{}",
  ])("%s", (rule) => {
    expect(planted(rule)).toHaveLength(1);
    expect(planted("", rule)).toEqual([]);
  });

  test.each([
    ".button-row {}",
    ".input-help {}",
    "/* button {} */ p {}",
    '[data-kind="button"] {}',
    ".x { transition: button 1s; }",
  ])("%s passes", (rule) => {
    expect(planted(rule)).toEqual([]);
  });
});

describe("U3-08 one place for the styles, and no spare kinds (SP1, SP6)", () => {
  const GONE = [
    "draft-item",
    "draft-own",
    "check-row",
    "glob-row",
    "draft-text",
    "draft-line",
    "draft-fields",
    "draft-more-toggle",
    "row-buttons",
  ];

  test("the replaced class names are gone", async () => {
    const all = { ...files, "styles.css": await styles() };
    for (const [path, code] of Object.entries(all)) {
      for (const name of GONE) {
        expect(code, `${name} in ${path}`).not.toMatch(
          new RegExp(`(?<![\\w-])${name}(?![\\w-])`),
        );
      }
    }
  });

  // A screen may place a part, so only a rule whose last element is the part's own class counts.
  test("a part's own classes are styled only in the block", async () => {
    const css = await styles();
    const [from, to] = blockOf(css);
    const own =
      /\.(link|field|field-group|field-head|field-label|field-error|field-hidden|choice|choice-options|tick|fold|entry|entry-line|entry-text|entry-fields|entry-form|entry-actions)$/;
    expect(
      selectors(css.slice(from, to)).filter((s) => own.test(s)).length,
    ).toBeGreaterThan(10);
    expect(
      selectors(css.slice(0, from) + css.slice(to)).filter((s) => own.test(s)),
    ).toEqual([]);
  });

  const screens = Object.entries(files)
    .filter(([path]) => /^ui\/[^/]+\.tsx$/.test(path))
    .map(([, code]) => code)
    .join("\n");

  test("a screen uses every part and every kind of button", () => {
    const parts = Object.entries(files)
      .filter(([path]) => path.startsWith("ui/parts/"))
      .flatMap(([, code]) =>
        Array.from(code.matchAll(/^export function (\w+)/gm), (m) => m[1]),
      );
    expect(parts.length).toBeGreaterThan(9);
    for (const part of parts) {
      expect(screens, part).toMatch(new RegExp(`(<|\\b)${part ?? ""}\\b`));
    }
    const kinds = /ButtonKind =([^;]+);/.exec(
      files["ui/parts/Button.tsx"] ?? "",
    );
    const named = Array.from((kinds?.[1] ?? "").matchAll(/"(\w+)"/g), (m) =>
      String(m[1]),
    );
    expect(named.length).toBeGreaterThan(3);
    // Secondary is the kind of a button that names none; Discard and Delete take the danger kind in step 2.
    const later = ["danger"];
    for (const kind of named.filter((k) => k !== "secondary")) {
      expect(screens.includes(`kind="${kind}"`), kind).toBe(
        !later.includes(kind),
      );
    }
    expect(screens).toMatch(/<Button\s+(?!kind)/);
  });

  test("no story page and no theme switch", () => {
    for (const [path, code] of Object.entries(files)) {
      expect(path).not.toMatch(/\.stories\./);
      expect(code, path).not.toMatch(/data-theme|setTheme/);
    }
  });
});
