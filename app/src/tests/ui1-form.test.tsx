// @vitest-environment jsdom
// UI-1 DF1 to DF5 and HC1 on the draft form (ui1-app-fixes-tests.md U1-48, U1-58 to U1-64, U1-78).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ProjectConfig } from "../generated/ProjectConfig";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { ProjectConfigState } from "../generated/ProjectConfigState";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import { must } from "./a4-fixtures";
import { conn, note, push, rpcError, settle } from "./harness";
import {
  CFG_A,
  COPY,
  DEF,
  HA,
  HB,
  HC,
  HS,
  HS_SHOWN,
  type Opts,
  PROP,
  type Setup9,
  UP,
  asking,
  button,
  buttons,
  cfgStatus,
  chatPane,
  chatRow,
  check,
  choice,
  click,
  drafted,
  field,
  fill,
  group,
  held,
  lastConfig,
  lastSet,
  next,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  pages,
  paneLine,
  plainText,
  retries,
  sent,
  setupCard,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

const [TESTS, CONSTRAINTS] = COPY.S7;
const [NAME, COMMAND] = COPY.S8;
const [TEST_FILES, CHECK_CONFIG] = COPY.S13;
const [EDIT, REMOVE, OWN] = COPY.F3;
const [ACCEPT, SKIP, CLOSE] = COPY.F9;
const CRITICAL = COPY.S16;
const COPIED = COPY.S29;
const INSTALL = COPY.S27;
const DELETED = "This chat was deleted";
const BETA = {
  projectId: "p2",
  folder: "C:\\work\\beta",
  projectPath: "C:\\work\\beta",
};

type FormOpts = Opts & { proposal?: ProjectConfigProposal };

// p1's draft with no settings file, so the form offers Skip.
async function firstRun(o: FormOpts = {}): Promise<Setup9> {
  const s = await open9({
    chats: [o9Info("c1"), o9Info("c3"), o1Info()],
    stored: { o1: drafted(o.proposal) },
    open: "o1",
    ...o,
  });
  await review();
  return s;
}

// p2's draft over its saved settings, so the form offers Close.
function reRun(o: FormOpts = {}): Promise<Setup9> {
  return firstRun({
    chats: [o9Info("c1"), o9Info("c3"), o1Info(BETA)],
    ...o,
  });
}

async function review(): Promise<void> {
  await click(button(chatPane(), COPY.B5));
}

function p2Is(
  s: Setup9,
  state: ProjectConfigState,
  o: Partial<ProjectConfigStatusParams> = {},
  config: ProjectConfig = CFG_A,
): Promise<number> {
  const now = {
    hash: HB,
    ...(state === "unreadable"
      ? { hash: null, problem: { kind: "syntax" as const } }
      : {}),
    ...o,
  };
  s.srv.configs.p2 = {
    status: status("p2", state, now),
    config: state === "unreadable" ? null : config,
  };
  return push(s, [cfgStatus("p2", state, now)]);
}

function items(list: string): HTMLElement[] {
  return Array.from(group(list).querySelectorAll<HTMLElement>(".draft-item"));
}

function value(i: Element): string {
  return must(i.querySelector(".draft-text > code")).textContent;
}

function item(list: string, v: string): HTMLElement {
  return must(items(list).find((i) => value(i) === v));
}

function box(i: Element): HTMLInputElement | null {
  return i.querySelector<HTMLInputElement>("input[type=checkbox]");
}

function tick(list: string, v: string): HTMLInputElement {
  return must(box(item(list, v)));
}

function ticked(list: string): string[] {
  return items(list)
    .filter((i) => box(i)?.checked === true)
    .map(value);
}

function saved(list: string): string[] {
  return items(list)
    .filter((i) => box(i) === null)
    .map(value);
}

function criteria(): HTMLTextAreaElement {
  return field(COPY.S10) as HTMLTextAreaElement;
}

function accept(): HTMLButtonElement {
  return button(page(), ACCEPT);
}

function onForm(): boolean {
  return (
    pages().length === 1 &&
    text(page().querySelector("h1")).startsWith("Settings drafted for ")
  );
}

function ownRow(list: string): HTMLElement {
  return must(group(list).querySelector<HTMLElement>(".draft-own"));
}

async function more(): Promise<void> {
  await click(must(page().querySelector("section > button[aria-expanded]")));
}

async function ownGlob(list: string, v: string): Promise<void> {
  await click(button(group(list), OWN));
  await fill(must(ownRow(list).querySelector("textarea")), v);
}

async function editTo(list: string, from: string, to: string): Promise<void> {
  const i = item(list, from);
  await click(button(i, EDIT));
  await fill(must(i.querySelector("textarea")), to);
}

async function esc(): Promise<void> {
  fireEvent.keyDown(document.activeElement ?? document.body, {
    key: "Escape",
  });
  await settle();
}

describe("U1-48 the draft form's line (HC1, SP1)", () => {
  test("one line at its top, Accept off; Open settings and Back bring the form as it was", async () => {
    const s = await firstRun();
    await click(tick(TEST_FILES, "**/*.spec.ts"));
    await click(button(item(TESTS, "pnpm lint"), EDIT));
    await fill(field(COMMAND, item(TESTS, "pnpm lint")), "pnpm lint --fix");
    await ownGlob(CRITICAL, "mine/**");
    await fill(criteria(), "my words");
    s.srv.configs.p1 = {
      status: status("p1", "changedOutside", { hash: HB }),
      config: DEF,
    };
    await push(s, [cfgStatus("p1", "changedOutside", { hash: HB })]);
    const line = must(paneLine(page()));
    expect(text(line)).toBe(`${COPY.HC1("alpha")} ${COPY.H10}`);
    expect(
      text(must(page().querySelector("header")).nextElementSibling).startsWith(
        text(line),
      ),
    ).toBe(true);
    expect(held()).toBeNull();
    expect(buttons(page(), COPY.H5)).toEqual([]);
    expect(accept().disabled).toBe(true);
    await click(button(line, COPY.H10));
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("alpha"));
    await click(button(page(), COPY.SP1));
    expect(onForm()).toBe(true);
    expect(ticked(TEST_FILES)).toEqual(["**/*.spec.ts"]);
    expect(text(group(TESTS))).toContain("pnpm lint --fix");
    expect(text(group(CRITICAL))).toContain("mine/**");
    expect(criteria().value).toBe("my words");
    expect(accept().disabled).toBe(true);
    nothingWritten(s);
  });
});

const TWOS: ProjectConfigProposal = {
  test: PROP.test,
  constraint: [
    { name: "types", command: "pnpm tsc" },
    { name: "fmt", command: "pnpm fmt" },
  ],
  testFiles: ["tests/**", "**/*.spec.ts"],
  checkConfig: ["a.json", "b.json"],
  criticalPaths: ["auth/**", "pay/**"],
  install: "pnpm install",
  copyIgnored: [".env", ".env.local"],
};

describe("U1-58 Tick all (DF1, DF2)", () => {
  const LISTS = [
    TESTS,
    CONSTRAINTS,
    TEST_FILES,
    CHECK_CONFIG,
    CRITICAL,
    COPIED,
    INSTALL,
  ];
  const all = () => LISTS.flatMap(ticked);

  test("beside three lists only; it ticks and unticks that list's suggestions and nothing else", async () => {
    const s = await firstRun({ proposal: TWOS });
    expect(all()).toEqual([]);
    for (const list of LISTS) {
      expect(buttons(group(list), COPY.DF1), list).toHaveLength(
        [TEST_FILES, CHECK_CONFIG, CRITICAL].includes(list) ? 1 : 0,
      );
    }
    expect(buttons(page(), COPY.DF1)).toHaveLength(3);
    await ownGlob(TEST_FILES, "mine/**");
    const own = () => must(ownRow(TEST_FILES).querySelector("textarea"));
    await click(field(COPY.F4));
    await click(tick(TESTS, "pnpm lint"));
    const others = () => [
      ...LISTS.filter((l) => l !== TEST_FILES).flatMap(ticked),
      (field(COPY.F4) as HTMLInputElement).checked,
      own().value,
    ];
    const before = others();
    await click(button(group(TEST_FILES), COPY.DF1));
    expect(ticked(TEST_FILES)).toEqual(TWOS.testFiles);
    expect(others()).toEqual(before);
    expect(buttons(group(TEST_FILES), COPY.DF1)).toEqual([]);
    await click(button(group(TEST_FILES), COPY.DF2));
    expect(ticked(TEST_FILES)).toEqual([]);
    expect(others()).toEqual(before);
    nothingWritten(s);
  });

  test("its words follow ticks made by hand", async () => {
    await firstRun({ proposal: TWOS });
    const words = () =>
      [COPY.DF1, COPY.DF2].filter(
        (w) => buttons(group(CHECK_CONFIG), w).length === 1,
      );
    await click(tick(CHECK_CONFIG, "a.json"));
    expect(words()).toEqual([COPY.DF1]);
    await click(tick(CHECK_CONFIG, "b.json"));
    expect(words()).toEqual([COPY.DF2]);
    await click(tick(CHECK_CONFIG, "a.json"));
    expect(words()).toEqual([COPY.DF1]);
    await click(button(group(CHECK_CONFIG), COPY.DF1));
    expect(ticked(CHECK_CONFIG)).toEqual(["a.json", "b.json"]);
  });

  test("a list with one suggestion or none has no button", async () => {
    await firstRun({
      proposal: { ...TWOS, checkConfig: [], criticalPaths: ["a"] },
    });
    for (const list of [CHECK_CONFIG, CRITICAL]) {
      expect(buttons(page(), COPY.DF1)).toHaveLength(1);
      expect(buttons(group(list), COPY.DF1)).toEqual([]);
    }
  });

  test("U1-76 hostile suggestions stay escaped after the press", async () => {
    await firstRun({
      proposal: { ...TWOS, testFiles: [HS, `${HS}2`] },
    });
    await click(button(group(TEST_FILES), COPY.DF1));
    expect(ticked(TEST_FILES)).toEqual([HS_SHOWN, `${HS_SHOWN}2`]);
    plainText(group(TEST_FILES));
  });
});

type Touch = [string, () => Promise<void>];

const TOUCHES: Touch[] = [
  ["a tick on a glob", () => click(tick(TEST_FILES, "**/*.spec.ts"))],
  ["a tick on a check", () => click(tick(TESTS, "pnpm lint"))],
  ["an edited suggestion", () => editTo(TEST_FILES, "**/*.spec.ts", "x/**")],
  ["an added glob", () => ownGlob(CRITICAL, "mine/**")],
  ["an added check", () => click(button(group(TESTS), OWN))],
  ["criteria text", () => fill(criteria(), "my words")],
  ["the criteria tick", () => click(field(COPY.F4))],
  [
    "the review minimum",
    async () => {
      await more();
      await click(choice(COPY.S18, COPY.S19[1]));
    },
  ],
  [
    "the default mode",
    async () => {
      await more();
      await click(choice(COPY.S21, COPY.S22[1]));
    },
  ],
  [
    "the gate retries",
    async () => {
      await more();
      await retries(4);
    },
  ],
  [
    "the escalation",
    async () => {
      await more();
      await click(choice(COPY.S25, COPY.S26[1]));
    },
  ],
];

const NOTHING: Touch[] = [
  ["nothing", () => Promise.resolve()],
  [
    "a tick put on and taken off",
    async () => {
      await click(tick(TESTS, "pnpm lint"));
      await click(tick(TESTS, "pnpm lint"));
    },
  ],
  [
    "criteria typed and taken back",
    async () => {
      const was = criteria().value;
      await fill(criteria(), "x");
      await fill(criteria(), was);
    },
  ],
];

describe("U1-59 when Skip and Close ask (DF3, N5)", () => {
  test.each(TOUCHES)("%s: both ask, and send nothing yet", async (_, touch) => {
    for (const [run, name, go] of [
      [firstRun, SKIP, COPY.DF5],
      [reRun, CLOSE, COPY.DF4],
    ] as const) {
      const s = await run();
      await touch();
      await click(button(page(), name));
      const q = must(asking());
      expect(text(q)).toBe(`${COPY.DF3}${go}${COPY.DF6}`);
      expect(onForm()).toBe(true);
      nothingWritten(s);
      next();
    }
  });

  test("a removed saved item, on Close", async () => {
    const s = await reRun();
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    await click(button(page(), CLOSE));
    expect(asking()).not.toBeNull();
    nothingWritten(s);
  });

  test.each(NOTHING)("%s: neither asks", async (_, touch) => {
    const first = await firstRun();
    await touch();
    await click(button(page(), SKIP));
    expect(asking()).toBeNull();
    expect(sent(first, "projectConfig.set")).toEqual([
      { projectId: "p1", baseHash: null, config: DEF },
    ]);
    expect(pages()).toHaveLength(0);
    next();
    const again = await reRun();
    await touch();
    await click(button(page(), CLOSE));
    expect(asking()).toBeNull();
    expect(pages()).toHaveLength(0);
    nothingWritten(again);
  });
});

describe("U1-60 the confirmation (DF3, P2.6 T4)", () => {
  const RUNS = [
    [firstRun, SKIP, COPY.DF5],
    [reRun, CLOSE, COPY.DF4],
  ] as const;

  async function asked(
    [run, name]: (typeof RUNS)[number],
    o: FormOpts = {},
  ): Promise<Setup9> {
    const s = await run(o);
    await click(tick(TESTS, "pnpm lint"));
    await fill(criteria(), "my words");
    await click(button(page(), name));
    return s;
  }

  const asWas = (s: Setup9) => {
    expect(asking()).toBeNull();
    expect(onForm()).toBe(true);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(criteria().value).toBe("my words");
    nothingWritten(s);
  };

  test("Keep editing has focus; Enter at once, Esc and the button close it and change nothing", async () => {
    for (const run of RUNS) {
      const s = await asked(run);
      const [, name, go] = run;
      const keep = () => button(must(asking()), COPY.DF6);
      expect(document.activeElement).toBe(keep());
      expect(buttons(must(asking()), go)).toHaveLength(1);
      await click(must(document.activeElement));
      asWas(s);
      await click(button(page(), name));
      await esc();
      asWas(s);
      await click(button(page(), name));
      await click(keep());
      asWas(s);
      next();
    }
  });

  test.each(["o1", "c1"])(
    "Skip and drop it writes the defaults once and returns to %s",
    async (open) => {
      const s = await asked(RUNS[0], { open });
      await click(button(must(asking()), COPY.DF5));
      expect(sent(s, "projectConfig.set")).toEqual([
        { projectId: "p1", baseHash: null, config: DEF },
      ]);
      expect(pages()).toHaveLength(0);
      expect(s.store.getSnapshot().openChatId).toBe(open);
    },
  );

  test("Leave sends nothing, returns to the chat, and the edits are gone", async () => {
    const s = await asked(RUNS[1]);
    await click(button(must(asking()), COPY.DF4));
    nothingWritten(s);
    expect(pages()).toHaveLength(0);
    expect(s.store.getSnapshot().openChatId).toBe("o1");
    await review();
    expect(ticked(TESTS)).toEqual([]);
    expect(criteria().value).toBe(CFG_A.criteria);
  });

  test("disconnected: Skip and drop it is off, the others work, and nothing goes out after a reconnect", async () => {
    for (const run of RUNS) {
      const [, , go] = run;
      const s = await asked(run);
      await push(s, [conn("reconnecting")]);
      const q = must(asking());
      expect(button(q, go).disabled).toBe(go === COPY.DF5);
      expect(button(q, COPY.DF6).disabled).toBe(false);
      await click(button(q, go));
      await push(s, [UP]);
      nothingWritten(s);
      expect(onForm()).toBe(go === COPY.DF5);
      next();
    }
  });

  test("a save in flight: Skip and drop it is off, Leave works and its late answer opens nothing", async () => {
    for (const run of RUNS) {
      const [, , go] = run;
      const s = await asked(run);
      const d = s.fr.hold("projectConfig.set");
      await click(accept());
      expect(sent(s, "projectConfig.set")).toHaveLength(1);
      const q = must(asking());
      expect(button(q, go).disabled).toBe(go === COPY.DF5);
      expect(button(q, COPY.DF6).disabled).toBe(false);
      if (go === COPY.DF4) {
        await click(button(q, go));
        expect(pages()).toHaveLength(0);
        d.resolve({ hash: HC });
        await settle();
        expect(pages()).toHaveLength(0);
        expect(s.store.getSnapshot().openChatId).toBe("o1");
      }
      expect(sent(s, "projectConfig.set")).toHaveLength(1);
      next();
    }
  });

  test("leaving by the sidebar asks nothing and keeps the edits", async () => {
    const s = await asked(RUNS[1]);
    await click(chatRow("c1"));
    expect(asking()).toBeNull();
    await click(chatRow("o1"));
    await review();
    asWas(s);
  });

  test("a failed Skip leaves the form, its edits and an error line (Q14)", async () => {
    const s = await asked(RUNS[0]);
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "io");
    });
    await click(button(must(asking()), COPY.DF5));
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
    expect(onForm()).toBe(true);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(criteria().value).toBe("my words");
    expect(
      Array.from(page().querySelectorAll(".field-error")).filter(
        (e) => text(e) !== "",
      ),
    ).toHaveLength(1);
  });
});

describe("U1-61 a form left open (DF4, N5)", () => {
  const touch = async () => {
    await click(tick(TESTS, "pnpm lint"));
    await editTo(TEST_FILES, "**/*.spec.ts", "x/**");
  };
  const same = () => {
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(text(group(TEST_FILES))).toContain("x/**");
  };

  test("the same edits from o1's row and from a new chat's Review the draft", async () => {
    await firstRun();
    await touch();
    await click(chatRow("c1"));
    await click(button(must(setupCard()), COPY.C5[1]));
    expect(asking()).toBeNull();
    same();
    await click(chatRow("o1"));
    await review();
    same();
  });

  test("gone after Accept, a confirmed Skip and a confirmed Close", async () => {
    for (const [run, leave] of [
      [firstRun, null],
      [firstRun, [SKIP, COPY.DF5]],
      [reRun, [CLOSE, COPY.DF4]],
    ] as const) {
      await run();
      await touch();
      if (leave === null) {
        await click(accept());
      } else {
        await click(button(page(), leave[0]));
        await click(button(must(asking()), leave[1]));
      }
      await click(chatRow("o1"));
      await review();
      expect(ticked(TESTS)).toEqual([]);
      expect(text(group(TEST_FILES))).not.toContain("x/**");
      next();
    }
  });

  test("a new window shows none (N6)", async () => {
    await firstRun();
    await touch();
    next();
    await firstRun();
    expect(ticked(TESTS)).toEqual([]);
  });
});

const o2 = { ...o1Info(BETA), chatId: "o2" };

function twoDrafts(open = "o1"): Promise<Setup9> {
  return firstRun({
    chats: [o9Info("c1"), o9Info("c3"), o1Info(), o2],
    stored: { o1: drafted(), o2: drafted() },
    open,
  });
}

describe("U1-62 another draft (DF4, N5)", () => {
  test("with edits: it asks; Keep editing keeps them, Leave drops them and opens the other", async () => {
    const s = await twoDrafts();
    await click(tick(TESTS, "pnpm lint"));
    await click(chatRow("o2"));
    await review();
    const q = must(asking());
    expect(text(q)).toBe(`${COPY.DF3}${COPY.DF4}${COPY.DF6}`);
    expect(document.activeElement).toBe(button(q, COPY.DF6));
    await click(button(q, COPY.DF6));
    expect(asking()).toBeNull();
    expect(pages()).toHaveLength(0);
    await click(chatRow("o1"));
    await review();
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    await click(chatRow("o2"));
    await review();
    await click(button(must(asking()), COPY.DF4));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("beta"));
    expect(ticked(TESTS)).toEqual([]);
    await click(chatRow("o1"));
    await review();
    expect(asking()).toBeNull();
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(ticked(TESTS)).toEqual([]);
    nothingWritten(s);
  });

  test("from a new chat's setup card it asks too", async () => {
    const s = await twoDrafts("o2");
    await click(tick(TESTS, "pnpm lint"));
    await click(chatRow("c1"));
    await click(button(must(setupCard()), COPY.C5[1]));
    expect(text(must(asking()))).toBe(`${COPY.DF3}${COPY.DF4}${COPY.DF6}`);
    await click(button(must(asking()), COPY.DF4));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    nothingWritten(s);
  });

  test("untouched, or once its chat is deleted: no question", async () => {
    await twoDrafts();
    await click(chatRow("o2"));
    await review();
    expect(asking()).toBeNull();
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("beta"));
    next();
    const s = await twoDrafts();
    await click(tick(TESTS, "pnpm lint"));
    await click(chatRow("o2"));
    await push(s, [note("chat.deleted", { chatId: "o1" })]);
    await review();
    expect(asking()).toBeNull();
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("beta"));
  });
});

describe("U1-78 the draft's chat is deleted (DF4, P2.6 X4)", () => {
  const times = (s: string) =>
    must(document.body.textContent).split(s).length - 1;

  test.each(["o1", "c1"])(
    "with the form on screen, opened from %s: the start screen, said once, the edits gone",
    async (open) => {
      const s = await twoDrafts(open);
      await click(tick(TESTS, "pnpm lint"));
      await editTo(TEST_FILES, "**/*.spec.ts", "x/**");
      await push(s, [note("chat.deleted", { chatId: "o1" })]);
      expect(asking()).toBeNull();
      expect(pages()).toHaveLength(0);
      const h = Array.from(document.querySelectorAll("h1")).map((e) => text(e));
      expect(h).toEqual(["Start with a folder"]);
      expect(times(DELETED)).toBe(1);
      await click(chatRow("o2"));
      expect(times(DELETED)).toBe(0);
      await review();
      expect(asking()).toBeNull();
      expect(ticked(TESTS)).toEqual([]);
      nothingWritten(s);
    },
  );

  test("with the form left by the sidebar: the chat stays on screen", async () => {
    const s = await twoDrafts();
    await click(tick(TESTS, "pnpm lint"));
    await click(chatRow("c1"));
    await push(s, [note("chat.deleted", { chatId: "o1" })]);
    expect(s.store.getSnapshot().openChatId).toBe("c1");
    expect(document.querySelector(".composer textarea")).not.toBeNull();
    expect(times(DELETED)).toBe(0);
    await click(chatRow("o2"));
    await review();
    expect(asking()).toBeNull();
    nothingWritten(s);
  });
});

describe("U1-63 after Acknowledge (DF5, HC1)", () => {
  test("the form takes the new settings and keeps all six edits, with no Reload press", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await editTo(TEST_FILES, "**/*.spec.ts", "x/**");
    await click(tick(TEST_FILES, "x/**"));
    await click(button(group(TESTS), OWN));
    await fill(field(NAME, ownRow(TESTS)), "smoke");
    await fill(field(COMMAND, ownRow(TESTS)), "pnpm smoke");
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    await fill(criteria(), "my words");
    await more();
    await retries(4);
    const now: ProjectConfig = {
      ...CFG_A,
      test: [...CFG_A.test, check("slow", "pnpm slow")],
      criteria: "changed outside",
    };
    await p2Is(s, "changedOutside", {}, now);
    expect(accept().disabled).toBe(true);
    expect(saved(TESTS)).toEqual(["pnpm test"]);
    s.fr.on("projectConfig.acknowledge", () => {
      s.srv.configs.p2 = {
        status: status("p2", "ok", { hash: HB }),
        config: now,
      };
      queueMicrotask(() => {
        s.fr.push([cfgStatus("p2", "ok", { hash: HB })]);
      });
      return {};
    });
    await click(button(must(paneLine(page())), COPY.H10));
    await click(button(must(held()), COPY.H5));
    await click(button(page(), COPY.SP1));
    expect(onForm()).toBe(true);
    expect(buttons(page(), COPY.S38)).toEqual([]);
    expect(saved(TESTS)).toEqual(["pnpm test", "pnpm slow"]);
    expect(criteria().value).toBe("my words");
    expect(accept().disabled).toBe(false);
    await click(accept());
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
    expect(lastSet(s)).toEqual({
      projectId: "p2",
      baseHash: HB,
      config: {
        ...now,
        test: [
          check("unit", "pnpm test"),
          check("slow", "pnpm slow"),
          check("lint", "pnpm lint"),
          check("smoke", "pnpm smoke"),
        ],
        testFiles: ["tests/**", "x/**"],
        criteria: "my words",
        gateRetries: 4,
      },
    });
  });
});

describe("U1-64 changed while the form is open (DF5)", () => {
  test("ok at a new hash: the base is re-read, the edits stay, Accept sends it", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await p2Is(s, "ok", { hash: HC }, { ...CFG_A, install: "npm ci" });
    expect(buttons(page(), COPY.S38)).toEqual([]);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(saved(INSTALL)).toEqual(["npm ci"]);
    await click(accept());
    expect(lastSet(s).baseHash).toBe(HC);
    expect(lastConfig(s).install).toBe("npm ci");
  });

  test("unreadable, then ok: HC-3 and Accept off, then on, the edits kept", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await p2Is(s, "unreadable");
    expect(text(paneLine(page()))).toBe(`${COPY.HC3("beta")} ${COPY.H10}`);
    expect(accept().disabled).toBe(true);
    await p2Is(s, "ok", { hash: HC });
    expect(paneLine(page())).toBeNull();
    expect(accept().disabled).toBe(false);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    await click(accept());
    expect(lastSet(s).baseHash).toBe(HC);
  });

  test("a new saved glob equal to a ticked suggestion shows and is sent once", async () => {
    const s = await reRun();
    await click(tick(TEST_FILES, "**/*.spec.ts"));
    const both = ["tests/**", "**/*.spec.ts"];
    await p2Is(s, "ok", { hash: HC }, { ...CFG_A, testFiles: both });
    expect(items(TEST_FILES).map(value)).toEqual(both);
    expect(saved(TEST_FILES)).toEqual(both);
    await click(accept());
    expect(lastConfig(s).testFiles).toEqual(both);
  });

  test("nothing touched, then other values, then Close: no question", async () => {
    const s = await reRun();
    await p2Is(
      s,
      "ok",
      { hash: HC },
      { ...CFG_A, criteria: "other", gateRetries: 9, testFiles: ["z/**"] },
    );
    await click(button(page(), CLOSE));
    expect(asking()).toBeNull();
    expect(pages()).toHaveLength(0);
    nothingWritten(s);
  });

  test("changed while the form is away: the new base is there on return", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await click(chatRow("c1"));
    await p2Is(s, "ok", { hash: HC }, { ...CFG_A, install: "npm ci" });
    await click(chatRow("o1"));
    await review();
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(saved(INSTALL)).toEqual(["npm ci"]);
    await click(accept());
    expect(lastSet(s).baseHash).toBe(HC);
  });

  test("hashMismatch before the status: nothing lost, then Accept sends the new hash with no Reload press", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await fill(criteria(), "my words");
    const d = s.fr.hold("projectConfig.set");
    await click(accept());
    d.reject(rpcError(-32602, "hashMismatch"));
    await settle();
    expect(onForm()).toBe(true);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(criteria().value).toBe("my words");
    await p2Is(s, "ok", { hash: HC });
    expect(buttons(page(), COPY.S38)).toEqual([]);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    expect(criteria().value).toBe("my words");
    await click(accept());
    expect(sent(s, "projectConfig.set").map((p) => p.baseHash)).toEqual([
      HA,
      HC,
    ]);
  });

  test("the status before the hashMismatch: the same", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    const d = s.fr.hold("projectConfig.set");
    await click(accept());
    await p2Is(s, "ok", { hash: HC });
    d.reject(rpcError(-32602, "hashMismatch"));
    await settle();
    expect(buttons(page(), COPY.S38)).toEqual([]);
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    await click(accept());
    expect(lastSet(s).baseHash).toBe(HC);
  });

  test("a question open while the settings change keeps the edits", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await click(button(page(), CLOSE));
    await p2Is(s, "ok", { hash: HC });
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    act(() => {
      must(asking())
        .querySelector<HTMLButtonElement>("button:last-of-type")
        ?.focus();
    });
    await esc();
    expect(asking()).toBeNull();
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    await openPage("beta");
    await click(button(page(), COPY.SP1));
    expect(ticked(TESTS)).toEqual(["pnpm lint"]);
    nothingWritten(s);
  });
});
