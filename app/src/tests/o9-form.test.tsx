// @vitest-environment jsdom
// O9b: the form over an onboarding draft (o9-app-tests.md T-O9-77 to 93, and its rows of 04 and 124 to 127).
import { describe, expect, test } from "vitest";
import type { ProjectConfig } from "../generated/ProjectConfig";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { ProjectConfigState } from "../generated/ProjectConfigState";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import { V, before, must, notice, noticeButton } from "./a4-fixtures";
import {
  HELLO,
  conn,
  disconnected,
  push,
  rpcError,
  settle,
  shownText,
} from "./harness";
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
  PROP0,
  type Setup9,
  asking,
  button,
  buttons,
  cfgStatus,
  change,
  chatPane,
  chatRow,
  check,
  choice,
  choices,
  click,
  drafted,
  field,
  fill,
  gear,
  group,
  held,
  lastConfig,
  lastSet,
  lineAt,
  next,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  pages,
  paneLine,
  picked,
  plainText,
  retries,
  sent,
  setupCard,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";
import { w } from "./d10b-copy";

useO9Env();

const UP = conn("connected", { daemon: HELLO, notice: null });
const [TESTS, CONSTRAINTS] = COPY.S7;
const [NAME, COMMAND, FOLDER, MINUTES] = COPY.S8;
const [TEST_FILES, CHECK_CONFIG] = COPY.S13;
const [EDIT, REMOVE, OWN] = COPY.F3;
const [ACCEPT, SKIP, CLOSE] = COPY.F9;
const GLOBS = [TEST_FILES, CHECK_CONFIG, COPY.S16, COPY.S29];
const BETA = "C:\\work\\beta";

type FormOpts = Opts & { proposal?: ProjectConfigProposal };

// The form over o1's draft: p1 with no settings file, opened from o1's row.
async function firstRun(o: FormOpts = {}): Promise<Setup9> {
  const s = await open9({
    chats: [o9Info("c1"), o1Info()],
    stored: { o1: drafted(o.proposal) },
    open: "o1",
    ...o,
  });
  await click(button(chatPane(), COPY.B5));
  return s;
}

// The same over p2's saved settings.
async function reRun(o: FormOpts = {}): Promise<Setup9> {
  return firstRun({
    chats: [
      o9Info("c1"),
      o9Info("c3"),
      o1Info({ projectId: "p2", folder: BETA, projectPath: BETA }),
    ],
    ...o,
  });
}

// What the daemon says of p2 from now on.
function p2Is(
  s: Pick<Setup9, "srv">,
  state: ProjectConfigState,
  o: Partial<ProjectConfigStatusParams> = {},
  config: ProjectConfig = CFG_A,
): void {
  const unreadable = state === "unreadable";
  s.srv.configs.p2 = {
    status: status("p2", state, {
      hash: HB,
      ...(unreadable ? { problem: { kind: "syntax" } } : {}),
      ...o,
    }),
    config: unreadable ? null : config,
  };
}

function items(list: string): HTMLElement[] {
  return Array.from(group(list).querySelectorAll<HTMLElement>(".entry"));
}

function values(list: string): (string | null)[] {
  return items(list).map(
    (i) => must(i.querySelector(".entry-text > code")).textContent,
  );
}

function item(list: string, value: string): HTMLElement {
  return must(items(list)[values(list).indexOf(value)]);
}

function box(row: Element): HTMLInputElement | null {
  return row.querySelector<HTMLInputElement>("input[type=checkbox]");
}

function tick(list: string, value: string): HTMLInputElement {
  return must(box(item(list, value)));
}

function suggested(list: string): (string | null)[] {
  const rows = items(list);
  return values(list).filter((_, i) => box(must(rows[i])) !== null);
}

function saved(list: string): (string | null)[] {
  const rows = items(list);
  return values(list).filter((_, i) => box(must(rows[i])) === null);
}

function asked(): HTMLInputElement {
  return field(COPY.F4) as HTMLInputElement;
}

function criteria(): HTMLTextAreaElement {
  return field(COPY.S10) as HTMLTextAreaElement;
}

function accept(): HTMLButtonElement {
  return button(page(), ACCEPT);
}

function form(): string {
  return text(page());
}

async function more(): Promise<void> {
  await click(must(page().querySelector("section > button[aria-expanded]")));
}

function onlyField(root: ParentNode): HTMLTextAreaElement {
  const all = root.querySelectorAll("textarea");
  expect(all).toHaveLength(1);
  return must(all[0]);
}

function ownRow(list: string): HTMLElement {
  return must(group(list).querySelector<HTMLElement>(".entry-form"));
}

describe("F1 to F4: what the form shows and what Accept sends", () => {
  test("T-O9-77 the form is the main pane's one view, titled for the project", async () => {
    await firstRun({ chats: [o9Info("c1"), o9Info("c3"), o1Info()] });
    expect(pages()).toHaveLength(1);
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(document.querySelector("section.chat")).toBeNull();
    expect(document.querySelector("nav.sidebar")).not.toBeNull();
    await click(gear("beta"));
    expect(pages()).toHaveLength(1);
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("beta"));
  });

  test("T-O9-78 every drafted item is an unticked suggestion and the criteria are empty; Accept as is sends the defaults", async () => {
    const s = await firstRun();
    expect(suggested(TESTS)).toEqual(["pnpm test", "pnpm lint"]);
    expect(suggested(CONSTRAINTS)).toEqual(["pnpm tsc --noEmit"]);
    expect(GLOBS.map(suggested)).toEqual([
      PROP.testFiles,
      PROP.checkConfig,
      PROP.criticalPaths,
      PROP.copyIgnored,
    ]);
    expect(suggested(COPY.S27)).toEqual(["pnpm install"]);
    const all = Array.from(page().querySelectorAll(".entry"));
    expect(all).toHaveLength(9);
    for (const i of all) {
      expect(text(i)).toContain(COPY.F2);
      expect(must(box(i)).checked).toBe(false);
    }
    expect(text(item(TESTS, "pnpm lint"))).toContain(
      `lintpnpm lint${FOLDER} . · ${MINUTES} 10`,
    );
    expect(criteria().value).toBe("");
    expect(asked().checked).toBe(false);
    await click(accept());
    expect(sent(s, "projectConfig.set")).toEqual([
      { projectId: "p1", baseHash: null, config: DEF },
    ]);
  });

  test("T-O9-78, 124 drafted values show escaped, and ticked ones are sent byte for byte", async () => {
    const s = await firstRun({
      proposal: {
        test: [{ name: HS, command: HS }],
        constraint: [{ name: `${HS}2`, command: HS }],
        testFiles: [HS],
        checkConfig: [HS],
        criticalPaths: [HS],
        install: HS,
        copyIgnored: [HS],
      },
    });
    for (const list of [TESTS, CONSTRAINTS, ...GLOBS, COPY.S27]) {
      expect(values(list)).toEqual([HS_SHOWN]);
      await click(tick(list, HS_SHOWN));
    }
    expect(text(item(TESTS, HS_SHOWN))).toContain(HS_SHOWN + HS_SHOWN);
    plainText(page());
    await click(accept());
    expect(lastConfig(s)).toEqual({
      ...DEF,
      test: [check(HS, HS)],
      constraint: [check(`${HS}2`, HS)],
      testFiles: [HS],
      checkConfig: [HS],
      criticalPaths: [HS],
      copyIgnored: [HS],
      install: HS,
    });
  });

  test("T-O9-79 Accept sends exactly what was ticked and typed, and no id of the draft", async () => {
    const s = await firstRun();
    await click(tick(TESTS, "pnpm test"));
    await click(tick(CONSTRAINTS, "pnpm tsc --noEmit"));
    await click(tick(TEST_FILES, "tests/**"));
    await fill(criteria(), "Keep the API stable.");
    await click(asked());
    await click(accept());
    expect(sent(s, "projectConfig.set")).toEqual([
      {
        projectId: "p1",
        baseHash: null,
        config: {
          ...DEF,
          test: [check("unit", "pnpm test")],
          constraint: [check("types", "pnpm tsc --noEmit")],
          testFiles: ["tests/**"],
          criteria: `${COPY.F4}\nKeep the API stable.`,
        },
      },
    ]);
  });

  test("T-O9-79 a tick taken back is not sent", async () => {
    const s = await firstRun();
    await click(tick(TESTS, "pnpm test"));
    expect(tick(TESTS, "pnpm test").checked).toBe(true);
    await click(tick(TESTS, "pnpm test"));
    await click(accept());
    expect(lastConfig(s)).toEqual(DEF);
  });

  test("T-O9-80 an edited item sends its new values, and an unticked one is left out", async () => {
    const s = await firstRun();
    const lint = item(TESTS, "pnpm lint");
    expect(lint.querySelectorAll("textarea")).toHaveLength(0);
    await click(button(lint, EDIT));
    await fill(field(COMMAND, lint), "pnpm lint --max-warnings 0");
    await fill(field(FOLDER, lint), "web");
    await fill(field(MINUTES, lint), "5");
    expect(tick(TESTS, "pnpm lint --max-warnings 0").checked).toBe(false);
    await click(tick(TESTS, "pnpm lint --max-warnings 0"));
    const glob = item(TEST_FILES, "tests/**");
    await click(button(glob, EDIT));
    await fill(onlyField(glob), "spec/**");
    await click(accept());
    expect(lastConfig(s)).toEqual({
      ...DEF,
      test: [check("lint", "pnpm lint --max-warnings 0", "web", 5)],
    });
  });

  test("T-O9-80 the user adds items of their own and removes them again", async () => {
    const s = await firstRun();
    await click(button(group(TESTS), OWN));
    expect(document.activeElement).toBe(field(NAME, ownRow(TESTS)));
    expect(field(FOLDER, ownRow(TESTS)).value).toBe(".");
    expect(field(MINUTES, ownRow(TESTS)).value).toBe("10");
    expect(text(ownRow(TESTS))).not.toContain(COPY.F2);
    await fill(field(NAME, ownRow(TESTS)), "smoke");
    await fill(field(COMMAND, ownRow(TESTS)), "pnpm smoke");
    for (const list of GLOBS) {
      await click(button(group(list), OWN));
      await fill(onlyField(ownRow(list)), `${list}/**`);
    }
    await click(button(ownRow(CHECK_CONFIG), REMOVE));
    await click(accept());
    expect(lastConfig(s)).toEqual({
      ...DEF,
      test: [check("smoke", "pnpm smoke")],
      testFiles: [`${TEST_FILES}/**`],
      criticalPaths: [`${COPY.S16}/**`],
      copyIgnored: [`${COPY.S29}/**`],
    });
  });

  test("T-O9-80 the user's own install shows only with no install row, saved or drafted", async () => {
    await firstRun();
    expect(buttons(group(COPY.S27), OWN)).toEqual([]);
    next();
    await reRun({ proposal: PROP0 });
    expect(buttons(group(COPY.S27), OWN)).toEqual([]);
    next();
    const s = await firstRun({ proposal: PROP0 });
    await click(button(group(COPY.S27), OWN));
    await fill(onlyField(group(COPY.S27)), "npm ci");
    expect(buttons(group(COPY.S27), OWN)).toEqual([]);
    await click(accept());
    expect(lastConfig(s)).toEqual({ ...DEF, install: "npm ci" });
  });
});

describe("F2, F5: a re-run over saved settings", () => {
  test("T-O9-81 it starts from the saved settings and repeats nothing they hold", async () => {
    const p2: ProjectConfig = {
      ...CFG_A,
      gateRetries: 4,
      escalation: "showPlan",
      reviewMinimum: "approve",
      defaultMode: "acceptEdits",
    };
    const s = await reRun({ p2 });
    expect(sent(s, "projectConfig.get")).toEqual([{ projectId: "p2" }]);
    expect(saved(TESTS)).toEqual(["pnpm test", "pnpm e2e"]);
    expect(suggested(TESTS)).toEqual(["pnpm lint"]);
    expect(saved(CONSTRAINTS)).toEqual(["pnpm tsc --noEmit"]);
    expect(suggested(CONSTRAINTS)).toEqual([]);
    expect(saved(TEST_FILES)).toEqual(["tests/**"]);
    expect(suggested(TEST_FILES)).toEqual(["**/*.spec.ts"]);
    for (const list of [CHECK_CONFIG, COPY.S16, COPY.S29]) {
      expect(suggested(list)).toEqual([]);
      expect(saved(list)).toHaveLength(1);
    }
    expect(saved(COPY.S27)).toEqual(["pnpm install --frozen-lockfile"]);
    expect(suggested(COPY.S27)).toEqual(["pnpm install"]);
    expect(criteria().value).toBe("Keep the public API stable.");
    await more();
    expect(field(COPY.S23).value).toBe("4");
    expect(picked(COPY.S21)).toBe(COPY.S22[1]);
    expect(picked(COPY.S25)).toBe(COPY.S26[1]);
    expect(picked(COPY.S18)).toBe(COPY.S19[1]);
    await click(accept());
    expect(sent(s, "projectConfig.set")).toEqual([
      { projectId: "p2", baseHash: HA, config: p2 },
    ]);
  });

  test("T-O9-81 a saved item goes only when removed, and a changed command or another list isn't the same item", async () => {
    const s = await reRun({
      proposal: {
        ...PROP0,
        test: [
          { name: "unit", command: "pnpm test:ci" },
          { name: "types", command: "pnpm tsc --noEmit" },
        ],
        checkConfig: ["tests/**"],
      },
    });
    expect(suggested(TESTS)).toEqual(["pnpm test:ci", "pnpm tsc --noEmit"]);
    expect(suggested(CHECK_CONFIG)).toEqual(["tests/**"]);
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    await click(button(item(TEST_FILES, "tests/**"), REMOVE));
    await click(button(item(COPY.S27, CFG_A.install), REMOVE));
    await click(accept());
    expect(lastConfig(s)).toEqual({
      ...CFG_A,
      test: [check("unit", "pnpm test")],
      testFiles: [],
      install: "",
    });
  });

  test("T-O9-82 a ticked install replaces the saved one", async () => {
    const s = await reRun();
    await click(tick(COPY.S27, "pnpm install"));
    await click(accept());
    expect(lastConfig(s)).toEqual({ ...CFG_A, install: "pnpm install" });
  });

  test("T-O9-84 the tick and the box join as the sentence, one line break and the text", async () => {
    const s = await firstRun();
    s.fr.on("projectConfig.set", () => {
      throw disconnected();
    });
    for (const [on, typed, want] of [
      [true, "", COPY.F4],
      [true, "a\nb", `${COPY.F4}\na\nb`],
      [false, "a", "a"],
      [false, "", ""],
    ] as const) {
      if (asked().checked !== on) {
        await click(asked());
      }
      await fill(criteria(), typed);
      expect(form().includes(COPY.F5)).toBe(want === "");
      await click(accept());
      expect(lastConfig(s).criteria).toBe(want);
    }
    expect(sent(s, "projectConfig.set")).toHaveLength(4);
  });

  test("T-O9-85 only the exact sentence, alone or before a line break, reads back as the tick", async () => {
    const rows: [string, boolean, string][] = [
      [COPY.F4, true, ""],
      [`${COPY.F4}\nAlso keep docs.`, true, "Also keep docs."],
      [`${COPY.F4} in #42`, false, `${COPY.F4} in #42`],
      [`${COPY.F4}.`, false, `${COPY.F4}.`],
      [
        "the result does what I asked\nx",
        false,
        "the result does what I asked\nx",
      ],
      [`x\n${COPY.F4}`, false, `x\n${COPY.F4}`],
    ];
    for (const [was, on, typed] of rows) {
      const s = await reRun({ p2: { ...CFG_A, criteria: was } });
      expect(asked().checked).toBe(on);
      expect(criteria().value).toBe(typed);
      await click(accept());
      expect(lastConfig(s).criteria).toBe(was);
      next();
    }
  });

  test("T-O9-86 the counter and the limit count the joined text", async () => {
    const s = await firstRun();
    s.fr.on("projectConfig.set", () => {
      throw disconnected();
    });
    const tries = async (n: number) => {
      await fill(criteria(), "x".repeat(n));
      const was = sent(s, "projectConfig.set").length;
      await click(accept());
      return sent(s, "projectConfig.set").length - was;
    };
    expect(form()).toContain(COPY.S12("0"));
    await click(asked());
    expect(await tries(971)).toBe(1);
    expect(form()).toContain(COPY.S12("1,000"));
    expect(await tries(972)).toBe(0);
    expect(form()).toContain(COPY.S12("1,001"));
    expect(lineAt(criteria())).toBe(COPY.S39.tooLong("1,000"));
    await click(asked());
    expect(await tries(1000)).toBe(1);
    expect(await tries(1001)).toBe(0);
    expect(lineAt(criteria())).toBe(COPY.S39.tooLong("1,000"));
  });
});

describe("F2: held settings at the form", () => {
  test("T-O9-83 the held line leads (UI-1 HC1), with no saved items and Accept off, until the settings are ok", async () => {
    for (const [state, line] of [
      ["changedOutside", COPY.HC1("beta")],
      ["unreadable", COPY.HC3("beta")],
    ] as const) {
      const s = await reRun({
        configure: (_fr, srv) => {
          p2Is({ srv }, state);
        },
      });
      const card = must(paneLine(page()));
      expect(text(card)).toBe(`${line} ${COPY.H10}`);
      expect(held()).toBeNull();
      expect(before(must(page().querySelector("h1")), card)).toBe(true);
      expect(page().querySelectorAll(".entry")).toHaveLength(0);
      expect(accept().disabled).toBe(true);
      expect(buttons(page(), COPY.H5)).toEqual([]);
      p2Is(s, "ok", { hash: HC });
      await push(s, [cfgStatus("p2", "ok", { hash: HC })]);
      expect(paneLine(page())).toBeNull();
      expect(saved(TESTS)).toEqual(["pnpm test", "pnpm e2e"]);
      await click(accept());
      expect(sent(s, "projectConfig.set")).toEqual([
        { projectId: "p2", baseHash: HC, config: CFG_A },
      ]);
      next();
    }
  });

  test("T-O9-83 Open settings, Acknowledge and Back bring the settings in as the base", async () => {
    const s = await reRun({
      configure: (fr, srv) => {
        p2Is({ srv }, "changedOutside", {
          changes: [
            change({ field: "install", before: "", after: CFG_A.install }),
          ],
        });
        fr.on("projectConfig.acknowledge", () => {
          p2Is({ srv }, "ok");
          queueMicrotask(() => {
            fr.push([cfgStatus("p2", "ok", { hash: HB })]);
          });
          return {};
        });
      },
    });
    await click(button(must(paneLine(page())), COPY.H10));
    await click(button(must(held()), COPY.H5));
    expect(sent(s, "projectConfig.acknowledge")).toEqual([
      { projectId: "p2", hash: HB },
    ]);
    expect(held()).toBeNull();
    await click(button(page(), COPY.SP1));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("beta"));
    expect(paneLine(page())).toBeNull();
    await click(accept());
    expect(lastSet(s)).toEqual({
      projectId: "p2",
      baseHash: HB,
      config: CFG_A,
    });
  });

  test("T-O9-83 settings held after the form opened show the line and turn Accept off, and the user's work stays", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    await fill(criteria(), "mine");
    p2Is(s, "changedOutside");
    await push(s, [cfgStatus("p2", "changedOutside", { hash: HB })]);
    expect(text(paneLine(page()))).toContain(COPY.HC1("beta"));
    expect(accept().disabled).toBe(true);
    p2Is(s, "ok");
    await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
    expect(paneLine(page())).toBeNull();
    expect(tick(TESTS, "pnpm lint").checked).toBe(true);
    expect(criteria().value).toBe("mine");
    nothingWritten(s);
  });
});

describe("F6, F7: More settings and the form's lines", () => {
  test("T-O9-87 More settings is shut at first, holds the four knobs at their defaults, and Auto shows the notice first", async () => {
    const stale = { autoNoticeVersion: V - 1 };
    const s = await firstRun({
      chats: [o9Info("c1", stale), o1Info(stale)],
      proposal: { ...PROP, defaultMode: "auto", gateRetries: 9 } as typeof PROP,
    });
    expect(form()).toContain(COPY.F6);
    expect(page().querySelectorAll("input[type=radio]")).toHaveLength(0);
    expect(form()).not.toContain(COPY.S23);
    await more();
    expect(picked(COPY.S21)).toBe(COPY.S22[0]);
    expect(field(COPY.S23).value).toBe("2");
    expect(picked(COPY.S25)).toBe(COPY.S26[0]);
    expect(picked(COPY.S18)).toBe(COPY.S19[0]);
    await click(choice(COPY.S21, COPY.S22[2]));
    expect(notice()).not.toBeNull();
    await click(noticeButton("Not now"));
    expect(picked(COPY.S21)).toBe(COPY.S22[0]);
    nothingWritten(s);
    await click(choice(COPY.S21, COPY.S22[2]));
    await click(noticeButton("Turn on Auto"));
    expect(sent(s, "autoNotice.acknowledge")).toEqual([
      { projectId: "p1", version: V },
    ]);
    expect(sent(s, "chat.setMode")).toEqual([]);
    expect(picked(COPY.S21)).toBe(COPY.S22[2]);
    await retries(3);
    await click(choice(COPY.S25, COPY.S26[1]));
    await click(choice(COPY.S18, COPY.S19[2]));
    await click(accept());
    expect(lastConfig(s)).toEqual({
      ...DEF,
      defaultMode: "auto",
      gateRetries: 3,
      escalation: "showPlan",
      reviewMinimum: "inspect",
    });
  });

  test("T-O9-87 Auto isn't offered while it is unavailable", async () => {
    await firstRun({ availability: "off" });
    await more();
    expect(choices(COPY.S21).map((i) => text(i.closest("label")))).toEqual([
      COPY.S22[0],
      COPY.S22[1],
    ]);
  });

  test("T-O9-88 the shell line follows chat.list, never the draft", async () => {
    const stale = { ...PROP, shell: "powershell" } as typeof PROP;
    for (const [shell, line] of [
      ["gitBash", COPY.F7("Git Bash")],
      ["powershell", COPY.F7("PowerShell")],
      ["zsh", COPY.F7a],
      [undefined, COPY.F7a],
    ] as const) {
      await firstRun({ shell, proposal: stale });
      expect(form()).toContain(line);
      expect(form()).not.toContain("zsh");
      expect(form().match(/which shell runs|commands run in/g)).toHaveLength(1);
      next();
    }
  });

  test("T-O9-88 the .env and Q8 lines always show; the install and empty-surface lines follow what would be saved", async () => {
    await firstRun();
    expect(text(group(COPY.S29))).toContain(COPY.S30);
    expect(form()).toContain(COPY.F8);
    expect(form()).not.toContain(COPY.S28);
    await click(tick(COPY.S27, "pnpm install"));
    expect(form()).toContain(COPY.S28);
    await click(tick(COPY.S27, "pnpm install"));
    expect(form()).not.toContain(COPY.S28);
    expect(form()).toContain(COPY.S15);
    await click(tick(TEST_FILES, "tests/**"));
    expect(form()).not.toContain(COPY.S15);
    next();
    await reRun();
    expect(form()).toContain(COPY.S28);
    await click(button(item(COPY.S27, CFG_A.install), REMOVE));
    expect(form()).not.toContain(COPY.S28);
    expect(form()).not.toContain(COPY.S15);
    await click(button(item(TEST_FILES, "tests/**"), REMOVE));
    await click(button(item(CHECK_CONFIG, "jest.config.*"), REMOVE));
    expect(form()).toContain(COPY.S15);
  });
});

describe("F8, F9: Accept, Reload, Skip and Close", () => {
  test("T-O9-89 the window's own checks stop Accept at the item", async () => {
    const s = await firstRun();
    const lint = () => must(items(TESTS)[1]);
    await click(button(lint(), EDIT));
    await fill(field(NAME, lint()), "n".repeat(81));
    s.fr.on("projectConfig.set", () => {
      throw disconnected();
    });
    await click(accept());
    expect(lastConfig(s)).toEqual(DEF);
    s.fr.calls.length = 0;
    await click(must(box(lint())));
    await click(accept());
    expect(lineAt(field(NAME, lint()))).toBe(COPY.S39.tooLong("80"));
    expect(document.activeElement).toBe(field(NAME, lint()));
    await fill(field(NAME, lint()), "unit");
    await click(tick(TESTS, "pnpm test"));
    await click(accept());
    expect(lineAt(field(NAME, lint()))).toBe(COPY.S39.sameName);
    await fill(field(NAME, lint()), "");
    await click(accept());
    expect(lineAt(field(NAME, lint()))).toBe(COPY.S39.noName);
    nothingWritten(s);
  });

  test("T-O9-89 the daemon's invalidConfig shows at its row, or above Accept", async () => {
    const s = await firstRun();
    await click(tick(TEST_FILES, "**/*.spec.ts"));
    const refuse = (extra: object) => {
      s.fr.on("projectConfig.set", () => {
        throw rpcError(-32602, "invalidConfig", extra);
      });
    };
    refuse({ field: "testFiles[0]" });
    await click(accept());
    expect(lineAt(onlyField(item(TEST_FILES, "**/*.spec.ts")))).toBe(COPY.S40);
    expect(form().split(COPY.S40)).toHaveLength(2);
    for (const extra of [{}, { field: "version" }]) {
      refuse(extra);
      await click(accept());
      expect(text(page().querySelector("footer"))).toContain(COPY.S40);
      expect(form().split(COPY.S40)).toHaveLength(2);
    }
  });

  test("T-O9-89 configHeld and configUnreadable bring the held line, and the ticks stay", async () => {
    for (const [reason, state] of [
      ["configHeld", "changedOutside"],
      ["configUnreadable", "unreadable"],
    ] as const) {
      const s = await reRun();
      await click(tick(TESTS, "pnpm lint"));
      s.fr.on("projectConfig.set", () => {
        throw rpcError(-32602, reason);
      });
      p2Is(s, state);
      await click(accept());
      expect(paneLine(page())).not.toBeNull();
      expect(accept().disabled).toBe(true);
      expect(text(page().querySelector("h1"))).toBe(COPY.F1("beta"));
      p2Is(s, "ok", { hash: HA });
      await push(s, [cfgStatus("p2", "ok", { hash: HA })]);
      expect(paneLine(page())).toBeNull();
      expect(tick(TESTS, "pnpm lint").checked).toBe(true);
      next();
    }
  });

  test("T-O9-89 Accept is off while disconnected or in flight", async () => {
    const s = await firstRun();
    expect(accept().disabled).toBe(false);
    await push(s, [conn("reconnecting")]);
    expect(accept().disabled).toBe(true);
    await push(s, [UP]);
    const d = s.fr.hold("projectConfig.set");
    await click(accept());
    expect(accept().disabled).toBe(true);
    await click(accept());
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
    d.reject(disconnected());
    await settle();
    expect(accept().disabled).toBe(false);
    expect(text(page().querySelector("footer .field-error"))).toMatch(/\w/);
  });

  test("T-O9-90 after a hashMismatch the form takes the new settings with no Reload press (UI-1 DF5) and keeps everything the user did", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    const glob = item(TEST_FILES, "**/*.spec.ts");
    await click(button(glob, EDIT));
    await fill(onlyField(glob), "**/*.test.ts");
    await click(tick(TEST_FILES, "**/*.test.ts"));
    await click(button(group(TESTS), OWN));
    await fill(field(NAME, ownRow(TESTS)), "smoke");
    await fill(field(COMMAND, ownRow(TESTS)), "pnpm smoke");
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    await fill(criteria(), "x");
    await more();
    await retries(4);
    p2Is(
      s,
      "ok",
      {},
      {
        ...CFG_A,
        testFiles: ["tests/**", "docs/**"],
        criteria: "changed elsewhere",
        gateRetries: 9,
        reviewMinimum: "approve",
      },
    );
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    expect(form()).not.toContain(COPY.F10);
    const asks = sent(s, "projectConfig.get").length;
    await click(accept());
    expect(lastSet(s).baseHash).toBe(HA);
    expect(sent(s, "projectConfig.get")).toHaveLength(asks + 1);
    expect(form()).not.toContain(COPY.F10);
    expect(saved(TEST_FILES)).toEqual(["tests/**", "docs/**"]);
    expect(tick(TESTS, "pnpm lint").checked).toBe(true);
    expect(tick(TEST_FILES, "**/*.test.ts").checked).toBe(true);
    expect(saved(TESTS)).toEqual(["pnpm test"]);
    expect(criteria().value).toBe("x");
    expect(field(COPY.S23).value).toBe("4");
    await click(accept());
    expect(lastSet(s)).toEqual({
      projectId: "p2",
      baseHash: HB,
      config: {
        ...CFG_A,
        test: [
          check("unit", "pnpm test"),
          check("lint", "pnpm lint"),
          check("smoke", "pnpm smoke"),
        ],
        testFiles: ["tests/**", "docs/**", "**/*.test.ts"],
        criteria: "x",
        gateRetries: 4,
        reviewMinimum: "approve",
      },
    });
  });

  test("T-O9-90 a removed item the new settings no longer hold leaves no trace", async () => {
    const s = await reRun();
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    const now = { ...CFG_A, test: [check("unit", "pnpm test")] };
    p2Is(s, "ok", {}, now);
    const d = s.fr.hold("projectConfig.set");
    await click(accept());
    d.reject(rpcError(-32602, "hashMismatch"));
    await settle();
    await click(accept());
    expect(lastSet(s)).toEqual({ projectId: "p2", baseHash: HB, config: now });
  });

  test("T-O9-90 a file that appears during a first run becomes the base", async () => {
    const s = await firstRun();
    await click(tick(TESTS, "pnpm lint"));
    s.srv.configs.p1 = { status: status("p1", "ok"), config: CFG_A };
    const d = s.fr.hold("projectConfig.set");
    await click(accept());
    d.reject(rpcError(-32602, "hashMismatch"));
    await settle();
    expect(buttons(page(), CLOSE)).toHaveLength(1);
    expect(buttons(page(), SKIP)).toEqual([]);
    await click(accept());
    expect(lastSet(s)).toEqual({
      projectId: "p1",
      baseHash: HA,
      config: { ...CFG_A, test: [...CFG_A.test, check("lint", "pnpm lint")] },
    });
  });

  test("T-O9-91 Accept clears the page's draft and opens the settings page on the saved values", async () => {
    const s = await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
    });
    await openPage("alpha");
    await retries(7);
    expect(form()).toContain(COPY.S35);
    await click(chatRow("c1"));
    await click(button(must(setupCard()), COPY.C5[1]));
    await click(tick(TESTS, "pnpm test"));
    await click(accept());
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("alpha"));
    expect(field(COMMAND, group(TESTS)).value).toBe("pnpm test");
    expect(field(COPY.S23).value).toBe("2");
    expect(form()).not.toContain(COPY.S35);
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
  });

  test("T-O9-92 on a first run Skip writes the defaults and returns to the chat that opened the form", async () => {
    for (const from of ["o1", "c1"]) {
      const s = await open9({
        chats: [o9Info("c1"), o1Info()],
        stored: { o1: drafted() },
        open: from,
      });
      await click(button(chatPane(), COPY.B5));
      await click(tick(TESTS, "pnpm test"));
      await fill(criteria(), "x");
      await click(button(page(), SKIP));
      nothingWritten(s);
      await click(button(must(asking()), COPY.DF5));
      expect(sent(s, "projectConfig.set")).toEqual([
        { projectId: "p1", baseHash: null, config: DEF },
      ]);
      expect(pages()).toHaveLength(0);
      expect(s.store.getSnapshot().openChatId).toBe(from);
      next();
    }
  });

  test("T-O9-81, 92 on a re-run the button is Close, which sends nothing, and a new opening starts afresh", async () => {
    const s = await reRun();
    expect(buttons(page(), SKIP)).toEqual([]);
    await click(tick(TESTS, "pnpm lint"));
    await click(button(item(TESTS, "pnpm e2e"), REMOVE));
    await fill(criteria(), "x");
    await click(button(page(), CLOSE));
    await click(button(must(asking()), COPY.DF4));
    nothingWritten(s);
    expect(pages()).toHaveLength(0);
    expect(s.store.getSnapshot().openChatId).toBe("o1");
    await click(button(chatPane(), COPY.B5));
    expect(tick(TESTS, "pnpm lint").checked).toBe(false);
    expect(saved(TESTS)).toEqual(["pnpm test", "pnpm e2e"]);
    expect(criteria().value).toBe(CFG_A.criteria);
  });

  test("T-O9-04 a reconnect or another window's save writes nothing and keeps the user's work", async () => {
    const s = await reRun();
    await click(tick(TESTS, "pnpm lint"));
    s.fr.calls.length = 0;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP, cfgStatus("p2", "ok")]);
    expect(tick(TESTS, "pnpm lint").checked).toBe(true);
    nothingWritten(s);
    for (const method of s.fr.calls.flatMap((c) => c.method ?? [])) {
      expect([
        "chat.list",
        "chat.subscribe",
        "project.preferences",
        "projectConfig.get",
        "provider.hasKey",
        "toolServers.list",
      ]).toContain(method);
    }
  });
});

describe("F10, E: what the form leaves out and how it reads", () => {
  test("T-O9-93 the preferences box of D10b and no other, and no tick about asking", async () => {
    await firstRun();
    await more();
    for (const label of page().querySelectorAll("label")) {
      expect(text(label)).not.toMatch(/without asking|preference/i);
    }
    expect(Array.from(page().querySelectorAll("textarea"))).toEqual([
      criteria(),
      field(w("PB1.title")),
    ]);
  });

  test("T-O9-125, 126 an edited value with hidden characters shows its escaped copy; a line break in the criteria doesn't", async () => {
    await firstRun();
    const lint = item(TESTS, "pnpm lint");
    await click(button(lint, EDIT));
    await fill(field(COMMAND, lint), HS);
    expect(text(lint)).toContain(COPY.S48 + HS_SHOWN);
    await fill(criteria(), "a\nb");
    const shown = must(criteria().closest(".field"));
    expect(shown.textContent).not.toContain(COPY.S48);
    await fill(criteria(), "a\nb\u202E");
    expect(shown.textContent).toContain(`${COPY.S48}a\nb<U+202E>`);
    plainText(page());
  });

  test("T-O9-127 the form with everything open shows no raw name", async () => {
    await reRun({
      p2: { ...CFG_A, defaultMode: "acceptEdits", escalation: "showPlan" },
    });
    await more();
    for (const b of buttons(page(), EDIT)) {
      await click(b);
    }
    expect(shownText()).not.toMatch(
      /showPlan|acceptEdits|timeoutMinutes|copyIgnored|gateRetries|gitBash|testFiles/,
    );
  });
});
