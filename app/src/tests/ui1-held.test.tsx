// @vitest-environment jsdom
// UI-1 HC1 to HC5: the one line for held settings, the card's count, marks and groups (ui1-app-fixes-tests.md U1-47, U1-49, U1-51 to U1-53); the draft form's line is in ui1-form.test.tsx, the card's size in scripts/tests/ui-shots.mjs.
import { describe, expect, test } from "vitest";
import type { ConfigChange } from "../generated/ConfigChange";
import { changeMarks } from "../model/config";
import { before, must } from "./a4-fixtures";
import { push } from "./harness";
import {
  COPY,
  HB,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  type Setup9,
  button,
  buttons,
  cfgStatus,
  change,
  chatPane,
  chatRow,
  click,
  drafted,
  gear,
  held,
  heldLines,
  next,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  paneLine,
  plainText,
  sent,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

const L = COPY.HC4;
const R = COPY.HC5;

type Id = "p1" | "p2";

async function holds(
  s: Setup9,
  id: Id,
  state: "ok" | "changedOutside" | "unreadable",
  changes: ConfigChange[] = [],
): Promise<void> {
  const o =
    state === "changedOutside"
      ? { hash: HB, changes }
      : state === "unreadable"
        ? { hash: null, problem: { kind: "syntax" as const } }
        : { hash: HB };
  s.srv.configs[id] = {
    ...must(s.srv.configs[id]),
    status: status(id, state, o),
  };
  await push(s, [cfgStatus(id, state, o)]);
}

function checkEntries(
  name: string,
  kind: "added" | "removed",
  field: "test" | "constraint" = "test",
): ConfigChange[] {
  const side = kind === "added" ? "after" : "before";
  return (
    [
      ["command", `run ${name}`],
      ["folder", `in-${name}`],
      ["timeoutMinutes", "15"],
    ] as const
  ).map(([attribute, value]) =>
    change({ field, check: name, change: kind, attribute, [side]: value }),
  );
}

async function card(changes: ConfigChange[]): Promise<Setup9> {
  const s = await open9();
  await openPage("beta");
  await holds(s, "p2", "changedOutside", changes);
  return s;
}

function rows(): Element[] {
  return Array.from(must(held()).querySelectorAll("li")).filter(
    (li) => li.parentElement?.closest("li") === null,
  );
}

function marksIn(row: Element): string[] {
  const all = Array.from(row.querySelectorAll("*"))
    .filter((e) => e.children.length === 0)
    .map((e) => text(e));
  return all.filter((t) => t === L || t === R);
}

describe("U1-47 one line in a chat (HC1, HC2)", () => {
  const three = [
    change({ field: "gateRetries", before: "2", after: "3" }),
    change({ field: "install", before: "", after: "npm ci" }),
    change({ field: "testFiles", change: "removed", before: "tests/**" }),
  ];

  test("a chat of the project: HC-1, then HC-3, with Open settings alone; ok clears it", async () => {
    const s = await open9({ open: "c2" });
    for (const [state, line] of [
      ["changedOutside", COPY.HC1("alpha")],
      ["unreadable", COPY.HC3("alpha")],
    ] as const) {
      await holds(s, "p1", state, three);
      const l = must(paneLine());
      expect(text(l)).toBe(`${line} ${COPY.H10}`);
      expect(Array.from(l.querySelectorAll("button")).map(text)).toEqual([
        COPY.H10,
      ]);
      expect(before(l, must(chatPane().querySelector(".composer")))).toBe(true);
      expect(l.querySelectorAll("li")).toHaveLength(0);
      expect(buttons(chatPane(), COPY.H5)).toEqual([]);
      expect(text(chatPane())).not.toMatch(/npm ci|TOML|config\.toml/);
    }
    await holds(s, "p1", "ok");
    expect(paneLine()).toBeNull();
    nothingWritten(s);
  });

  test("Open settings opens that project's page, where the card leads", async () => {
    const s = await open9({ open: "c2" });
    await holds(s, "p1", "changedOutside", three);
    await click(button(must(paneLine()), COPY.H10));
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("alpha"));
    const c = must(held());
    expect(text(c)).toContain(COPY.H1("alpha"));
    const body = must(must(page().querySelector("header")).nextElementSibling);
    expect(text(body).startsWith(text(c))).toBe(true);
    expect(sent(s, "projectConfig.acknowledge")).toEqual([]);
  });

  test("a chat of another project has none", async () => {
    const s = await open9({ open: "c3" });
    await holds(s, "p1", "changedOutside", three);
    expect(paneLine()).toBeNull();
  });

  test("in an onboarding chat it is directly above B-2's line", async () => {
    const s = await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
      open: "o1",
    });
    await holds(s, "p1", "changedOutside", three);
    const l = must(paneLine());
    expect(text(l)).toBe(`${COPY.HC1("alpha")} ${COPY.H10}`);
    const bar = must(
      Array.from(document.querySelectorAll("p, div, span"))
        .filter((e) => text(e).startsWith(COPY.B2("alpha")))
        .at(-1),
    );
    const between = document.createRange();
    between.setStartAfter(l);
    between.setEndBefore(bar);
    expect(between.toString()).toBe("");
    expect(between.cloneContents().querySelector("button")).toBeNull();
  });

  test("U1-76 the project's name is escaped in both lines", async () => {
    const folder = `C:\\work\\${HS_NAME}`;
    const s = await open9({
      chats: [o9Info("c1", { folder, projectPath: folder })],
    });
    for (const [state, line] of [
      ["changedOutside", COPY.HC1(HS_NAME_SHOWN)],
      ["unreadable", COPY.HC3(HS_NAME_SHOWN)],
    ] as const) {
      await holds(s, "p1", state);
      expect(text(paneLine())).toBe(`${line} ${COPY.H10}`);
      plainText(must(paneLine()));
    }
  });
});

describe("U1-49 not named twice (HC3)", () => {
  const names = () =>
    heldLines().map((l) => (text(l).includes("alpha") ? "alpha" : "beta"));

  test("the status line leaves out the project the main pane names", async () => {
    const third = o9Info("c2", {
      projectId: "p3",
      folder: "C:\\work\\gamma",
      projectPath: "C:\\work\\gamma",
    });
    const s = await open9({
      chats: [o9Info("c1"), third, o9Info("c3"), o1Info()],
      stored: { o1: drafted() },
      configure: (_fr, srv) => {
        srv.configs.p3 = must(srv.configs.p1);
        srv.rules.p3 = must(srv.rules.p2);
      },
    });
    await holds(s, "p1", "changedOutside");
    await holds(s, "p2", "unreadable");
    expect(names()).toEqual(["beta"]);
    await click(gear("alpha"));
    expect(names()).toEqual(["beta"]);
    await click(chatRow("o1"));
    expect(names()).toEqual(["beta"]);
    await click(button(chatPane(), COPY.B5));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(names()).toEqual(["beta"]);
    await click(chatRow("c3"));
    expect(names()).toEqual(["alpha"]);
    await click(chatRow("c2"));
    expect(names().sort()).toEqual(["alpha", "beta"]);
  });

  test("the start screen names both", async () => {
    const s = await open9({ open: null });
    await holds(s, "p1", "changedOutside");
    await holds(s, "p2", "unreadable");
    expect(names().sort()).toEqual(["alpha", "beta"]);
  });
});

describe("U1-51 the count (HC4, HC5)", () => {
  const retry = (n: number) =>
    change({ field: "gateRetries", before: "2", after: String(n) });
  const globs = (n: number, kind: "added" | "removed") =>
    Array.from({ length: n }, (_, i) =>
      change({
        field: "testFiles",
        change: kind,
        [kind === "added" ? "after" : "before"]: `g${String(i)}/**`,
      }),
    );
  test.each<[string, ConfigChange[], string | null]>([
    [
      "14 lines, 3 marked",
      [...globs(11, "added"), ...globs(3, "removed")],
      "14 changes, 3 marked",
    ],
    ["2, none marked", globs(2, "added"), "2 changes"],
    ["1, marked", globs(1, "removed"), null],
    ["1, not marked", [retry(3)], null],
    ["an empty list", [], null],
    [
      "one check in three ways, plus the criteria",
      [
        ...["command", "folder", "timeoutMinutes"].map((attribute) =>
          change({ check: "unit", attribute, before: "1", after: "2" }),
        ),
        change({ field: "criteria", before: "a", after: "b" }),
      ],
      "2 changes, 2 marked",
    ],
    [
      "an added check and a new order",
      [
        ...checkEntries("e2e", "added"),
        change({ attribute: "order", before: "a", after: "b" }),
      ],
      "2 changes, 1 marked",
    ],
  ])("%s", async (_, changes, line) => {
    const s = await card(changes);
    const c = must(held());
    const count = Array.from(c.querySelectorAll("*")).filter((e) =>
      /^\d+ changes?(, \d+ marked)?$/.test(text(e)),
    );
    expect(count.map((e) => text(e))).toEqual(line === null ? [] : [line]);
    if (line !== null) {
      expect(before(must(count[0]), must(c.querySelector("ul")))).toBe(true);
    }
    await click(button(c, COPY.H5));
    expect(sent(s, "projectConfig.acknowledge")).toEqual([
      { projectId: "p2", hash: HB },
    ]);
  });
});

describe("U1-52 the marks (HC5)", () => {
  const c = change;
  const knob = (field: string, pairs: [string, string][], marks: string) =>
    pairs.map(([b, a]): [string, ConfigChange, string] => [
      `${field} ${b} to ${a}`,
      c({ field, before: b, after: a }),
      marks,
    ]);
  const unit = { check: "unit", before: "1", after: "2" };
  const table: [string, ConfigChange, string][] = [
    ...checkEntries("e2e", "added").map((x): [string, ConfigChange, string] => [
      "check added",
      x,
      "R",
    ]),
    ...checkEntries("e2e", "removed", "constraint").map(
      (x): [string, ConfigChange, string] => ["check removed", x, "L"],
    ),
    ["command", c({ ...unit, attribute: "command" }), "LR"],
    ["folder", c({ ...unit, attribute: "folder" }), "LR"],
    ["time limit", c({ ...unit, attribute: "timeoutMinutes" }), ""],
    [
      "a constraint's command",
      c({ ...unit, field: "constraint", attribute: "command" }),
      "LR",
    ],
    ["order", c({ attribute: "order", before: "a", after: "b" }), ""],
    [
      "install empty to x",
      c({ field: "install", before: "", after: "x" }),
      "R",
    ],
    ["install x to y", c({ field: "install", before: "x", after: "y" }), "R"],
    ["install x to empty", c({ field: "install", before: "x", after: "" }), ""],
    ...["testFiles", "checkConfig", "criticalPaths"].flatMap(
      (field): [string, ConfigChange, string][] => [
        [`${field} removed`, c({ field, change: "removed", before: "x" }), "L"],
        [`${field} added`, c({ field, change: "added", after: "x" }), ""],
      ],
    ),
    ...knob(
      "criteria",
      [
        ["x", "y"],
        ["x", ""],
      ],
      "L",
    ),
    ...knob("criteria", [["", "x"]], ""),
    ...knob(
      "reviewMinimum",
      [
        ["inspect", "approve"],
        ["inspect", "auto"],
        ["approve", "auto"],
      ],
      "L",
    ),
    ...knob(
      "reviewMinimum",
      [
        ["approve", "inspect"],
        ["auto", "inspect"],
        ["auto", "approve"],
      ],
      "",
    ),
    ...knob(
      "defaultMode",
      [
        ["ask", "acceptEdits"],
        ["ask", "auto"],
        ["acceptEdits", "auto"],
      ],
      "L",
    ),
    ...knob(
      "defaultMode",
      [
        ["acceptEdits", "ask"],
        ["auto", "ask"],
        ["auto", "acceptEdits"],
      ],
      "",
    ),
    [
      "ignored files added",
      c({ field: "copyIgnored", change: "added", after: ".env" }),
      "L",
    ],
    [
      "ignored files removed",
      c({ field: "copyIgnored", change: "removed", before: ".env" }),
      "",
    ],
    ...knob(
      "gateRetries",
      [
        ["2", "5"],
        ["5", "2"],
      ],
      "",
    ),
    ...knob(
      "escalation",
      [
        ["ask", "showPlan"],
        ["showPlan", "ask"],
      ],
      "",
    ),
    ...knob("zqField", [["a", "b"]], "L"),
    ...["test", "testFiles", "gateRetries", "install"].map(
      (field): [string, ConfigChange, string] => [
        `an unknown change of ${field}`,
        c({
          field,
          change: "zqChange" as ConfigChange["change"],
          before: "a",
          after: "b",
        }),
        "L",
      ],
    ),
    [
      "an unknown check attribute",
      c({ ...unit, attribute: "zqAttribute" }),
      "L",
    ],
    ...knob(
      "reviewMinimum",
      [
        ["zq", "inspect"],
        ["auto", "zq"],
        ["inspect", "zq"],
      ],
      "L",
    ),
    ...knob(
      "defaultMode",
      [
        ["zq", "ask"],
        ["auto", "zq"],
      ],
      "L",
    ),
  ];

  test.each(table)("%s: %j is marked %j", (_, entry, marks) => {
    const m = changeMarks(entry);
    expect(`${m.loosens ? "L" : ""}${m.runs ? "R" : ""}`).toBe(marks);
  });

  test("each mark is text in its own row, and nothing says an unmarked change is safe", async () => {
    await card([
      change({ ...unit, attribute: "command" }),
      change({ field: "install", before: "", after: "npm ci" }),
      change({ field: "criteria", before: "a", after: "b" }),
      change({ field: "gateRetries", before: "2", after: "3" }),
    ]);
    expect(rows().map(marksIn)).toEqual([[L, R], [R], [L], []]);
    expect(text(held())).not.toMatch(/\b(safe|harmless|unmarked|no risk)\b/i);
  });

  test("an unknown field shows no raw name", async () => {
    await card([
      change({ field: "zqField", before: "old", after: "new" }),
      change({ field: "zqList", change: "added", after: "entry" }),
      change({ ...unit, attribute: "zqAttribute" }),
    ]);
    expect(rows()).toHaveLength(3);
    expect(rows().map(marksIn)).toEqual([[L], [L], [L]]);
    expect(text(held())).not.toMatch(/zq/);
  });

  test("U1-76 every value in the marked list is escaped", async () => {
    await card([
      ...["command", "folder"].map((attribute) =>
        change({ check: HS, attribute, before: HS, after: HS }),
      ),
      change({ field: "criteria", before: HS, after: HS }),
      change({ field: "install", before: HS, after: HS }),
      change({ field: "criticalPaths", change: "removed", before: HS }),
      ...checkEntries(HS, "added", "constraint"),
    ]);
    expect(rows()).toHaveLength(5);
    for (const row of rows()) {
      expect(text(row)).toContain(HS_SHOWN);
      expect(row.textContent).not.toMatch(/[\u202E\u200B]/);
    }
    plainText(must(held()));
  });
});

describe("U1-53 groups and order (HC5, O1 H6)", () => {
  test("a check's entries stay together, marked ones first, each part in the daemon's order", async () => {
    await card([
      change({ field: "gateRetries", before: "2", after: "3" }),
      change({
        check: "unit",
        attribute: "timeoutMinutes",
        before: "10",
        after: "30",
      }),
      ...checkEntries("unit", "removed", "constraint"),
      change({ field: "testFiles", change: "added", after: "spec/**" }),
      change({
        check: "unit",
        attribute: "command",
        before: "pnpm test",
        after: "pnpm test --bail",
      }),
      change({ field: "criteria", before: "a", after: "b" }),
      ...checkEntries("e2e", "added"),
    ]);
    const shown = rows();
    expect(shown.map(marksIn)).toEqual([[L, R], [L], [L], [R], [], []]);
    const t = shown.map((r) => text(r));
    expect(t[0]).toMatch(/^unit/);
    expect(t[0]).toContain("10 → 30");
    expect(t[0]).toContain("pnpm test → pnpm test --bail");
    expect(t[1]).toMatch(/^Removed Constraint: unit/);
    expect(t[2]).toMatch(/^Completion criteria/);
    expect(t[3]).toMatch(/^Added Test: e2e/);
    for (const v of ["run e2e", "in-e2e", "15"]) {
      expect(t[3]).toContain(v);
    }
    expect(t[4]).toMatch(/^Gate retries/);
    expect(t[5]).toMatch(/^Added Test files/);
  });

  test("two layers' checks of one name, and one name added and changed, stay apart", async () => {
    await card([
      change({ check: "unit", attribute: "command", before: "a", after: "b" }),
      change({
        field: "constraint",
        check: "unit",
        attribute: "command",
        before: "a",
        after: "b",
      }),
      ...checkEntries("unit", "added"),
    ]);
    expect(rows()).toHaveLength(3);
    next();
  });
});
