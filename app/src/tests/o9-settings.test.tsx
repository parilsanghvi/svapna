// @vitest-environment jsdom
// O9a: the settings page, the window's list and what is stored (o9-app-tests.md T-O9-01 to 31, 125).
import { act } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ProjectConfig } from "../generated/ProjectConfig";
import { AppStore } from "../model/store";
import { ALLOWED_METHODS } from "../relay/types";
import {
  V,
  before,
  must,
  notice,
  noticeButton,
  noticeStatus,
  noticeText,
} from "./a4-fixtures";
import {
  HELLO,
  KNOWN_COMMANDS,
  appTimerCount,
  conn,
  disconnected,
  note,
  push,
  rpcError,
  settle,
} from "./harness";
import {
  CFG_A,
  COPY,
  DEF,
  F1,
  HA,
  HB,
  HS,
  HS_NAME,
  HS_NAME_SHOWN,
  HS_SHOWN,
  type Setup9,
  button,
  buttons,
  cfgStatus,
  chatRow,
  check,
  choice,
  choices,
  click,
  esc,
  field,
  fill,
  gear,
  group,
  held,
  key,
  lastConfig,
  lastSet,
  lineAt,
  next,
  nothingWritten,
  drafted,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  pages,
  picked,
  plainText,
  readRepo,
  retries,
  save,
  sent,
  setupCard,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

const UP = conn("connected", { daemon: HELLO, notice: null });
const [NAME, COMMAND, FOLDER, MINUTES] = COPY.S8;
const [TESTS, CONSTRAINTS] = COPY.S7;
const [ADD, REMOVE, MOVE_UP, MOVE_DOWN] = COPY.S9;
const [TEST_FILES, CHECK_CONFIG] = COPY.S13;
const [SAVE, DISCARD] = COPY.S34;
const [ASK, ACCEPT_EDITS, AUTO] = COPY.S22;

function gets(s: Setup9, projectId: string): number {
  return sent(s, "projectConfig.get").filter((p) => p.projectId === projectId)
    .length;
}

function headings(): string[] {
  return Array.from(page().querySelectorAll("h2")).map((h) => text(h));
}

function labelsOf(knob: string): string[] {
  return choices(knob).map((i) => text(i.closest("label")));
}

const APP = import.meta.glob<string>(
  ["../**/*.ts", "../**/*.tsx", "!../generated/**", "!../tests/**"],
  { query: "?raw", import: "default", eager: true },
);

function source(name: string): string {
  return must(Object.entries(APP).find(([p]) => p.endsWith(`/${name}`))?.[1]);
}

describe("Hygiene", () => {
  test("T-O9-01 the oracle is independent, no new Tauri command, and an idle window sends only reads", async () => {
    const mine = import.meta.glob<string>("./o9-*.tsx", {
      query: "?raw",
      import: "default",
      eager: true,
    });
    expect(Object.keys(mine).length).toBeGreaterThanOrEqual(5);
    for (const src of Object.values(mine)) {
      expect(src).not.toMatch(/from "\.\.\/model\/copy"/);
      expect(src).not.toMatch(/process\.env[.[]/);
      expect(src).not.toMatch(/from "@tauri-apps/);
    }
    const before9 = [
      "daemon_request",
      "set_key",
      "daemon_status",
      "attach_events",
      "ack_events",
      "daemon_restart",
      "quit_old_daemon",
      "open_diagnostics_log",
      "pick_folder",
      "open_url",
      "notify_waiting",
    ];
    const lib = await readRepo("app/src-tauri/src/lib.rs");
    const handlers = must(/generate_handler!\[([\s\S]*?)#\[cfg/.exec(lib)?.[1]);
    expect(handlers.match(/\w+/g)).toEqual(before9);
    expect(KNOWN_COMMANDS).toEqual(before9);
    const s = await open9({ p1: CFG_A });
    await openPage("alpha");
    nothingWritten(s);
  });

  test("T-O9-02 the window's list equals the relay's, and holds each method O9's code sends", async () => {
    const list = ALLOWED_METHODS as readonly string[];
    for (const m of [
      "projectConfig.get",
      "projectConfig.set",
      "projectConfig.acknowledge",
      "rules.list",
      "rules.add",
      "rules.remove",
      "autoNotice.acknowledge",
      "onboarding.start",
      "gate.answer",
      "review.answer",
      "review.diff",
    ]) {
      expect(list).toContain(m);
      expect(source("store.ts")).toContain(`"${m}"`);
    }
    for (const m of ["daemon.shutdown", "provider.setKey"]) {
      expect(list).not.toContain(m);
    }
    const rust = await readRepo("app/src-tauri/src/relay.rs");
    const consts = must(
      /ALLOWED_METHODS: \[&str; \d+\] = \[([^\]]*)\]/.exec(rust)?.[1],
    );
    const names = list.map((m) =>
      m
        .replace(/([a-z])([A-Z])/g, "$1_$2")
        .replace(".", "_")
        .toUpperCase(),
    );
    const rustNames = Array.from(
      consts.matchAll(/method::(\w+),/g),
      (m) => m[1],
    );
    // V2.5 D6 PV4, D9 and D10a: what the relay lets through and no window sends until D10b.
    const later = [
      "CHAT_DELETE_PREVIEW",
      "DREAM_ACCEPT",
      "DREAM_CONSENT",
      "DREAM_DROP_REJECTION",
      "DREAM_ITEMS",
      "DREAM_MARKS",
      "DREAM_MEMORY",
      "DREAM_NOTE_SEEN",
      "DREAM_NOTES",
      "DREAM_NOW",
      "DREAM_REJECT",
      "DREAM_REPORT",
      "DREAM_RUN",
      "DREAM_RUNS",
      "DREAM_SET_SETTINGS",
      "DREAM_SETTINGS",
      "DREAM_START_FRESH",
      "DREAM_STATUS",
      "DREAM_STOP",
      "DREAM_UNDO",
      "DREAM_UNDO_PREVIEW",
      "PENDING_ADD",
      "PENDING_DROP",
      "PENDING_LIST",
      "PROJECT_PREFERENCES",
      "PROJECT_SET_PREFERENCES",
    ];
    expect(rustNames.sort()).toEqual([...names, ...later].sort());
  });

  test("T-O9-03 nothing is stored, timed or polled", async () => {
    vi.useFakeTimers();
    await open9({ open: "c3" });
    const idle = await appTimerCount();
    const stored = [localStorage.length, sessionStorage.length];
    next();
    const f = await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
    });
    await click(button(must(setupCard()), COPY.C5[1]));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(await appTimerCount()).toBe(idle);
    const asked = () => [gets(f, "p1"), sent(f, "chat.subscribe").length];
    const before9 = asked();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10 * 60_000);
    });
    expect(asked()).toEqual(before9);
    next();
    const s = await open9();
    await openPage("beta");
    await retries(4);
    expect(await appTimerCount()).toBe(idle);
    const reads = () => [gets(s, "p2"), sent(s, "rules.list").length];
    const once = reads();
    expect(once).toEqual([1, 1]);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10 * 60_000);
    });
    expect(reads()).toEqual(once);
    expect([localStorage.length, sessionStorage.length]).toEqual(stored);
    expect(new AppStore(s.fr).getSnapshot().configDrafts).toEqual({});
  });

  test("T-O9-04 replay, reconnect and another window send no write", async () => {
    const s = await open9();
    const hold = cfgStatus("p2", "changedOutside", { hash: HB });
    s.srv.configs.p2 = {
      status: status("p2", "changedOutside", { hash: HB }),
      config: CFG_A,
    };
    await push(s, [hold]);
    await openPage("beta");
    expect(held()).not.toBeNull();
    s.fr.calls.length = 0;
    await push(s, [conn("reconnecting")]);
    await push(s, [UP, hold]);
    nothingWritten(s);
    const methods = s.fr.calls.flatMap((c) => c.method ?? []);
    expect(methods).toContain("projectConfig.get");
    expect(methods).toContain("rules.list");
    for (const m of methods) {
      expect([
        "chat.list",
        "chat.subscribe",
        "memory.chatNotices",
        "projectConfig.get",
        "rules.list",
        "provider.hasKey",
      ]).toContain(m);
    }
    s.srv.configs.p2 = {
      status: status("p2", "ok", { hash: HB }),
      config: CFG_A,
    };
    await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
    expect(document.querySelector(".held-config")).toBeNull();
    nothingWritten(s);
  });
});

describe("S1 to S4: the page", () => {
  test("T-O9-05 the gear opens the page in the main pane, with the name and path and no rename", async () => {
    await open9();
    expect(document.querySelectorAll(".group-head")).toHaveLength(2);
    for (const name of ["alpha", "beta"]) {
      const head = must(gear(name).closest(".group-head"));
      expect(head.querySelector(".new-here")).not.toBeNull();
    }
    const root = await openPage("alpha");
    expect(document.querySelector("section.chat")).toBeNull();
    expect(document.querySelector("nav.sidebar")).not.toBeNull();
    const head = must(root.querySelector("header"));
    expect(text(head.querySelector("h1"))).toBe(COPY.S1("alpha"));
    expect(text(head)).toContain("C:\\work\\alpha");
    expect(head.querySelectorAll("input, textarea")).toHaveLength(0);
    expect(
      Array.from(head.querySelectorAll("button, a")).map((b) => text(b)),
    ).toEqual([COPY.S3, COPY.S4, COPY.S5, COPY.S6]);
    expect(text(root)).not.toMatch(/rename/i);
    const stops = Array.from(
      root.querySelectorAll<HTMLElement>(
        "button:enabled, a, input, textarea, select, [tabindex]",
      ),
    ).filter((el) => el.tabIndex >= 0);
    expect(stops.every((el) => el.tabIndex === 0)).toBe(true);
    const back = button(root, COPY.SP1);
    expect(stops[0]).toBe(back);
    expect(
      back.compareDocumentPosition(must(head.querySelector("h1"))) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    await click(back);
    expect(pages()).toHaveLength(0);
    next();

    const folder = `C:\\work\\${HS_NAME}`;
    await open9({ chats: [o9Info("c1", { folder, projectPath: folder })] });
    const shown = must((await openPage(HS_NAME_SHOWN)).querySelector("header"));
    expect(text(shown)).toContain(COPY.S1(HS_NAME_SHOWN));
    expect(text(shown)).toContain(`C:\\work\\${HS_NAME_SHOWN}`);
    plainText(shown);
  });

  test("T-O9-06 one main view at a time", async () => {
    const s = await open9();
    await openPage("alpha");
    await click(chatRow("c3"));
    expect(pages()).toHaveLength(0);
    expect(document.querySelectorAll("section.chat")).toHaveLength(1);
    await openPage("beta");
    await click(chatRow("c3"));
    expect(pages()).toHaveLength(0);
    await openPage("alpha");
    await openPage("beta");
    expect(pages()).toHaveLength(1);
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("beta"));
    s.fr.on("chat.create", () => {
      s.fr.chats = [...s.fr.chats, { ...o9Info("c1"), chatId: "c9" }];
      return { chatId: "c9", projectId: "p1", mode: "ask" };
    });
    const head = must(gear("alpha").closest(".group-head"));
    await click(must(head.querySelector(".new-here")));
    expect(sent(s, "chat.create")).toHaveLength(1);
    expect(pages()).toHaveLength(0);
    expect(document.querySelectorAll("section.chat")).toHaveLength(1);
  });

  test("T-O9-07 when the page loads the config", async () => {
    const s = await open9({ open: "c3" });
    expect(gets(s, "p1")).toBe(0);
    await openPage("alpha");
    expect(gets(s, "p1")).toBe(1);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(gets(s, "p1")).toBe(2);
    await push(s, [cfgStatus("p1", "ok", { hash: HB })]);
    expect(gets(s, "p1")).toBe(3);
    await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
    expect(gets(s, "p1")).toBe(3);
    await click(chatRow("c3"));
    await push(s, [cfgStatus("p1", "ok", { hash: HA })]);
    expect(gets(s, "p1")).toBe(3);
  });

  test("T-O9-08 a new get never replaces a draft; Reload does", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    await push(s, [cfgStatus("p2", "ok", { hash: HA })]);
    expect(text(page())).not.toContain(COPY.S37);
    s.srv.configs.p2 = {
      status: status("p2", "ok", { hash: HB }),
      config: { ...CFG_A, gateRetries: 5 },
    };
    await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
    expect(field(COPY.S23).value).toBe("3");
    expect(text(page())).toContain(COPY.S37);
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    await click(save());
    expect(lastSet(s).baseHash).toBe(HA);
    expect(field(COPY.S23).value).toBe("3");
    expect(text(page())).toContain(COPY.S37);
    await click(button(page(), COPY.S38));
    expect(field(COPY.S23).value).toBe("5");
    expect(text(page())).not.toContain(COPY.S37);
    expect(save().disabled).toBe(true);
    await retries(6);
    await click(save());
    expect(lastSet(s).baseHash).toBe(HB);
  });

  test("T-O9-08 a hashMismatch before any newer status shows Reload too", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    await click(save());
    expect(text(page())).toContain(COPY.S37);
    expect(field(COPY.S23).value).toBe("3");
    await click(button(page(), COPY.S38));
    expect(field(COPY.S23).value).toBe("2");
    expect(text(page())).not.toContain(COPY.S37);
  });

  test("T-O9-09 a get while held keeps the draft and disables Save", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    const hold = async (state: "changedOutside" | "ok", hash: string) => {
      s.srv.configs.p2 = {
        status: status("p2", state, { hash }),
        config: CFG_A,
      };
      await push(s, [cfgStatus("p2", state, { hash })]);
    };
    await hold("changedOutside", HB);
    expect(before(must(held()), group(TESTS))).toBe(true);
    expect(field(COPY.S23).value).toBe("3");
    expect(save().disabled).toBe(true);
    await hold("ok", HA);
    expect(held()).toBeNull();
    expect(field(COPY.S23).value).toBe("3");
    expect(save().disabled).toBe(false);
  });

  test("T-O9-10 an unreadable config shows nothing editable", async () => {
    await open9({
      configure: (_fr, srv) => {
        srv.configs.p1 = {
          status: status("p1", "unreadable", { problem: { kind: "syntax" } }),
          config: null,
        };
      },
    });
    await openPage("alpha");
    expect(before(must(held()), must(page().querySelector("h2")))).toBe(true);
    expect(headings()).toEqual([COPY.S6]);
    expect(buttons(page(), SAVE)).toEqual([]);
    expect(button(page(), COPY.S43).disabled).toBe(false);
    expect(page().querySelectorAll("input[type=number]")).toHaveLength(0);
    const rules = must(page().querySelector("h2")?.closest("section"));
    for (const el of page().querySelectorAll("textarea, input")) {
      expect(rules.contains(el)).toBe(true);
    }
  });

  test("T-O9-11 the sections and their parts are in deep dive 1's order", async () => {
    await open9();
    await openPage("alpha");
    expect(headings()).toEqual([COPY.S3, COPY.S4, COPY.S5, COPY.S6]);
    const again = button(page(), COPY.S43);
    const rules = must(
      Array.from(page().querySelectorAll("h2")).find(
        (h) => text(h) === COPY.S6,
      ),
    );
    expect(before(rules, again)).toBe(true);
    const parts = [
      [
        COPY.S3,
        TESTS,
        CONSTRAINTS,
        COPY.S23,
        COPY.S24,
        COPY.S25,
        COPY.S10,
        COPY.S11,
        TEST_FILES,
        CHECK_CONFIG,
        COPY.S14,
      ],
      [COPY.S4, COPY.S16, COPY.S17, COPY.S18, COPY.S20],
      [COPY.S5, COPY.S21, COPY.S27, COPY.S28, COPY.S29, COPY.S30],
    ];
    const sections = Array.from(page().querySelectorAll("section"));
    for (const [i, wanted] of parts.entries()) {
      const shown = text(must(sections[i]));
      let from = 0;
      for (const p of wanted) {
        const found = shown.indexOf(p, from);
        expect(found, p).toBeGreaterThanOrEqual(0);
        from = found + p.length;
      }
    }
  });

  test("T-O9-12 checks are added, removed and moved, in run order", async () => {
    const s = await open9();
    await openPage("beta");
    for (const label of COPY.S8) {
      expect(field(label, group(TESTS), 1)).toBeDefined();
    }
    expect(button(group(TESTS), MOVE_UP).disabled).toBe(true);
    expect(button(group(TESTS), MOVE_DOWN, 1).disabled).toBe(true);
    await click(button(group(TESTS), MOVE_DOWN));
    await click(save());
    expect(lastConfig(s).test.map((c) => c.name)).toEqual(["e2e", "unit"]);
    await click(button(group(TESTS), MOVE_UP, 1));
    await click(save());
    expect(lastConfig(s).test.map((c) => c.name)).toEqual(["unit", "e2e"]);
    await click(button(group(TESTS), REMOVE, 1));
    await click(save());
    expect(lastConfig(s).test).toEqual([check("unit", "pnpm test")]);
    for (const name of [TESTS, CONSTRAINTS]) {
      await click(button(group(name), ADD));
      expect(field(NAME, group(name), 1).value).toBe("");
      expect(field(FOLDER, group(name), 1).value).toBe(".");
      expect(field(MINUTES, group(name), 1).value).toBe("10");
    }
  });

  test("T-O9-13 glob lists are one entry a row, and the empty-surface line follows the draft", async () => {
    const s = await open9();
    await openPage("alpha");
    expect(text(page())).toContain(COPY.S15);
    const lists = [TEST_FILES, CHECK_CONFIG, COPY.S16, COPY.S29];
    for (const [i, name] of lists.entries()) {
      await click(button(group(name), ADD));
      await fill(field(name, group(name)), `src${String(i)}/**`);
    }
    expect(text(page())).not.toContain(COPY.S15);
    await click(save());
    const c = lastConfig(s);
    expect([
      c.testFiles,
      c.checkConfig,
      c.criticalPaths,
      c.copyIgnored,
    ]).toEqual([["src0/**"], ["src1/**"], ["src2/**"], ["src3/**"]]);
    await click(button(group(TEST_FILES), REMOVE));
    expect(text(page())).not.toContain(COPY.S15);
    await click(button(group(CHECK_CONFIG), REMOVE));
    expect(text(page())).toContain(COPY.S15);
  });
});

describe("S7 to S9: draft, checks and Save", () => {
  test("T-O9-14 Save sends the whole config with the status hash", async () => {
    const s = await open9();
    await openPage("beta");
    await fill(field(NAME, group(TESTS)), "units");
    await fill(field(COMMAND, group(TESTS)), "pnpm test --run");
    await fill(field(FOLDER, group(TESTS)), "app");
    await fill(field(MINUTES, group(TESTS)), "15");
    await click(button(group(CONSTRAINTS), ADD));
    await fill(field(NAME, group(CONSTRAINTS), 1), "lint");
    await fill(field(COMMAND, group(CONSTRAINTS), 1), "pnpm lint");
    await fill(field(COPY.S10), "Keep it small.\nKeep it fast.");
    await fill(field(TEST_FILES, group(TEST_FILES)), "spec/**");
    await fill(field(CHECK_CONFIG, group(CHECK_CONFIG)), "vite.config.ts");
    await fill(field(COPY.S16, group(COPY.S16)), "src/pay/**");
    await fill(field(COPY.S29, group(COPY.S29)), ".env.local");
    await fill(field(COPY.S27), "pnpm i");
    await retries(4);
    await click(choice(COPY.S21, ACCEPT_EDITS));
    await click(choice(COPY.S25, COPY.S26[1]));
    await click(choice(COPY.S18, COPY.S19[1]));
    expect(sent(s, "projectConfig.set")).toEqual([]);
    await click(save());
    const config: ProjectConfig = {
      test: [
        check("units", "pnpm test --run", "app", 15),
        check("e2e", "pnpm e2e", "web", 20),
      ],
      constraint: [
        check("types", "pnpm tsc --noEmit"),
        check("lint", "pnpm lint"),
      ],
      criteria: "Keep it small.\nKeep it fast.",
      testFiles: ["spec/**"],
      checkConfig: ["vite.config.ts"],
      criticalPaths: ["src/pay/**"],
      copyIgnored: [".env.local"],
      install: "pnpm i",
      defaultMode: "acceptEdits",
      gateRetries: 4,
      escalation: "showPlan",
      reviewMinimum: "approve",
    };
    expect(sent(s, "projectConfig.set")).toEqual([
      { projectId: "p2", baseHash: HA, config },
    ]);
  });

  test("T-O9-14 one edit sends the other eleven fields as they were, and a first Save has no base hash", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    await click(save());
    expect(lastConfig(s)).toEqual({ ...CFG_A, gateRetries: 3 });
    await openPage("alpha");
    await retries(3);
    await click(save());
    expect(lastSet(s)).toEqual({
      projectId: "p1",
      baseHash: null,
      config: { ...DEF, gateRetries: 3 },
    });
  });

  test("T-O9-15 when Save is disabled", async () => {
    const s = await open9();
    await openPage("beta");
    expect(save().disabled).toBe(true);
    await retries(3);
    expect(save().disabled).toBe(false);
    await retries(2);
    expect(save().disabled).toBe(true);
    await retries(3);
    await push(s, [conn("reconnecting")]);
    expect(save().disabled).toBe(true);
    await push(s, [UP]);
    expect(save().disabled).toBe(false);
    const d = s.fr.hold("projectConfig.set");
    await click(save());
    expect(save().disabled).toBe(true);
    await click(save());
    expect(sent(s, "projectConfig.set")).toHaveLength(1);
    d.reject(rpcError(-32603));
    await settle();
    expect(save().disabled).toBe(false);
    for (const state of ["changedOutside", "unreadable"] as const) {
      const now = status("p2", state, {
        hash: HB,
        problem: state === "unreadable" ? { kind: "syntax" } : null,
      });
      s.srv.configs.p2 = {
        status: now,
        config: state === "unreadable" ? null : CFG_A,
      };
      await push(s, [note("projectConfig.status", now)]);
      expect(buttons(page(), SAVE).filter((b) => !b.disabled)).toEqual([]);
    }
  });

  test("T-O9-16 Discard changes puts every field back and sends nothing", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(7);
    await fill(field(COPY.S27), "npm ci");
    await fill(field(COPY.S10), "x");
    expect(text(page())).toContain(COPY.S35);
    await click(button(page(), DISCARD));
    expect(field(COPY.S23).value).toBe("2");
    expect(field(COPY.S27).value).toBe(CFG_A.install);
    expect(field(COPY.S10).value).toBe(CFG_A.criteria);
    expect(text(page())).not.toContain(COPY.S35);
    expect(save().disabled).toBe(true);
    nothingWritten(s);
  });

  test("T-O9-17 a draft is kept in memory per project", async () => {
    await open9();
    await openPage("beta");
    await retries(4);
    await click(chatRow("c3"));
    expect(pages()).toHaveLength(0);
    await openPage("beta");
    expect(field(COPY.S23).value).toBe("4");
    expect(text(page())).toContain(COPY.S35);
    await openPage("alpha");
    expect(field(COPY.S23).value).toBe("2");
    expect(text(page())).not.toContain(COPY.S35);
    next();
    await open9();
    await openPage("beta");
    expect(field(COPY.S23).value).toBe("2");
    expect(text(page())).not.toContain(COPY.S35);
  });

  interface Row {
    what: string;
    at: () => HTMLElement;
    value: string;
    line?: string;
  }
  const inTests = (label: string, at = 0) => field(label, group(TESTS), at);
  const glob = () => field(TEST_FILES, group(TEST_FILES));
  const long = (n: number) => "x".repeat(n);
  const rows: Row[] = [
    { what: "name of 80", at: () => inTests(NAME), value: long(80) },
    {
      what: "name of 80 astral",
      at: () => inTests(NAME),
      value: "😀".repeat(80),
    },
    {
      what: "no name",
      at: () => inTests(NAME),
      value: "",
      line: COPY.S39.noName,
    },
    {
      what: "name of 81",
      at: () => inTests(NAME),
      value: long(81),
      line: COPY.S39.tooLong("80"),
    },
    {
      what: "name of 81 astral",
      at: () => inTests(NAME),
      value: "😀".repeat(81),
      line: COPY.S39.tooLong("80"),
    },
    {
      what: "same name in one list",
      at: () => inTests(NAME, 1),
      value: "unit",
      line: COPY.S39.sameName,
    },
    {
      what: "same name across lists",
      at: () => field(NAME, group(CONSTRAINTS)),
      value: "unit",
      line: COPY.S39.sameName,
    },
    {
      what: "a name in another case",
      at: () => field(NAME, group(CONSTRAINTS)),
      value: "Unit",
    },
    { what: "command of 500", at: () => inTests(COMMAND), value: long(500) },
    {
      what: "no command",
      at: () => inTests(COMMAND),
      value: "",
      line: COPY.S39.noCommand,
    },
    {
      what: "command of 501",
      at: () => inTests(COMMAND),
      value: long(501),
      line: COPY.S39.tooLong("500"),
    },
    {
      what: "command with LF",
      at: () => inTests(COMMAND),
      value: "a\nb",
      line: COPY.S39.oneLine,
    },
    { what: "folder of 260", at: () => inTests(FOLDER), value: long(260) },
    {
      what: "folder of 261",
      at: () => inTests(FOLDER),
      value: long(261),
      line: COPY.S39.tooLong("260"),
    },
    {
      what: "folder on two lines",
      at: () => inTests(FOLDER),
      value: "a\nb",
      line: COPY.S39.oneLine,
    },
    { what: "1 minute", at: () => inTests(MINUTES), value: "1" },
    { what: "60 minutes", at: () => inTests(MINUTES), value: "60" },
    ...["0", "61", "1.5", ""].map((value) => ({
      what: `minutes '${value}'`,
      at: () => inTests(MINUTES),
      value,
      line: COPY.S39.minutes,
    })),
    { what: "0 retries", at: () => field(COPY.S23), value: "0" },
    { what: "10 retries", at: () => field(COPY.S23), value: "10" },
    ...["-1", "11", ""].map((value) => ({
      what: `retries '${value}'`,
      at: () => field(COPY.S23),
      value,
      line: COPY.S39.retries,
    })),
    { what: "glob of 300", at: glob, value: long(300) },
    {
      what: "glob of 301",
      at: glob,
      value: long(301),
      line: COPY.S39.tooLong("300"),
    },
    { what: "no install", at: () => field(COPY.S27), value: "" },
    { what: "install of 500", at: () => field(COPY.S27), value: long(500) },
    {
      what: "install of 501",
      at: () => field(COPY.S27),
      value: long(501),
      line: COPY.S39.tooLong("500"),
    },
    {
      what: "install with LF",
      at: () => field(COPY.S27),
      value: "a\nb",
      line: COPY.S39.oneLine,
    },
    {
      what: "criteria of 1,000 with a break",
      at: () => field(COPY.S10),
      value: `${long(499)}\n${long(500)}`,
    },
    {
      what: "criteria of 1,001",
      at: () => field(COPY.S10),
      value: long(1001),
      line: COPY.S39.tooLong("1,000"),
    },
  ];

  test.each(rows)("T-O9-18 window check: $what", async (r) => {
    const s = await open9();
    await openPage("beta");
    await fill(r.at(), r.value);
    await click(save());
    if (r.line === undefined) {
      expect(sent(s, "projectConfig.set")).toHaveLength(1);
      return;
    }
    expect(sent(s, "projectConfig.set")).toEqual([]);
    expect(lineAt(r.at())).toBe(r.line);
    expect(save().disabled).toBe(false);
  });

  test("T-O9-18 a lone CR in a loaded command blocks Save at its field", async () => {
    const s = await open9({ p2: { ...CFG_A, test: [check("unit", "a\rb")] } });
    await openPage("beta");
    await retries(3);
    await click(save());
    expect(sent(s, "projectConfig.set")).toEqual([]);
    expect(lineAt(inTests(COMMAND))).toBe(COPY.S39.oneLine);
  });

  const nineteen = Array.from({ length: 19 }, (_, i) =>
    check(`t${String(i)}`, "x"),
  );
  test.each<{ name: string; p2: Partial<ProjectConfig>; line: string }>([
    { name: TESTS, p2: { test: nineteen }, line: COPY.S39.checks },
    { name: CONSTRAINTS, p2: { constraint: nineteen }, line: COPY.S39.checks },
    {
      name: COPY.S16,
      p2: { criticalPaths: Array<string>(199).fill("a/**") },
      line: COPY.S39.globs,
    },
  ])(
    "T-O9-18 $name takes its full count, and one more blocks at the list until it goes",
    async ({ name, p2, line }) => {
      const s = await open9({ p2: { ...CFG_A, ...p2 } });
      await openPage("beta");
      const add = async (value: string) => {
        await click(button(group(name), ADD));
        const last = must(
          Array.from(group(name).querySelectorAll(".entry-form, .entry")).at(
            -1,
          ),
        );
        const [first, second] = last.querySelectorAll("textarea");
        await fill(must(first), value);
        if (last.classList.contains("entry-form")) {
          await fill(must(second), "x");
        }
      };
      await add("one");
      await click(save());
      expect(sent(s, "projectConfig.set")).toHaveLength(1);
      await add("two");
      await click(save());
      expect(sent(s, "projectConfig.set")).toHaveLength(1);
      expect(text(group(name))).toContain(line);
      await click(button(group(name), REMOVE));
      expect(text(group(name))).not.toContain(line);
      await click(save());
      expect(sent(s, "projectConfig.set")).toHaveLength(2);
    },
  );

  test("T-O9-18 the criteria counter counts characters, an astral one as one", async () => {
    await open9();
    await openPage("beta");
    await fill(field(COPY.S10), `${long(999)}😀`);
    expect(text(page())).toContain(COPY.S12("1,000"));
    await fill(field(COPY.S10), `${long(1000)}😀`);
    expect(text(page())).toContain(COPY.S12("1,001"));
  });

  test("T-O9-19 the daemon stays the authority: its field gets the line, or S-40 shows above Save", async () => {
    const s = await open9();
    await openPage("beta");
    let named: string | undefined;
    s.fr.on("projectConfig.set", () => {
      throw rpcError(
        -32602,
        "invalidConfig",
        named === undefined ? {} : { field: named },
      );
    });
    const refuse = async (at: string | undefined, n: number) => {
      named = at;
      await retries(n);
      await click(save());
    };
    await refuse("testFiles", 3);
    expect(text(group(TEST_FILES))).toContain(COPY.S40);
    await refuse("test[0].command", 4);
    expect(lineAt(inTests(COMMAND))).toBe(COPY.S40);
    await refuse("copyIgnored[0]", 5);
    expect(lineAt(field(COPY.S29, group(COPY.S29)))).toBe(COPY.S40);
    for (const [i, at] of [undefined, "v"].entries()) {
      await refuse(at, 6 + i);
      const lines = page().querySelectorAll(".field-error");
      expect(lines).toHaveLength(1);
      expect(text(must(lines[0]))).toBe(COPY.S40);
      expect(before(must(lines[0]), save())).toBe(true);
      expect(must(save().closest("footer")).contains(must(lines[0]))).toBe(
        true,
      );
    }
    named = "test[0].name";
    await fill(inTests(NAME), " unit");
    await click(save());
    expect(lastConfig(s).test[0]?.name).toBe(" unit");
    expect(lineAt(inTests(NAME))).toBe(COPY.S40);
  });

  test("T-O9-20 glob syntax is checked only by the daemon", async () => {
    const s = await open9();
    await openPage("beta");
    await click(button(group(TEST_FILES), ADD));
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "invalidConfig", { field: "testFiles[1]" });
    });
    const at = () => field(TEST_FILES, group(TEST_FILES), 1);
    for (const [i, bad] of ["a/../b", "!x", "C:foo"].entries()) {
      await fill(at(), bad);
      expect(lineAt(at())).toBeNull();
      await click(save());
      expect(sent(s, "projectConfig.set")).toHaveLength(i + 1);
      expect(lastConfig(s).testFiles[1]).toBe(bad);
      expect(lineAt(at())).toBe(COPY.S40);
    }
  });

  test("T-O9-21 the caps come from the generated constants", () => {
    for (const file of ["model/config.ts", "ui/Settings.tsx"]) {
      expect(source(file)).toContain('"../generated/ProjectConfigConstants"');
      expect(source(file)).not.toMatch(
        /\b(?:20|60|80|200|260|300|500|1000|1_000)\b/,
      );
    }
  });

  test("T-O9-22 answers to Save", async () => {
    const s = await open9();
    await openPage("beta");
    await retries(3);
    const reads = gets(s, "p2");
    await click(save());
    expect(gets(s, "p2")).toBe(reads + 1);
    expect(field(COPY.S23).value).toBe("3");
    expect(text(page())).toContain(COPY.S36);
    expect(text(page())).not.toContain(COPY.S35);
    expect(save().disabled).toBe(true);
    await retries(4);
    const refuse = async (e: Error) => {
      s.fr.on("projectConfig.set", () => {
        throw e;
      });
      await click(save());
    };
    const barLines = () =>
      Array.from(
        must(page().querySelector("footer")).querySelectorAll(".field-error"),
      ).map((l) => text(l));
    for (const e of [
      rpcError(-32603),
      disconnected(),
      rpcError(-32602, "unknownProject"),
    ]) {
      await refuse(e);
      expect(barLines()).toHaveLength(1);
      expect(barLines()[0]).toMatch(/\w/);
      expect(barLines()[0]).not.toMatch(/-32|internal|unknownProject|[{}]/);
      expect(field(COPY.S23).value).toBe("4");
    }
    expect(barLines()).toEqual([COPY.S50]);
    for (const [reason, state] of [
      ["configHeld", "changedOutside"],
      ["configUnreadable", "unreadable"],
    ] as const) {
      s.srv.configs.p2 = {
        status: status("p2", "ok", { hash: HB }),
        config: { ...CFG_A, gateRetries: 3 },
      };
      await push(s, [cfgStatus("p2", "ok", { hash: HB })]);
      expect(held()).toBeNull();
      s.srv.configs.p2 = {
        status: status("p2", state, {
          problem: state === "unreadable" ? { kind: "locked" } : null,
        }),
        config: state === "unreadable" ? null : CFG_A,
      };
      await refuse(rpcError(-32602, reason));
      expect(held()).not.toBeNull();
    }
  });

  test("T-O9-22 a project svapna doesn't know shows S-50 when the page opens", async () => {
    await open9({
      configure: (fr) => {
        fr.on("projectConfig.get", () => {
          throw rpcError(-32602, "unknownProject");
        });
      },
    });
    await openPage("alpha");
    expect(text(page())).toContain(COPY.S50);
  });
});

describe("S10 to S12: the file", () => {
  test("T-O9-23 unknown keys and the file path show escaped, with a copy button", async () => {
    const wrote: string[] = [];
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: {
        writeText: (t: string) => {
          wrote.push(t);
          return Promise.resolve();
        },
      },
    });
    const s = await open9({
      configure: (_fr, srv) => {
        must(srv.configs.p1).status.unknownKeys = [
          "judge",
          "test[0].owner",
          HS,
        ];
      },
    });
    await openPage("alpha");
    expect(text(page())).toContain(
      `${COPY.S41}judge, test[0].owner, ${HS_SHOWN}`,
    );
    expect(text(page())).toContain(COPY.S42 + F1);
    const file = () => must(page().querySelector(".settings-file"));
    plainText(file());
    await click(button(file(), "Copy"));
    expect(wrote).toEqual([F1]);
    const path = `C:\\h\\${HS}.toml`;
    s.srv.configs.p1 = {
      status: status("p1", "ok", { file: path }),
      config: DEF,
    };
    await push(s, [cfgStatus("p1", "ok", { file: path })]);
    expect(text(page())).toContain(`${COPY.S42}C:\\h\\${HS_SHOWN}.toml`);
    expect(text(page())).not.toContain(COPY.S41);
    plainText(file());
  });

  test("T-O9-24 what the page leaves out", async () => {
    await open9();
    await openPage("beta");
    const labels = Array.from(
      page().querySelectorAll("label, legend, h2, h3, button"),
    )
      .map((e) => text(e))
      .filter((l) => l !== "Shell");
    for (const out of [
      /judge/i,
      /isolat/i,
      /writer/i,
      /plan review/i,
      /preference/i,
      /shell/i,
      /install time/i,
      /without asking/i,
    ]) {
      expect(labels.filter((l) => out.test(l))).toEqual([]);
    }
    expect(page().querySelectorAll("input[type=checkbox]")).toHaveLength(0);
  });
});

describe("S5, S6: the knobs and Auto", () => {
  const STALE = {
    chats: [o9Info("c1"), o9Info("c3", { autoNoticeVersion: V - 1 })],
  };
  const autoCfg: ProjectConfig = { ...CFG_A, defaultMode: "auto" };

  test("T-O9-25 each choice sends its wire value", async () => {
    const s = await open9();
    await openPage("beta");
    const r = field(COPY.S23) as HTMLInputElement;
    expect([r.type, r.min, r.max]).toEqual(["number", "0", "10"]);
    const wire = [
      [COPY.S21, COPY.S22, "defaultMode", ["ask", "acceptEdits", "auto"]],
      [COPY.S25, COPY.S26, "escalation", ["ask", "showPlan"]],
      [COPY.S18, COPY.S19, "reviewMinimum", ["auto", "approve", "inspect"]],
    ] as const;
    for (const [knob, names, at, values] of wire) {
      expect(labelsOf(knob)).toEqual(names);
      for (const i of [...names.keys()].reverse()) {
        await click(choice(knob, must(names[i])));
        await click(save());
        expect(lastConfig(s)[at]).toBe(values[i]);
      }
    }
  });

  test("T-O9-26 Auto is offered only when it is available", async () => {
    for (const [availability, offered] of [
      ["off", false],
      [undefined, false],
      ["maybe", false],
      ["dev", true],
      ["on", true],
    ] as const) {
      await open9({ availability });
      await openPage("beta");
      expect(labelsOf(COPY.S21)).toEqual(
        offered ? COPY.S22 : [ASK, ACCEPT_EDITS],
      );
      next();
    }
  });

  test("T-O9-27 picking Auto opens the notice, and only Turn on Auto acknowledges it", async () => {
    const s = await open9(STALE);
    await openPage("beta");
    const want = noticeText("beta");
    for (const leave of [
      () => click(noticeButton("Not now")),
      () => key("Escape"),
    ]) {
      await click(choice(COPY.S21, AUTO));
      const d = must(notice());
      expect(text(d.querySelector("h2"))).toBe(want.heading);
      for (const p of [...want.paragraphs, ...want.items]) {
        expect(text(d)).toContain(p);
      }
      expect(document.activeElement).toBe(noticeButton("Not now"));
      for (const k of ["y", "a", "n", "t"]) {
        await key(k);
      }
      expect(notice()).not.toBeNull();
      await leave();
      expect(notice()).toBeNull();
      expect(picked(COPY.S21)).toBe(ASK);
      nothingWritten(s);
    }
    s.fr.on("autoNotice.acknowledge", () => {
      throw rpcError(-32603);
    });
    await click(choice(COPY.S21, AUTO));
    await click(noticeButton("Turn on Auto"));
    expect(must(notice()).querySelector(".ask-error")).not.toBeNull();
    expect(picked(COPY.S21)).toBe(ASK);
    await click(noticeButton("Not now"));
    expect(save().disabled).toBe(true);
    s.fr.on("autoNotice.acknowledge", () => ({}));
    s.fr.calls.length = 0;
    await click(choice(COPY.S21, AUTO));
    await click(noticeButton("Turn on Auto"));
    expect(sent(s, "autoNotice.acknowledge")).toEqual([
      { projectId: "p2", version: V },
    ]);
    expect(sent(s, "chat.setMode")).toEqual([]);
    expect(sent(s, "projectConfig.set")).toEqual([]);
    expect(notice()).toBeNull();
    expect(picked(COPY.S21)).toBe(AUTO);
    expect(text(page())).toContain(COPY.S35);
    await click(save());
    expect(lastConfig(s).defaultMode).toBe("auto");
  });

  test("T-O9-28, 29 the acknowledgement outlives Discard, and then Auto needs no notice", async () => {
    const s = await open9(STALE);
    await openPage("beta");
    await click(choice(COPY.S21, AUTO));
    await click(noticeButton("Turn on Auto"));
    await push(s, [noticeStatus("p2", V)]);
    await click(button(page(), DISCARD));
    expect(picked(COPY.S21)).toBe(ASK);
    s.fr.calls.length = 0;
    await click(choice(COPY.S21, AUTO));
    expect(notice()).toBeNull();
    expect(picked(COPY.S21)).toBe(AUTO);
    expect(text(page())).toContain(COPY.S35);
    nothingWritten(s);
  });

  test("T-O9-30 the line for an Auto default not taken", async () => {
    const s = await open9({ ...STALE, p2: autoCfg });
    await openPage("beta");
    expect(text(page())).toContain(COPY.S32);
    expect(text(page())).not.toContain(COPY.S31);
    await click(button(page(), COPY.S33));
    await click(noticeButton("Turn on Auto"));
    expect(sent(s, "autoNotice.acknowledge")).toEqual([
      { projectId: "p2", version: V },
    ]);
    await push(s, [noticeStatus("p2", V)]);
    expect(text(page())).not.toContain(COPY.S32);
    expect(picked(COPY.S21)).toBe(AUTO);
    expect(save().disabled).toBe(true);
    next();
    await open9({ ...STALE, p2: autoCfg, availability: "off" });
    await openPage("beta");
    expect(text(page())).toContain(COPY.S31);
    expect(text(page())).not.toContain(COPY.S32);
    expect(buttons(page(), COPY.S33)).toEqual([]);
    expect(picked(COPY.S21)).toBe(AUTO);
    expect(choice(COPY.S21, AUTO).disabled).toBe(true);
    next();
    await open9({ p2: autoCfg });
    await openPage("beta");
    expect(text(page())).not.toContain(COPY.S31);
    expect(text(page())).not.toContain(COPY.S32);
  });

  test("T-O9-31 an unchanged Auto may be saved back, and nothing else makes it Auto", async () => {
    const s = await open9({ p2: autoCfg, availability: "off" });
    await openPage("beta");
    await retries(3);
    await click(save());
    expect(lastConfig(s)).toEqual({ ...autoCfg, gateRetries: 3 });
    next();
    const t = await open9({ availability: "off" });
    await openPage("beta");
    act(() => {
      t.store.pickDefaultMode("p2", "auto");
    });
    await retries(3);
    await click(save());
    expect(lastConfig(t).defaultMode).toBe("ask");
    next();
    const u = await open9(STALE);
    await openPage("beta");
    await click(choice(COPY.S21, AUTO));
    await click(noticeButton("Not now"));
    await retries(3);
    await click(save());
    expect(lastConfig(u).defaultMode).toBe("ask");
  });
});

describe("E3: editable values", () => {
  const under = (el: Element) =>
    el.parentElement?.querySelector(".field-hidden") ?? null;

  test("T-O9-125 a value with hidden characters shows escaped under its input, and saves unchanged", async () => {
    const command = "pnpm test\u202E";
    const name = "un\u200Bit";
    const s = await open9({ p2: { ...CFG_A, test: [check(name, command)] } });
    await openPage("beta");
    expect(field(COMMAND, group(TESTS)).value).toBe(command);
    expect(text(under(field(COMMAND, group(TESTS))))).toBe(
      COPY.S48 + esc(command),
    );
    expect(text(under(field(NAME, group(TESTS))))).toBe(COPY.S48 + esc(name));
    expect(under(field(COPY.S27))).toBeNull();
    await retries(3);
    await click(save());
    expect(lastConfig(s).test).toEqual([check(name, command)]);
    await fill(field(COPY.S10), "one\ntwo");
    expect(under(field(COPY.S10))).toBeNull();
    await fill(field(COPY.S10), "one\u202E\ntwo");
    expect(must(under(field(COPY.S10))).textContent).toBe(
      `${COPY.S48}one<U+202E>\ntwo`,
    );
  });

  test("T-O9-125 a CR in saved criteria shows as an escape", async () => {
    await open9({ p2: { ...CFG_A, criteria: "one\r\ntwo" } });
    await openPage("beta");
    expect(must(under(field(COPY.S10))).textContent).toBe(
      `${COPY.S48}one<U+000D>\ntwo`,
    );
  });
});
