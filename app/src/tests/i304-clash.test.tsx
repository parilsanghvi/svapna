// @vitest-environment jsdom
// Issue 304 app tests (T-i304-47 to 57), written by the test agent from i304-bring-back-choices-tests.md: the list of clashing files, the choices and the press, and what the finished line says afterwards.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { BringBackClash } from "../generated/BringBackClash";
import type { ChatEvent } from "../generated/ChatEvent";
import {
  NO_PICKS,
  changedAgain,
  choicesOf,
  pick,
  picked,
} from "../model/clash";
import { must } from "./a4-fixtures";
import {
  RelayFailure,
  type Setup,
  chatInfo,
  ev,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  useComponentEnv,
} from "./harness";
import { usePc } from "./ui2-fixtures";

useComponentEnv();
usePc();

const FIRST = "Choose a version for each file first.";
const KEPT_FOR = "Your version of a replaced file is kept for 30 days.";
const BELOW =
  "Not brought back yet. Choose a version of the clashing files under the last finished task.";
const NEVER =
  /Couldn't bring|Still can't|workspace details|badChoice|keepNeedsAll|pathConflict|-326/;

const hash = (n: number): string => n.toString(16).padStart(40, "0");

function clash(
  path: string,
  n: number,
  patch: Partial<BringBackClash> = {},
): BringBackClash {
  return {
    path,
    kind: "changed",
    mine: hash(n),
    theirs: hash(n + 500),
    ...patch,
  };
}

const MIX: BringBackClash[] = [
  clash("src/b.txt", 1),
  clash("src/c.txt", 2, { theirs: null }),
  clash("src/new.txt", 3, { kind: "exists" }),
  clash("sub/d.txt", 4, { kind: "deleted", mine: null }),
];

function many(n: number): BringBackClash[] {
  return Array.from({ length: n }, (_, i) =>
    clash(`many/f${String(i).padStart(2, "0")}.txt`, i + 10),
  );
}

type Finished = Partial<Extract<ChatEvent, { type: "taskFinished" }>>;

function finished(taskId: string, o: Finished = {}): ChatEvent {
  return {
    type: "taskFinished",
    taskId,
    by: "agent",
    closedAs: "done",
    commit: hash(9),
    filesChanged: 7,
    checks: "noneRan",
    flags: [],
    ...o,
  };
}

function held(
  clashes: BringBackClash[],
  others = 1,
  total = 7,
  taskIds = ["t1"],
): ChatEvent {
  const paths = clashes.map((c) => c.path);
  return {
    type: "taskBringBackHeld",
    taskIds,
    reason: "clash",
    paths,
    clashes,
    total,
    others,
  };
}

type Brought = Partial<Extract<ChatEvent, { type: "taskBroughtBack" }>>;

function brought(o: Brought = {}): ChatEvent {
  return {
    type: "taskBroughtBack",
    taskIds: ["t1"],
    paths: ["a.txt"],
    branch: "main",
    ...o,
  };
}

let seqs: Record<string, number> = {};

async function tell(s: Setup, events: ChatEvent[], chat = "c1"): Promise<void> {
  await push(
    s,
    events.map((e) => {
      seqs[chat] = (seqs[chat] ?? 0) + 1;
      return ev(chat, seqs[chat] ?? 0, e);
    }),
  );
}

async function chat(events: ChatEvent[]): Promise<Setup> {
  document.body.innerHTML = "";
  seqs = {};
  const s = await setup((fr) => {
    fr.chats = ["c1", "c2"].map((id) => ({
      ...chatInfo(id, "idle", 0),
      folder: "proj",
    }));
  });
  await openChat(s, "c1");
  await tell(s, events);
  return s;
}

const clashing = (list = MIX, others = 1, total = 7): Promise<Setup> =>
  chat([finished("t1"), held(list, others, total)]);

const words = (el: Element | null | undefined): string =>
  (el?.textContent ?? "").replace(/\s+/g, " ").trim();

function block(): HTMLElement {
  const all = document.querySelectorAll<HTMLElement>(".task-bring-back.clash");
  expect(all).toHaveLength(1);
  return must(all[0]);
}

function groups(): HTMLElement[] {
  return Array.from(block().querySelectorAll<HTMLElement>('[role="group"]'));
}

function nameOf(el: HTMLElement): string {
  const by = el.getAttribute("aria-labelledby") ?? "";
  return words(document.getElementById(by));
}

const names = (): string[] => groups().map(nameOf);

function group(name: string): HTMLElement {
  const g = groups().find((el) => nameOf(el) === name);
  if (g === undefined) {
    throw new Error(`no row ${name}: ${names().join(", ")}`);
  }
  return g;
}

function named(root: ParentNode, name: string): HTMLButtonElement {
  const all = Array.from(root.querySelectorAll<HTMLButtonElement>("button"));
  const found = all.filter((b) => words(b) === name);
  if (found.length !== 1) {
    throw new Error(
      `${name}: ${String(found.length)} of ${all.map(words).join(", ")}`,
    );
  }
  return must(found[0]);
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.focus();
    b.click();
  });
  await settle();
}

const MINE = "Keep mine";
const SVAPNA = "Use svapna's";

const choose = (path: string, side: string): Promise<void> =>
  click(named(group(path), side));

function chosen(name: string): string | null {
  const on = Array.from(group(name).querySelectorAll("button")).filter(
    (b) => b.getAttribute("aria-pressed") === "true",
  );
  expect(on.length).toBeLessThanOrEqual(1);
  return on[0] === undefined ? null : words(on[0]);
}

const chosenAll = (): (string | null)[] =>
  names()
    .filter((n) => !n.startsWith("All "))
    .map(chosen);

function pressButton(): HTMLButtonElement {
  return must(block().querySelector<HTMLButtonElement>("button.primary"));
}

const announced = (): string =>
  Array.from(block().querySelectorAll('[role="status"]')).map(words).join("|");

const refuse = (s: Setup): void => {
  s.fr.on("task.bringBack", () => ({
    taskIds: ["t1"],
    broughtBack: false,
    reason: "clash",
  }));
};

describe("the list", () => {
  test("T-i304-47 names every file with its own line, and nothing is chosen", async () => {
    await clashing();
    expect(words(block().querySelector("p"))).toBe(
      "4 of 7 files clash with files in proj. Which version do you want?",
    );
    expect(names().slice(1)).toEqual(MIX.map((c) => c.path));
    for (const [path, why] of [
      ["src/b.txt", "You changed it since svapna last saw it"],
      ["src/c.txt", "You changed it, but svapna deleted it"],
      ["src/new.txt", "Already in your folder, with different content"],
      ["sub/d.txt", "You deleted it"],
    ] as const) {
      expect(words(group(path))).toBe(`${path}${why}${MINE}${SVAPNA}`);
      expect(chosen(path)).toBeNull();
    }
    expect(document.body.textContent).not.toMatch(NEVER);
  });

  test("T-i304-47 one file, and odd names as text", async () => {
    await clashing([clash("src/b.txt", 1)]);
    expect(words(block().querySelector("p"))).toBe(
      "1 of 7 files clashes with a file in proj. Which version do you want?",
    );
    await clashing([clash("src/b.txt", 1)], 0, 1);
    expect(words(block().querySelector("p"))).toBe(
      "The changed file clashes with a file in proj. Which version do you want?",
    );
    await clashing([clash("<b>x</b>.txt", 1), clash("a\u202etxt.exe", 2)]);
    expect(names()[0]).toBe("<b>x</b>.txt");
    expect(block().querySelector("b")).toBeNull();
    expect(block().textContent).not.toContain("\u202e");
  });

  test("T-i304-50 ten rows, then the rest, with the choices kept", async () => {
    await clashing(many(10));
    expect(names()).toHaveLength(11);
    expect(block().textContent).not.toMatch(/Show \d+ more/);
    await clashing(many(11));
    expect(named(block(), "Show 1 more")).toBeDefined();
    const s = await clashing(many(24), 0, 24);
    expect(names()).toHaveLength(11);
    for (const { path } of many(10)) {
      await choose(path, MINE);
    }
    expect(pressButton().disabled).toBe(true);
    await click(named(group("All 24 files"), SVAPNA));
    expect(words(pressButton())).toBe("Bring back 24 files");
    await click(named(block(), "Show 14 more"));
    expect(names()).toHaveLength(25);
    expect(chosenAll()).toEqual(many(24).map(() => SVAPNA));
    refuse(s);
    await click(pressButton());
    expect(s.fr.requests("task.bringBack")[0]?.choices).toHaveLength(24);
  });

  test("T-i304-50, 53 showing the rest leaves the focus in the list", async () => {
    await clashing(many(24));
    await click(named(block(), "Show 14 more"));
    expect(block().contains(document.activeElement)).toBe(true);
  });
});

describe("choosing", () => {
  test("T-i304-48 counts what will be written, and the 30 days while a file is replaced", async () => {
    await clashing();
    expect(pressButton().disabled).toBe(true);
    expect(block().textContent).toContain(FIRST);
    const why = pressButton().getAttribute("aria-describedby") ?? "";
    expect(words(document.getElementById(why))).toBe(FIRST);
    const set = async (side: string, but: string[] = []): Promise<void> => {
      for (const { path } of MIX) {
        await choose(path, but.includes(path) ? SVAPNA : side);
      }
    };
    await set(SVAPNA);
    expect(words(pressButton())).toBe("Bring back 5 files");
    expect(pressButton().disabled).toBe(false);
    expect(block().textContent).not.toContain(FIRST);
    expect(block().textContent).toContain(KEPT_FOR);
    await set(MINE, ["src/c.txt"]);
    expect(words(pressButton())).toBe("Bring back 2 files");
    expect(block().textContent).toContain(KEPT_FOR);
    await set(MINE);
    expect(words(pressButton())).toBe("Bring back 1 file");
    expect(block().textContent).not.toContain(KEPT_FOR);
    await clashing(MIX, 0, 4);
    await set(MINE);
    expect(words(pressButton())).toBe("Keep mine for all");
  });

  test("T-i304-48 one press sends each choice with the hashes as they came, and locks until the answer", async () => {
    const s = await clashing();
    await choose("src/b.txt", MINE);
    await choose("src/c.txt", SVAPNA);
    await choose("src/new.txt", SVAPNA);
    await choose("sub/d.txt", MINE);
    const d = s.fr.hold("task.bringBack");
    await click(pressButton());
    await click(pressButton());
    const keeps = ["mine", "svapna", "svapna", "mine"];
    expect(s.fr.requests("task.bringBack")).toEqual([
      {
        chatId: "c1",
        choices: MIX.map(({ path, mine, theirs }, i) => ({
          path,
          keep: keeps[i],
          mine,
          theirs,
        })),
      },
    ]);
    expect(
      Array.from(block().querySelectorAll("button")).every((b) => b.disabled),
    ).toBe(true);
    d.resolve({ taskIds: ["t1"], broughtBack: true });
    await settle();
    await tell(s, [brought()]);
    expect(document.querySelector(".task-bring-back.clash")).toBeNull();
  });

  test("T-i304-49 one row above the list sets every file", async () => {
    await clashing(many(2));
    expect(names()).toEqual(many(2).map((c) => c.path));
    await clashing(many(3));
    const all = "All 3 files";
    expect(names()[0]).toBe(all);
    for (const side of [SVAPNA, MINE]) {
      await choose(all, side);
      expect(chosenAll()).toEqual([side, side, side]);
      expect(chosen(all)).toBe(side);
    }
    await choose("many/f01.txt", SVAPNA);
    expect(chosenAll()).toEqual([MINE, SVAPNA, MINE]);
    expect(chosen(all)).toBeNull();
    await choose(all, SVAPNA);
    expect(chosenAll()).toEqual([SVAPNA, SVAPNA, SVAPNA]);
  });

  test("T-i304-53 each file is a named group of two choices, in reading order, with the button last", async () => {
    await clashing();
    const buttons = Array.from(block().querySelectorAll("button"));
    expect(buttons.map(words)).toEqual([
      ...Array.from({ length: 5 }, () => [MINE, SVAPNA]).flat(),
      words(pressButton()),
    ]);
    expect(buttons.every((b) => b.tabIndex === 0)).toBe(true);
    expect(names()).toEqual(["All 4 files", ...MIX.map((c) => c.path)]);
    expect(block().querySelector('[role="alert"]')).toBeNull();
  });
});

describe("a new list", () => {
  const all = async (side: string): Promise<void> => {
    await choose("All 4 files", side);
  };
  const again = (path: string): string =>
    `${path} changed again. Choose once more.`;

  test("T-i304-51 a, b: choices stay with their chat, and nowhere outside the running app", async () => {
    const s = await clashing();
    await all(MINE);
    await openChat(s, "c2");
    await tell(s, [finished("t1"), held(MIX)], "c2");
    expect(chosenAll()).toEqual([null, null, null, null]);
    await choose("src/b.txt", SVAPNA);
    await openChat(s, "c1");
    expect(chosenAll()).toEqual([MINE, MINE, MINE, MINE]);
    expect(s.fr.requests("task.bringBack")).toEqual([]);
    expect(localStorage).toHaveLength(0);
    expect(sessionStorage).toHaveLength(0);
    await clashing();
    expect(chosenAll()).toEqual([null, null, null, null]);
  });

  test("T-i304-51 c, d, f: only a file that changed again asks again, and it is said once", async () => {
    const s = await clashing();
    refuse(s);
    await all(SVAPNA);
    await click(pressButton());
    expect(announced()).toBe("");
    const next = MIX.map((c) =>
      c.path === "src/b.txt" ? { ...c, mine: hash(77) } : c,
    );
    await tell(s, [held(next)]);
    expect(chosenAll()).toEqual([null, SVAPNA, SVAPNA, SVAPNA]);
    expect(announced()).toBe(again("src/b.txt"));
    expect(words(block()).split("changed again")).toHaveLength(2);
    expect(pressButton().disabled).toBe(true);
    expect(document.body.textContent).not.toMatch(NEVER);
    await choose("src/b.txt", MINE);
    expect(announced()).toBe("");
    await tell(s, [held(next)]);
    expect(announced()).toBe("");
    expect(chosenAll()).toEqual([MINE, SVAPNA, SVAPNA, SVAPNA]);
    const three = next.map((c, i) =>
      i < 3 ? { ...c, mine: hash(80 + i) } : c,
    );
    await tell(s, [held(three)]);
    expect(announced()).toBe("3 files changed again. Choose once more.");
    await tell(s, [held([clash("a/first.txt", 90), ...next.slice(1)])]);
    expect(names().slice(1)).toEqual([
      "a/first.txt",
      "src/c.txt",
      "src/new.txt",
      "sub/d.txt",
    ]);
    expect(chosenAll()).toEqual([null, SVAPNA, SVAPNA, SVAPNA]);
    expect(announced()).toBe("");
  });

  test("T-i304-51 e: a press that opens a review card loses no choice", async () => {
    const s = await clashing();
    await all(SVAPNA);
    s.fr.on("task.bringBack", () => ({
      taskIds: ["t1"],
      broughtBack: false,
      reviewCardId: "r1",
    }));
    await click(pressButton());
    await tell(s, [held(MIX)]);
    expect(chosenAll()).toEqual([SVAPNA, SVAPNA, SVAPNA, SVAPNA]);
    expect(pressButton().disabled).toBe(false);
  });

  test("T-i304-51 g: once brought back the choices are gone", async () => {
    const s = await clashing();
    await all(SVAPNA);
    s.fr.on("task.bringBack", () => ({ taskIds: ["t1"], broughtBack: true }));
    await click(pressButton());
    await tell(s, [brought(), finished("t2"), held(MIX, 1, 7, ["t2"])]);
    expect(chosenAll()).toEqual([null, null, null, null]);
    expect(announced()).toBe("");
  });

  test("T-i304-52 a choice counts only with the same path and both hashes", () => {
    const one = clash("a.txt", 1);
    const picks = pick(NO_PICKS, [one], "svapna");
    expect(picked(picks, one)).toBe("svapna");
    for (const other of [
      { ...one, path: "b.txt" },
      { ...one, mine: hash(5) },
      { ...one, theirs: hash(5) },
      { ...one, mine: null },
      { ...one, theirs: null },
    ]) {
      expect(picked(picks, other)).toBeNull();
      expect(choicesOf(picks, [other])).toEqual([]);
      expect(changedAgain(picks, [other])).toEqual(
        other.path === "a.txt" ? ["a.txt"] : [],
      );
    }
    const gone = { ...one, mine: null };
    expect(picked(pick(NO_PICKS, [gone], "mine"), gone)).toBe("mine");
    expect(picked(pick(NO_PICKS, [gone], "mine"), one)).toBeNull();
    expect(choicesOf(picks, [])).toEqual([]);
    expect(changedAgain(picks, [])).toEqual([]);
    expect(choicesOf(picks, [one])).toEqual([
      { path: "a.txt", keep: "svapna", mine: one.mine, theirs: one.theirs },
    ]);
  });
});

describe("other lines", () => {
  test("T-i304-54 of several tasks held together only the last one asks", async () => {
    const three = ["t1", "t2", "t3"];
    const mine = (s: string[]): ChatEvent[] => s.map((id) => finished(id));
    for (const events of [
      [...mine(three), held(MIX, 1, 7, three)],
      [
        finished("t1"),
        held(MIX, 1, 7, ["t1"]),
        finished("t2"),
        held(MIX, 1, 7, ["t2"]),
        finished("t3"),
        held(MIX, 1, 7, three),
      ],
    ]) {
      const s = await chat(events);
      const dividers = Array.from(document.querySelectorAll(".task-divider"));
      expect(dividers).toHaveLength(3);
      expect(dividers[2]?.contains(block())).toBe(true);
      for (const d of dividers.slice(0, 2)) {
        expect(words(d.querySelector(".task-bring-back"))).toBe(BELOW);
        expect(d.querySelector(".task-bring-back button")).toBeNull();
      }
      await tell(s, [brought({ taskIds: three })]);
      expect(document.querySelector(".task-bring-back.held")).toBeNull();
    }
  });

  const waits: ChatEvent = {
    type: "taskBringBackHeld",
    taskIds: ["t2"],
    reason: "earlierNotBroughtBack",
    paths: [],
  };
  test.each<[string, ChatEvent[]]>([
    ["held behind it", [finished("t2"), waits]],
    ["closed with Close task", [finished("t2", { closedAs: "abandoned" })]],
  ])(
    "T-i304-54 a later task %s takes the list over, with the choices made",
    async (_, later) => {
      const s = await clashing();
      await choose("All 4 files", SVAPNA);
      await choose("src/b.txt", MINE);
      await tell(s, later);
      const parts = (): Element[] =>
        Array.from(document.querySelectorAll(".task-divider"));
      const pointer = (): void => {
        expect(parts()).toHaveLength(2);
        expect(words(parts()[0]?.querySelector(".task-bring-back"))).toBe(
          BELOW,
        );
        expect(parts()[0]?.querySelector(".task-bring-back button")).toBeNull();
      };
      pointer();
      expect(document.querySelector(".task-bring-back.clash")).toBeNull();
      refuse(s);
      await click(named(must(parts()[1]), "Bring back now"));
      expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c1" }]);
      await tell(s, [held(MIX, 2, 8, ["t1", "t2"])]);
      pointer();
      expect(parts()[1]?.contains(block())).toBe(true);
      expect(chosenAll()).toEqual([MINE, SVAPNA, SVAPNA, SVAPNA]);
      expect(announced()).toBe("");
      expect(words(pressButton())).toBe("Bring back 5 files");
      expect(pressButton().disabled).toBe(false);
    },
  );

  test("T-i304-54 a later task that changed nothing leaves the list where it is", async () => {
    const s = await clashing();
    await tell(s, [
      finished("t2", { commit: null, filesChanged: 0 }),
      finished("t3", { closedAs: "abandoned", commit: null, filesChanged: 0 }),
    ]);
    expect(block().querySelectorAll('[role="group"]')).toHaveLength(5);
  });

  test("T-i304-55 a path no choice settles says what to do, with a plain button", async () => {
    for (const [paths, detail, what] of [
      [
        ["src/B.txt"],
        undefined,
        "Rename or move src/B.txt in your folder, then try again.",
      ],
      [
        ["src/b.txt"],
        "it has more than one hard link",
        "Make src/b.txt an ordinary file on this PC, then try again.",
      ],
    ] as const) {
      const s = await chat([
        finished("t1"),
        {
          type: "taskBringBackHeld",
          taskIds: ["t1"],
          reason: "pathConflict",
          paths: [...paths],
          ...(detail === undefined ? {} : { detail }),
        },
      ]);
      const line = must(document.querySelector(".task-bring-back.held"));
      expect(words(line)).toContain(what);
      expect(words(line)).not.toMatch(/pathConflict|Keep mine|Use svapna's/);
      await click(named(line, "Bring back now"));
      expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c1" }]);
    }
  });

  test("T-i304-55 other reasons offer no choice; a clash takes their place and gets its choices back", async () => {
    const locked: ChatEvent = {
      type: "taskBringBackHeld",
      taskIds: ["t1"],
      reason: "checkoutNotReady",
      paths: ["src/b.txt"],
      detail:
        "svapna can't read src/b.txt, maybe because another program has it open",
    };
    const other = (reason: "applyFailed" | "changedSince"): ChatEvent => ({
      type: "taskBringBackHeld",
      taskIds: ["t1"],
      reason,
      paths: ["src/b.txt"],
    });
    const s = await chat([finished("t1"), locked]);
    const line = (): string =>
      words(document.querySelector(".task-bring-back"));
    expect(line()).toContain(
      "the folder isn't ready: svapna can't read src/b.txt, maybe because another program has it open",
    );
    expect(line()).toContain("workspace details");
    expect(line()).not.toContain(MINE);
    await tell(s, [other("changedSince")]);
    expect(line()).toContain("these files changed since svapna last saw them");
    refuse(s);
    await click(named(document, "Bring back now"));
    await tell(s, [held(MIX)]);
    expect(document.body.textContent).not.toMatch(NEVER);
    await choose("All 4 files", SVAPNA);
    await tell(s, [other("applyFailed")]);
    expect(line()).not.toContain(MINE);
    await tell(s, [held(MIX)]);
    expect(chosenAll()).toEqual([SVAPNA, SVAPNA, SVAPNA, SVAPNA]);
  });

  const UNTIL = "2027-01-22T19:00:00.000Z";
  const DIR = "C:\\home\\backups\\<1>";
  const IN = "In proj as uncommitted changes on main";
  test.each<[string, Brought, (string | RegExp)[]]>([
    ["an event from before", {}, [IN]],
    [
      "1 replaced, the day in the user's own zone",
      { replaced: ["a"], backupDir: DIR, backupUntil: UNTIL },
      [
        IN,
        /^Your versions of 1 file are kept until 23 January( 2027)? in C:\\home\\backups\\<1>\.$/,
      ],
    ],
    [
      "3 replaced",
      { replaced: ["a", "b", "c"], backupDir: DIR, backupUntil: UNTIL },
      [IN, /^Your versions of 3 files are kept until 23 January( 2027)? in /],
    ],
    [
      "1 kept",
      { kept: ["a"] },
      [
        IN,
        "You kept your own version of 1 file. svapna's checks didn't run with it.",
      ],
    ],
    [
      "2 kept, .env among them, 1 replaced",
      {
        kept: [".env", "b"],
        replaced: ["a"],
        backupDir: DIR,
        backupUntil: UNTIL,
      },
      [
        IN,
        /^You kept your own version of 2 files\. svapna's checks didn't run with (it|them)\.$/,
        /^Your versions of 1 file are kept until/,
      ],
    ],
    [
      "2 kept and nothing written",
      { paths: [], kept: ["a", "b"], nothingWritten: true },
      ["Nothing was written to proj. You kept your own version of 2 files."],
    ],
  ])("T-i304-56 %s", async (_, o, lines) => {
    const s = await chat([
      finished("t1"),
      brought(o),
      {
        type: "harnessNote",
        taskId: "t1",
        kind: "kept",
        text: "NOTE for the agent",
      },
    ]);
    expect(document.body.textContent).not.toContain("NOTE");
    const fold = document.querySelector<HTMLButtonElement>(
      '.task-divider h2 button[aria-expanded="false"]',
    );
    if (fold !== null) {
      await click(fold);
    }
    const found = Array.from(document.querySelectorAll(".task-bring-back p"));
    expect(found).toHaveLength(lines.length);
    for (const [i, line] of lines.entries()) {
      if (typeof line === "string") {
        expect(words(found[i])).toBe(line);
      } else {
        expect(words(found[i])).toMatch(line);
      }
    }
    expect(s.fr.requests("task.bringBack")).toEqual([]);
  });

  test("T-i304-57 errors are plain sentences, the choices stay, and the next press clears them", async () => {
    const s = await clashing();
    await choose("All 4 files", MINE);
    const seen = new Set<string>();
    for (const e of [
      rpcError(-32602, "keepNeedsAll"),
      rpcError(-32602, "badChoice"),
      new RelayFailure(-32603, "Internal error"),
    ]) {
      s.fr.on("task.bringBack", () => {
        throw e;
      });
      await click(pressButton());
      const line = words(document.querySelector(".task-error"));
      expect(line).toMatch(/^[A-Z].+/);
      expect(line).not.toMatch(NEVER);
      seen.add(line);
      expect(chosenAll()).toEqual([MINE, MINE, MINE, MINE]);
      const d = s.fr.hold("task.bringBack");
      await click(pressButton());
      expect(document.querySelector(".task-error")).toBeNull();
      d.reject(e);
      await settle();
    }
    expect(seen).toContain("Finish or close the open task first.");
    expect(seen.size).toBe(3);
  });
});
