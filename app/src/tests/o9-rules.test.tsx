// @vitest-environment jsdom
/// <reference types="vite/client" />
// O9a: the rules list on the settings page (o9-app-tests.md T-O9-42 to 53).
import { describe, expect, test } from "vitest";
import type { RulesListResult } from "../generated/RulesListResult";
import { askedA, before, must, rulesStatus } from "./a4-fixtures";
import { HELLO, conn, ev, openFolds, push, rpcError, settle } from "./harness";
import {
  COPY,
  HC,
  HS,
  HS_SHOWN,
  RA1,
  RA2,
  RD1,
  RK1,
  RL,
  type Setup9,
  button,
  buttons,
  choice,
  choices,
  click,
  field,
  fill,
  group,
  key,
  lineAt,
  next,
  nothingWritten,
  open9,
  openPage,
  page,
  plainText,
  ruleView,
  sent,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

const [ADD_TITLE, DENY, ASK, WORDS, PATTERN, ADD] = COPY.R10;
const [CONFIRM, CANCEL] = COPY.R8;
const UP = conn("connected", { daemon: HELLO, notice: null });

async function rulesPage(
  o: Partial<RulesListResult> = {},
  availability = "on",
): Promise<Setup9> {
  const s = await open9({
    availability,
    configure: (_fr, srv) => {
      srv.rules.p1 = { ...RL, ...o };
    },
  });
  await openPage("alpha");
  return s;
}

function section(): HTMLElement {
  return must(
    Array.from(page().querySelectorAll<HTMLElement>("section")).find(
      (x) => text(x.querySelector("h2")) === COPY.S6,
    ),
  );
}

function table(): HTMLElement {
  return must(section().querySelector("table"));
}

// Each rule's cells, less the one with its button.
function rows(): string[][] {
  return Array.from(table().querySelectorAll("tbody tr"))
    .map((r) => Array.from(r.querySelectorAll("td")).map((c) => text(c)))
    .filter((r) => r.length === 4)
    .map((r) => r.slice(0, 3));
}

function removeOf(display: string): HTMLButtonElement {
  const row = Array.from(table().querySelectorAll("tbody tr")).find(
    (r) => r.querySelector("code")?.textContent === display,
  );
  return button(must(row), COPY.R5);
}

function confirmation(): HTMLElement | null {
  return section().querySelector<HTMLElement>("[role=alertdialog]");
}

async function removeRule(display: string): Promise<void> {
  await click(removeOf(display));
  await click(button(must(confirmation()), CONFIRM));
}

function form(): HTMLElement {
  return group(ADD_TITLE);
}

function addButton(): HTMLButtonElement {
  return button(form(), ADD);
}

function editsOff(): boolean[] {
  return [...buttons(table(), COPY.R5), addButton()].map((b) => b.disabled);
}

const ALL_OFF = [true, true, true, true, true];
const ALL_ON = [false, false, false, false, false];

function lists(s: Setup9, projectId = "p1"): number {
  return sent(s, "rules.list").filter((p) => p.projectId === projectId).length;
}

function refuse(s: Setup9, method: "rules.add" | "rules.remove", why: string) {
  s.fr.on(method, () => {
    throw rpcError(-32602, why);
  });
}

function day(iso: string): string {
  return new Date(iso).toLocaleDateString(undefined, { dateStyle: "medium" });
}

describe("R1 to R3: the list", () => {
  test("T-O9-42 a row is the rule, how an allow shell rule matches, and its date", async () => {
    const s = await rulesPage(
      {
        rules: [
          RA1,
          RA2,
          RD1,
          RK1,
          ruleView({ ruleId: "x1", display: `deny ${HS}`, verdict: "deny" }),
          ruleView({
            ruleId: "x2",
            display: "ask read x",
            verdict: "ask",
            class: "read",
            createdAt: "soon",
          }),
        ],
      },
      "off",
    );
    expect(sent(s, "rules.list")).toEqual([{ projectId: "p1" }]);
    expect(
      Array.from(table().querySelectorAll("th")).map((h) => text(h)),
    ).toEqual(COPY.R1);
    expect(rows()).toEqual([
      ["allow npm test", "Exact", day("2026-12-01T10:00:00Z")],
      [
        `allow python *${COPY.R4("python")}`,
        "Prefix",
        day("2026-12-02T10:00:00Z"),
      ],
      ["deny write secrets/**", "", day("2026-12-03T10:00:00Z")],
      ["ask read docs/**", "", day("2026-12-04T10:00:00Z")],
      [`deny ${HS_SHOWN}`, "", ""],
      ["ask read x", "", ""],
    ]);
    expect(day("2026-12-01T10:00:00Z")).toContain("2026");
    plainText(table());
    expect(text(section())).not.toContain(COPY.R15);
    next();
    await rulesPage({ hash: null, rules: [] });
    expect(text(section())).toContain(COPY.R15);
  });

  test("T-O9-43 when the list is fetched again", async () => {
    const s = await rulesPage();
    expect(lists(s)).toBe(1);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(lists(s)).toBe(2);
    s.fr.on("rules.remove", () => ({ hash: HC }));
    await removeRule(RA1.display);
    expect(lists(s)).toBe(3);
    s.fr.on("rules.add", () => ({ ruleId: "n1", hash: HC }));
    await fill(field(WORDS, form()), "npm publish");
    await click(addButton());
    expect(lists(s)).toBe(4);
    await push(s, [rulesStatus("p1", "ok", [])]);
    expect(lists(s)).toBe(5);
    await push(s, [rulesStatus("p2", "ok", [])]);
    expect(lists(s)).toBe(5);
    expect(lists(s, "p2")).toBe(0);
  });

  test("T-O9-44 the evidence mark follows the verdict and availability", async () => {
    const rules = [
      ...RL.rules,
      ruleView({ ruleId: "x1", display: "npm run build" }),
      ruleView({ ruleId: "x2", verdict: "deny", display: "allow y" }),
    ];
    for (const availability of ["on", "dev"]) {
      await rulesPage({ rules }, availability);
      expect(rows().map((r) => r[0]?.includes(COPY.R3))).toEqual([
        true,
        true,
        false,
        false,
        true,
        false,
      ]);
      next();
    }
    await rulesPage({ rules }, "off");
    expect(text(section())).not.toContain(COPY.R3);
  });

  test("T-O9-45 the interpreter warning uses the daemon's word, and the app has no list of its own", async () => {
    await rulesPage({
      rules: [
        RA2,
        ruleView({ ruleId: "x1", display: "allow z *", interpreter: HS }),
        ruleView({ ruleId: "x2", display: "allow python x *", exact: false }),
      ],
    });
    const cells = rows().map((r) => r[0]);
    expect(cells[0]).toContain(COPY.R4("python"));
    expect(cells[1]).toContain(COPY.R4(HS_SHOWN));
    expect(cells[2]).toBe(`allow python x * ${COPY.R3}`);
    plainText(table());
    const app = import.meta.glob<string>(
      ["../**/*.ts", "../**/*.tsx", "!../generated/**", "!../tests/**"],
      { query: "?raw", import: "default", eager: true },
    );
    expect(Object.keys(app).length).toBeGreaterThan(20);
    // "powershell" is also a prompt's reason in copy.ts, so only the O9 views are held to it.
    for (const [path, src] of Object.entries(app)) {
      const words = /RulesList|Settings|HeldConfig|config\.ts/.test(path)
        ? /["'`](?:python3?|node|pwsh|powershell|bash|ruby|perl)["'`]/
        : /["'`](?:python3?|node|pwsh|bash|ruby|perl)["'`]/;
      expect(words.exec(src)?.[0], path).toBeUndefined();
    }
  });
});

describe("R4: Remove", () => {
  test("T-O9-46 Remove confirms once, and only its button sends", async () => {
    const s = await rulesPage();
    s.fr.on("rules.remove", () => ({ hash: HC }));
    for (const [rule, line] of [
      [RA1, COPY.R6],
      [RD1, COPY.R7],
      [RK1, COPY.R7],
    ] as const) {
      await click(removeOf(rule.display));
      const c = must(confirmation());
      expect(text(c)).toBe(`${line}${CONFIRM}${CANCEL}`);
      expect(document.activeElement).toBe(button(c, CANCEL));
      await key("Enter", document.body);
      expect(confirmation()).not.toBeNull();
      await click(button(c, CANCEL));
      expect(confirmation()).toBeNull();
      await click(removeOf(rule.display));
      await key("Escape");
      expect(confirmation()).toBeNull();
    }
    nothingWritten(s);
    await removeRule(RD1.display);
    expect(sent(s, "rules.remove")).toEqual([
      { projectId: "p1", ruleId: "rd1" },
    ]);
    expect(confirmation()).toBeNull();
  });

  test("T-O9-47 Remove's errors", async () => {
    const s = await rulesPage();
    for (const [why, line] of [
      ["unknownRule", COPY.R9],
      ["rulesHeld", COPY.R13],
      ["rulesUnreadable", COPY.R13],
      ["unknownProject", COPY.S50],
    ] as const) {
      refuse(s, "rules.remove", why);
      const fetched = lists(s);
      await removeRule(RA1.display);
      expect(text(section())).toContain(line);
      expect(text(section())).not.toContain(COPY.R16);
      if (why === "unknownRule") {
        expect(lists(s)).toBe(fetched + 1);
      }
    }
  });

  test("T-O9-48 Remove and Add are disabled while disconnected or in flight", async () => {
    const s = await rulesPage();
    expect(editsOff()).toEqual(ALL_ON);
    await push(s, [conn("reconnecting")]);
    expect(editsOff()).toEqual(ALL_OFF);
    await push(s, [UP]);
    expect(editsOff()).toEqual(ALL_ON);
    const r = s.fr.hold("rules.remove");
    await removeRule(RA1.display);
    expect(editsOff()).toEqual(ALL_OFF);
    r.resolve({ hash: HC });
    await settle();
    expect(editsOff()).toEqual(ALL_ON);
    const a = s.fr.hold("rules.add");
    await fill(field(WORDS, form()), "rm");
    await click(addButton());
    expect(editsOff()).toEqual(ALL_OFF);
    await click(addButton());
    expect(sent(s, "rules.add")).toHaveLength(1);
    a.resolve({ ruleId: "n1", hash: HC });
    await settle();
    expect(editsOff()).toEqual(ALL_ON);
  });
});

describe("R5: Add", () => {
  test("T-O9-49 deny and ask only, with the text as typed", async () => {
    const s = await rulesPage();
    s.fr.on("rules.add", () => ({ ruleId: "n1", hash: HC }));
    expect(text(form())).toContain(COPY.R11);
    expect(
      Array.from(form().querySelectorAll("label")).map((l) => text(l)),
    ).toEqual([DENY, ASK, "Read", "Write", "Shell", WORDS]);
    expect(choices("Rule", form())).toHaveLength(2);
    expect(
      form().querySelectorAll("input:not([type=radio]), select"),
    ).toHaveLength(0);
    const typed = 'python  "my dir/x.py" --flag';
    await click(choice("Rule", DENY, form()));
    await click(choice("Class", "Shell", form()));
    await fill(field(WORDS, form()), typed);
    await click(addButton());
    expect(field(WORDS, form()).value).toBe("");
    await click(choice("Rule", ASK, form()));
    for (const label of ["Read", "Write"]) {
      await click(choice("Class", label, form()));
      await fill(field(PATTERN, form()), "docs/**");
      await click(addButton());
    }
    expect(sent(s, "rules.add")).toEqual([
      {
        projectId: "p1",
        baseHash: HC,
        rule: { verdict: "deny", class: "shell", command: typed },
      },
      {
        projectId: "p1",
        baseHash: HC,
        rule: { verdict: "ask", class: "read", glob: "docs/**" },
      },
      {
        projectId: "p1",
        baseHash: HC,
        rule: { verdict: "ask", class: "write", glob: "docs/**" },
      },
    ]);
  });

  test("T-O9-49 with no rules file the base hash is null", async () => {
    const s = await rulesPage({ hash: null, rules: [] });
    await fill(field(WORDS, form()), "npm publish");
    await click(addButton());
    expect(sent(s, "rules.add")[0]?.baseHash).toBeNull();
  });

  test("T-O9-49 a line break in the command shows at the field and is never split into two rules", async () => {
    const s = await rulesPage();
    refuse(s, "rules.add", "invalidRule");
    await fill(field(WORDS, form()), "npm\npublish");
    expect(text(form())).toContain(`${COPY.S48}npm<U+000A>publish`);
    await click(addButton());
    for (const p of sent(s, "rules.add")) {
      expect(p.rule).toEqual({
        verdict: "deny",
        class: "shell",
        command: "npm\npublish",
      });
    }
    expect(sent(s, "rules.add").length).toBeLessThanOrEqual(1);
    expect([COPY.R12, COPY.S39.oneLine]).toContain(
      lineAt(field(WORDS, form())),
    );
  });

  test("T-O9-50 Add's errors keep what was typed", async () => {
    const s = await rulesPage();
    await fill(field(WORDS, form()), "npm publish");
    refuse(s, "rules.add", "invalidRule");
    await click(addButton());
    expect(lineAt(field(WORDS, form()))).toBe(COPY.R12);
    for (const [why, line] of [
      ["hashMismatch", COPY.R16],
      ["rulesHeld", COPY.R13],
      ["rulesUnreadable", COPY.R13],
      ["unknownProject", COPY.S50],
    ] as const) {
      refuse(s, "rules.add", why);
      const fetched = lists(s);
      await click(addButton());
      expect(text(form())).toContain(line);
      expect(lineAt(field(WORDS, form()))).toBeNull();
      expect(field(WORDS, form()).value).toBe("npm publish");
      if (why === "hashMismatch") {
        expect(lists(s)).toBe(fetched + 1);
      }
    }
  });
});

describe("R6, R7 and Undo", () => {
  test("T-O9-51 while the rules are held, their line leads and nothing can be edited", async () => {
    const s = await rulesPage({ state: "changedOutside" });
    await push(s, [
      rulesStatus("p1", "changedOutside", [
        { change: "added", rule: "allow npm test" },
      ]),
    ]);
    const line = must(section().querySelector(".notice.rules"));
    expect(before(line, table())).toBe(true);
    expect(rows()).toHaveLength(4);
    expect(editsOff()).toEqual(ALL_OFF);
    await click(button(line, "Acknowledge"));
    expect(sent(s, "rules.acknowledge")).toEqual([
      { projectId: "p1", hash: "h1" },
    ]);
    s.srv.rules.p1 = RL;
    await push(s, [rulesStatus("p1", "ok", [])]);
    expect(section().querySelector(".notice.rules")).toBeNull();
    expect(editsOff()).toEqual(ALL_ON);
    s.srv.rules.p1 = { ...RL, state: "unreadable", rules: [] };
    await push(s, [rulesStatus("p1", "unreadable", [])]);
    const bad = must(section().querySelector(".notice.rules"));
    expect(text(bad)).toContain("C:\\h\\rules\\p1.toml");
    expect(bad.querySelectorAll("button")).toHaveLength(0);
    expect(addButton().disabled).toBe(true);
    expect(text(section())).not.toContain(COPY.R15);
  });

  test("T-O9-52 the built-in part is three plain lines with no command names", async () => {
    await rulesPage();
    const head = Array.from(section().querySelectorAll("h3")).find(
      (h) => text(h) === COPY.R14[0],
    );
    const part = must(head?.parentElement);
    expect(Array.from(part.querySelectorAll("li")).map((l) => text(l))).toEqual(
      COPY.R14.slice(1),
    );
    expect(
      part.querySelectorAll("button, input, textarea, table"),
    ).toHaveLength(0);
    expect(text(part)).not.toMatch(
      /\b(?:python|node|pwsh|powershell|bash|ruby|perl|git|rm|curl|npm)\b/i,
    );
  });

  test("T-O9-53 a prompt's Undo for a rule removed from the list says it was already removed", async () => {
    const s = await rulesPage();
    const toChat = () =>
      click(must(document.querySelector('[data-chat="c2"] .chat-row')));
    await toChat();
    await push(s, [
      ev("c2", 1, {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "test it", origin: "typed" }],
      }),
      ev("c2", 2, { type: "taskState", taskId: "t1", state: "running" }),
      ev("c2", 3, { type: "messageStarted", messageId: "m1", role: "model" }),
      ev("c2", 4, {
        type: "toolCall",
        messageId: "m1",
        partIndex: 0,
        callId: "k2",
        name: "run_shell",
        args: { command: "npm test" },
      }),
      ev("c2", 5, askedA({ askId: "a1" })),
      ev("c2", 6, {
        type: "permissionAnswered",
        askId: "a1",
        answer: "alwaysAllow",
        ruleId: "r1",
      }),
    ]);
    s.fr.on("rules.remove", (p) => {
      if (p.askId !== undefined) {
        throw rpcError(-32602, "unknownRule");
      }
      return { hash: HC };
    });
    await openPage("alpha");
    await removeRule(RA1.display);
    await toChat();
    await openFolds();
    await click(must(document.querySelector(".ask-undo")));
    expect(sent(s, "rules.remove")).toEqual([
      { projectId: "p1", ruleId: "r1" },
      { projectId: "p1", ruleId: "r1", chatId: "c2", askId: "a1" },
    ]);
    expect(text(document.querySelector(".ask-folded"))).toBe(COPY.R9);
    expect(document.querySelector(".ask-undo")).toBeNull();
  });
});
