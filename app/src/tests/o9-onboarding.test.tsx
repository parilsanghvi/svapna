// @vitest-environment jsdom
// O9b: the setup card, the onboarding chat, its draft's row and Run onboarding again (o9-app-tests.md T-O9-32, 34, 41, 64 to 76).
import { fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ProjectConfigProposal } from "../generated/ProjectConfigProposal";
import type { ProjectConfigState } from "../generated/ProjectConfigState";
import type { AllowedMethod } from "../relay/types";
import { before, must } from "./a4-fixtures";
import {
  type FakeRelay,
  HELLO,
  composer,
  conn,
  disconnected,
  ev,
  openChat,
  push,
  rowTexts,
  rpcError,
  settle,
  shownText,
  stateChanged,
  type,
} from "./harness";
import {
  COPY,
  DEF,
  HA,
  HB,
  HS_NAME,
  HS_NAME_SHOWN,
  type Opts,
  PROP,
  PROP0,
  type Setup9,
  button,
  buttons,
  cfgStatus,
  chatPane,
  chatRow,
  click,
  composerBox,
  drafted,
  field,
  gear,
  key,
  next,
  noteEv,
  nothingWritten,
  o1Info,
  o9Info,
  open9,
  openPage,
  page,
  pages,
  paneLine,
  plainText,
  proposalEv,
  retries,
  sent,
  setupCard,
  status,
  text,
  useO9Env,
  wsNote,
} from "./o9-fixtures";

useO9Env();

const UP = conn("connected", { daemon: HELLO, notice: null });
const [SET_UP, SKIP] = COPY.C3;
const [DRAFTED, REVIEW] = COPY.C5;
const RAW_KIND = "onboardingLimit";

const START_ERRORS = [
  ["readOnly", COPY.S45],
  ["configHeld", COPY.C4],
  ["configUnreadable", COPY.C6],
  ["onboardingRunning", COPY.S46],
  ["projectAskPending", COPY.S47],
] as const;

function gets(s: Setup9, projectId = "p1"): number {
  return sent(s, "projectConfig.get").filter((p) => p.projectId === projectId)
    .length;
}

function looks(s: Setup9, chatId: string): [number, number] {
  const count = (m: AllowedMethod) =>
    sent(s, m).filter((p) => p.chatId === chatId).length;
  return [count("chat.subscribe"), count("chat.unsubscribe")];
}

function offered(): string[] {
  const c = setupCard();
  return c === null
    ? []
    : Array.from(c.querySelectorAll("button")).map((b) => text(b));
}

// The daemon starts an onboarding chat, or makes a plain one, and lists it from then on.
function answersWith(fr: FakeRelay, info: ChatInfo): void {
  const answer = () => {
    fr.chats = [...fr.chats, info];
    return { chatId: info.chatId, projectId: info.projectId, mode: "ask" };
  };
  fr.on("onboarding.start", answer);
  fr.on("chat.create", answer);
}

// UI-2 UC2: typed text makes the open chat a used one, so a second chat in its folder is made.
async function newChat(s: Setup9, chatId: string): Promise<void> {
  type(composer(), "x");
  answersWith(s.fr, { ...o9Info("c1"), chatId });
  await click(button(chatPane(), "Another chat in this folder"));
  expect(s.store.getSnapshot().openChatId).toBe(chatId);
}

async function openO1(o: Opts = {}): Promise<Setup9> {
  return open9({
    chats: [o9Info("c1"), o1Info()],
    stored: { o1: drafted() },
    open: "o1",
    ...o,
  });
}

describe("C1, C2: when the card shows", () => {
  test("T-O9-64 the card shows when every condition holds, after one get, and one more on a reconnect", async () => {
    const s = await open9();
    const card = must(setupCard());
    expect(before(card, must(composerBox()))).toBe(true);
    expect(chatPane().contains(card)).toBe(true);
    expect(offered()).toEqual([SET_UP, SKIP]);
    expect(gets(s)).toBe(1);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(gets(s)).toBe(2);
    expect(offered()).toEqual([SET_UP, SKIP]);
    nothingWritten(s);
    next();
    await open9({ chats: [o9Info("c1", { workspaceState: "preparing" })] });
    expect(offered()).toEqual([SET_UP, SKIP]);
  });

  test("T-O9-65 no card in an onboarding chat, after a user message, in a chat that can't be written to, or while a run is on", async () => {
    const cases: Opts[] = [
      {
        chats: [o9Info("c1"), o1Info()],
        open: "o1",
        stored: { o1: drafted() },
      },
      { open: "c2" },
      ...(["readOnly", "failed", "damaged"] as const).map((workspaceState) => ({
        chats: [o9Info("c1", { workspaceState })],
      })),
      { chats: [o9Info("c1"), o1Info({ state: "running", openTask: true })] },
      {
        chats: [
          o9Info("c1"),
          o1Info({ lastSeq: 0, workspaceState: "preparing" }),
        ],
      },
    ];
    for (const c of cases) {
      await open9(c);
      expect(setupCard()).toBeNull();
      next();
    }
  });

  test("T-O9-65 no card with a settings file, or while its state isn't ok", async () => {
    const rows: [ProjectConfigState, boolean][] = [
      ["ok", true],
      ["changedOutside", false],
      ["changedOutside", true],
      ["unreadable", true],
    ];
    for (const [state, exists] of rows) {
      await open9({
        configure: (_fr, srv) => {
          srv.configs.p1 = {
            status: status("p1", state, { exists }),
            config: state === "unreadable" ? null : DEF,
          };
        },
      });
      expect(setupCard()).toBeNull();
      next();
    }
  });

  test("T-O9-65 the card comes back when a run ends with no draft", async () => {
    const s = await open9({
      chats: [
        o9Info("c1"),
        o1Info({ state: "running", openTask: true, lastSeq: 2 }),
      ],
    });
    expect(setupCard()).toBeNull();
    await push(s, [stateChanged("o1", "stopped", 3)]);
    expect(offered()).toEqual([SET_UP, SKIP]);
    next();
    await open9({
      chats: [o9Info("c1"), o1Info({ state: "stopped", openTask: true })],
    });
    expect(offered()).toEqual([SET_UP, SKIP]);
    next();
    const never = await open9({
      chats: [o9Info("c1"), o1Info({ lastSeq: 1 })],
      stored: {
        o1: [
          { type: "error", kind: "interruptedByRestart", message: "Cut off." },
        ],
      },
    });
    expect(offered()).toEqual([SET_UP, SKIP]);
    expect(looks(never, "o1")).toEqual([1, 1]);
  });

  test("T-O9-66 a first modeChanged record doesn't hide it", async () => {
    await open9({
      chats: [o9Info("c1", { mode: "acceptEdits", lastSeq: 1 })],
      stored: { c1: [{ type: "modeChanged", mode: "acceptEdits" }] },
    });
    expect(offered()).toEqual([SET_UP, SKIP]);
  });

  test("T-O9-67, 41 its text, its two buttons, Set up primary, no accent, and no key answers it", async () => {
    const s = await open9();
    const card = must(setupCard());
    expect(text(card)).toBe(`${COPY.C1}${COPY.C2}${SET_UP}${SKIP}`);
    expect(
      card.querySelectorAll("a, input, [tabindex], [onclick]"),
    ).toHaveLength(0);
    expect(
      Array.from(card.querySelectorAll("button")).map((b) => b.className),
    ).toEqual(["primary", "ghost"]);
    expect(card.closest("[data-ask-live]")).toBeNull();
    for (const k of ["y", "a", "n", "t", "Enter"]) {
      await key(k, document.body);
    }
    nothingWritten(s);
    expect(setupCard()).not.toBeNull();
  });
});

describe("C3 to C5: what the card does", () => {
  test("T-O9-68 Set up starts a run in the chat's folder and opens it", async () => {
    const s = await open9({
      chats: [o9Info("c1", { folder: "C:\\work\\alpha\\web" })],
    });
    answersWith(
      s.fr,
      o1Info({ chatId: "o2", lastSeq: 0, workspaceState: "preparing" }),
    );
    await click(button(must(setupCard()), SET_UP));
    expect(sent(s, "onboarding.start")).toEqual([
      { folder: "C:\\work\\alpha\\web" },
    ]);
    expect(s.store.getSnapshot().openChatId).toBe("o2");
    expect(text(chatPane().querySelector("header"))).toContain(COPY.B1);
    expect(composerBox()).toBeNull();
    await click(chatRow("c1"));
    expect(setupCard()).toBeNull();
  });

  test("T-O9-68 each refusal shows its line on the card", async () => {
    const s = await open9();
    for (const [reason, line] of START_ERRORS) {
      s.fr.on("onboarding.start", () => {
        throw rpcError(-32602, reason);
      });
      await click(button(must(setupCard()), SET_UP));
      expect(text(must(setupCard()).querySelector(".field-error"))).toBe(line);
      expect(button(must(setupCard()), SET_UP).disabled).toBe(false);
    }
    expect(s.store.getSnapshot().openChatId).toBe("c1");
  });

  test("T-O9-68 a refusal for changed settings brings the held line in place of this card", async () => {
    const s = await open9();
    s.fr.on("onboarding.start", () => {
      throw rpcError(-32602, "configHeld");
    });
    s.srv.configs.p1 = {
      status: status("p1", "changedOutside", { hash: HB }),
      config: DEF,
    };
    await click(button(must(setupCard()), SET_UP));
    expect(setupCard()).toBeNull();
    expect(text(paneLine())).toBe(`${COPY.HC1("alpha")} ${COPY.H10}`);
  });

  test("T-O9-68 both buttons are off while disconnected or while either call is out", async () => {
    const s = await open9();
    const off = () =>
      [SET_UP, SKIP].map((b) => button(must(setupCard()), b).disabled);
    expect(off()).toEqual([false, false]);
    await push(s, [conn("reconnecting")]);
    expect(off()).toEqual([true, true]);
    await push(s, [UP]);
    expect(off()).toEqual([false, false]);
    for (const [method, name] of [
      ["onboarding.start", SET_UP],
      ["projectConfig.set", SKIP],
    ] as const) {
      const d = s.fr.hold(method);
      await click(button(must(setupCard()), name));
      expect(off()).toEqual([true, true]);
      d.reject(disconnected());
      await settle();
      expect(off()).toEqual([false, false]);
      expect(text(must(setupCard()).querySelector(".field-error"))).not.toBe(
        "",
      );
    }
  });

  test("T-O9-69 Skip writes every default, and the card goes on its answer", async () => {
    const s = await open9();
    s.fr.on("projectConfig.set", () => ({ hash: HA }));
    const d = s.fr.hold("projectConfig.get");
    await click(button(must(setupCard()), SKIP));
    expect(sent(s, "projectConfig.set")).toEqual([
      { projectId: "p1", baseHash: null, config: DEF },
    ]);
    expect(setupCard()).toBeNull();
    s.srv.configs.p1 = { status: status("p1", "ok"), config: DEF };
    d.resolve(s.srv.configs.p1);
    await settle();
    await newChat(s, "c4");
    expect(setupCard()).toBeNull();
  });

  test("T-O9-69 a status that shows the file first ends the card at once", async () => {
    const s = await open9();
    const d = s.fr.hold("projectConfig.set");
    await click(button(must(setupCard()), SKIP));
    expect(setupCard()).not.toBeNull();
    s.srv.configs.p1 = { status: status("p1", "ok"), config: DEF };
    await push(s, [cfgStatus("p1", "ok", { hash: HA })]);
    expect(setupCard()).toBeNull();
    d.resolve({ hash: HA });
    await settle();
    expect(setupCard()).toBeNull();
  });

  test("T-O9-69 a refused Skip keeps the card until a get or a status shows the file", async () => {
    const s = await open9();
    s.fr.on("projectConfig.set", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    const d = s.fr.hold("projectConfig.get");
    await click(button(must(setupCard()), SKIP));
    expect(gets(s)).toBe(2);
    expect(setupCard()).not.toBeNull();
    d.resolve({ status: status("p1", "ok"), config: DEF });
    await settle();
    expect(setupCard()).toBeNull();
    next();
    const t = await open9();
    t.fr.on("projectConfig.set", () => {
      throw rpcError(-32603, "shuttingDown");
    });
    await click(button(must(setupCard()), SKIP));
    expect(text(must(setupCard()).querySelector(".field-error"))).toMatch(/\w/);
  });

  test("T-O9-70 a message ends the card in that chat only", async () => {
    const s = await open9();
    type(composer(), "hello");
    await click(button(chatPane(), "Send"));
    expect(sent(s, "chat.send")).toHaveLength(1);
    await push(s, [
      ev("c1", 1, {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "hello", origin: "typed" }],
      }),
    ]);
    expect(setupCard()).toBeNull();
    await newChat(s, "c4");
    expect(offered()).toEqual([SET_UP, SKIP]);
  });
});

describe("C5: an unreviewed draft", () => {
  const chats = [o9Info("c1"), o1Info()];

  test("T-O9-71 is offered in place of Set up, and its form comes back to this chat", async () => {
    const s = await open9({ chats, stored: { o1: drafted() } });
    expect(offered()).toEqual([REVIEW, SKIP]);
    expect(text(setupCard())).toContain(DRAFTED);
    await click(button(must(setupCard()), REVIEW));
    expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
    expect(text(page())).toContain("pnpm lint");
    nothingWritten(s);
    await click(button(page(), SKIP));
    expect(pages()).toHaveLength(0);
    expect(s.store.getSnapshot().openChatId).toBe("c1");
    expect(sent(s, "onboarding.start")).toEqual([]);
    expect(setupCard()).toBeNull();
  });

  test("T-O9-71 the look is one subscribe from 0 and one unsubscribe, and a second new chat needs none", async () => {
    const s = await open9({ chats, stored: { o1: drafted() } });
    expect(sent(s, "chat.subscribe")).toContainEqual({
      chatId: "o1",
      afterSeq: 0,
    });
    expect(looks(s, "o1")).toEqual([1, 1]);
    await newChat(s, "c4");
    expect(offered()).toEqual([REVIEW, SKIP]);
    expect(looks(s, "o1")).toEqual([1, 1]);
    await push(s, [conn("reconnecting")]);
    await push(s, [UP]);
    expect(offered()).toEqual([REVIEW, SKIP]);
    expect(looks(s, "o1")).toEqual([2, 2]);
  });

  test("T-O9-71 no look at a stopped, running or open onboarding chat, at another project's, or where no card would show", async () => {
    const others = [
      o1Info({ state: "stopped" }),
      o1Info({ state: "running" }),
      o1Info({ openTask: true }),
      o1Info({ lastSeq: 0 }),
      o1Info({ projectId: "p2" }),
    ];
    for (const other of others) {
      const s = await open9({
        chats: [o9Info("c1"), other],
        stored: { o1: drafted() },
      });
      expect(looks(s, "o1")).toEqual([0, 0]);
      next();
    }
    const old = await open9({
      chats: [o9Info("c2"), o1Info()],
      stored: { o1: drafted() },
      open: "c2",
    });
    expect(looks(old, "o1")).toEqual([0, 0]);
    next();
    const set = await open9({
      chats,
      stored: { o1: drafted() },
      configure: (_fr, srv) => {
        srv.configs.p1 = { status: status("p1", "ok"), config: DEF };
      },
    });
    expect(looks(set, "o1")).toEqual([0, 0]);
  });

  test("T-O9-71 it looks newest first and stops at the first chat with a draft", async () => {
    const at = (chatId: string, day: string) =>
      o1Info({ chatId, createdAt: `2026-11-${day}T09:00:00Z` });
    const s = await open9({
      chats: [o9Info("c1"), at("oa", "26"), at("ob", "28"), at("oc", "27")],
      stored: {
        oa: drafted(),
        ob: [noteEv("onboardingListing", "x")],
        oc: drafted({ ...PROP0, test: [{ name: "oc", command: "run-oc" }] }),
      },
    });
    expect(offered()).toEqual([REVIEW, SKIP]);
    expect(looks(s, "ob")).toEqual([1, 1]);
    expect(looks(s, "oc")).toEqual([1, 1]);
    expect(looks(s, "oa")).toEqual([0, 0]);
    await click(button(must(setupCard()), REVIEW));
    expect(text(page())).toContain("run-oc");
  });

  test("T-O9-71 until the look ends the card offers neither, then what it found", async () => {
    const s = await open9({
      chats,
      configure: (fr) => {
        fr.on("chat.subscribe", (p) => ({
          lastSeq: p.chatId === "o1" ? 5 : 0,
        }));
      },
    });
    const neither = () => {
      expect(offered()).not.toContain(SET_UP);
      expect(offered()).not.toContain(REVIEW);
    };
    neither();
    const events = drafted().map((e, i) => ev("o1", i + 1, e));
    await push(s, events.slice(0, 4));
    neither();
    expect(looks(s, "o1")).toEqual([1, 0]);
    await push(s, events.slice(4));
    expect(offered()).toEqual([REVIEW, SKIP]);
    expect(looks(s, "o1")).toEqual([1, 1]);
  });

  test("T-O9-71 a failed look offers neither, and the next chat.list or reconnect tries again", async () => {
    for (const again of ["list", "reconnect"]) {
      let broken = true;
      const t = await open9({
        chats,
        configure: (fr) => {
          fr.on("chat.subscribe", (p) => {
            if (p.chatId !== "o1") {
              return { lastSeq: 0 };
            }
            if (broken) {
              throw rpcError(-32603);
            }
            queueMicrotask(() => {
              fr.push(drafted().map((e, i) => ev("o1", i + 1, e)));
            });
            return { lastSeq: 5 };
          });
        },
      });
      expect(setupCard()).not.toBeNull();
      expect(offered()).not.toContain(SET_UP);
      expect(offered()).not.toContain(REVIEW);
      expect(looks(t, "o1")[0]).toBe(1);
      broken = false;
      if (again === "list") {
        await push(t, [stateChanged("unheard", "idle", 1)]);
      } else {
        await push(t, [conn("reconnecting")]);
        await push(t, [UP]);
      }
      expect(offered()).toEqual([REVIEW, SKIP]);
      expect(looks(t, "o1")[0]).toBe(2);
      next();
    }
  });

  test("T-O9-71 a run that ends with a draft while the chat is open turns the card to the draft", async () => {
    const s = await open9({
      chats: [
        o9Info("c1"),
        o1Info({ state: "running", openTask: true, lastSeq: 2 }),
      ],
      stored: { o1: drafted() },
    });
    expect(setupCard()).toBeNull();
    await push(s, [stateChanged("o1", "idle", 5)]);
    expect(offered()).toEqual([REVIEW, SKIP]);
  });
});

describe("B: the onboarding chat", () => {
  test("T-O9-72 its name, in the sidebar and its header", async () => {
    await openO1();
    expect(text(chatRow("o1").querySelector(".chat-title"))).toBe(COPY.B1);
    expect(text(chatPane().querySelector("header h1"))).toBe(COPY.B1);
    expect(text(chatRow("c1").querySelector(".chat-title"))).toBe("alpha");
  });

  test("T-O9-73 no composer, no mode indicator, and Stop and Esc cancel the run", async () => {
    const s = await openO1({
      chats: [
        o9Info("c1"),
        o1Info({ state: "running", openTask: true, lastSeq: 2 }),
      ],
      stored: { o1: drafted().slice(0, 2) },
    });
    expect(text(chatPane())).toContain(COPY.B2("alpha"));
    expect(chatPane().querySelectorAll("textarea, input")).toHaveLength(0);
    expect(chatPane().querySelector("button.mode")).toBeNull();
    fireEvent.keyDown(document.body, { key: "Tab", shiftKey: true });
    await settle();
    nothingWritten(s);
    await click(button(chatPane(), "Stop"));
    expect(sent(s, "chat.cancel")).toEqual([{ chatId: "o1" }]);
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toEqual([
      { chatId: "o1" },
      { chatId: "o1" },
    ]);
    await push(s, [stateChanged("o1", "stopped", 3)]);
    expect(buttons(chatPane(), "Stop")).toEqual([]);
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toHaveLength(2);
    expect(text(chatPane())).toContain(COPY.B2("alpha"));
  });

  test("T-O9-73 Stop also drops a run whose private copy is still being made (O7 H7)", async () => {
    const s = await openO1({
      chats: [
        o9Info("c1"),
        o1Info({ lastSeq: 0, workspaceState: "preparing" }),
      ],
      stored: { o1: [] },
    });
    await key("Escape", document.body);
    await click(button(chatPane(), "Stop"));
    expect(sent(s, "chat.cancel")).toHaveLength(2);
    await push(s, [wsNote("o1")]);
    expect(buttons(chatPane(), "Stop")).toEqual([]);
  });

  test("T-O9-74 no task actions, with the task open, waiting or done", async () => {
    const names = [
      "Mark done",
      "Close task",
      "Discard",
      "Bring back now",
      "Resume",
    ];
    const none = () => {
      for (const b of chatPane().querySelectorAll("button")) {
        expect(names).not.toContain(text(b));
      }
    };
    const s = await openO1({
      chats: [o9Info("c1"), o1Info({ openTask: true, lastSeq: 2 })],
      stored: { o1: drafted().slice(0, 2) },
    });
    none();
    await push(s, [
      ev("o1", 3, { type: "taskState", taskId: "to", state: "waiting" }),
    ]);
    none();
    next();
    await openO1();
    none();
  });

  test("T-O9-75 its notes are quiet lines without their model text", async () => {
    await openO1({
      stored: {
        o1: [
          noteEv("onboardingListing", "ZqListing-4d"),
          noteEv("onboardingLastCall", "ZqLast-4d"),
        ],
      },
    });
    for (const line of COPY.B3) {
      expect(rowTexts()).toContain(line);
    }
    expect(document.querySelectorAll(".row.quiet")).toHaveLength(2);
    expect(shownText()).not.toMatch(/Zq(Listing|Last)/);
  });

  test("T-O9-75 an onboardingLimit stop shows the daemon's own line, for either cause", async () => {
    for (const message of [COPY.B6, COPY.B6a]) {
      await openO1({
        stored: { o1: [{ type: "error", kind: RAW_KIND, message }] },
      });
      expect(rowTexts()).toEqual([message]);
      expect(shownText()).not.toContain(RAW_KIND);
      next();
    }
    const copy = Object.values(
      import.meta.glob<string>("../model/copy.ts", {
        query: "?raw",
        import: "default",
        eager: true,
      }),
    )[0];
    expect(copy).not.toContain("The setup run");
  });
});

describe("B4: the draft's row", () => {
  function row(): HTMLElement {
    return must(document.querySelector<HTMLElement>(".row.proposal"));
  }

  test("T-O9-76, 129 it counts what was drafted, in B-4a's order, singular at 1", async () => {
    const one: ProjectConfigProposal = {
      test: [{ name: "a", command: "a" }],
      constraint: [{ name: "b", command: "b" }],
      testFiles: ["c"],
      checkConfig: ["d"],
      criticalPaths: ["e"],
      install: null,
      copyIgnored: ["f"],
    };
    const two: ProjectConfigProposal = {
      test: [...one.test, { name: "a2", command: "a" }],
      constraint: [...one.constraint, { name: "b2", command: "b" }],
      testFiles: ["c", "c2"],
      checkConfig: ["d", "d2"],
      criticalPaths: ["e", "e2"],
      install: "i",
      copyIgnored: ["f", "f2"],
    };
    const cases: [ProjectConfigProposal, string][] = [
      [
        PROP,
        COPY.B4(
          "2 tests, 1 constraint, 2 test-file patterns, 1 check-config pattern, 1 critical path, an install command, 1 ignored-file pattern",
        ),
      ],
      [
        one,
        COPY.B4(
          "1 test, 1 constraint, 1 test-file pattern, 1 check-config pattern, 1 critical path, 1 ignored-file pattern",
        ),
      ],
      [
        two,
        COPY.B4(
          "2 tests, 2 constraints, 2 test-file patterns, 2 check-config patterns, 2 critical paths, an install command, 2 ignored-file patterns",
        ),
      ],
      [
        { ...PROP0, test: [{ name: "unit", command: "pnpm test" }] },
        COPY.B4("1 test"),
      ],
      [PROP0, COPY.B4b],
    ];
    for (const [proposal, line] of cases) {
      await openO1({ stored: { o1: [proposalEv(proposal)] } });
      expect(text(row().querySelector("p"))).toBe(line);
      expect(text(row().querySelector("button"))).toBe(COPY.B5);
      next();
    }
  });

  test("T-O9-76 it opens the form any number of times and sends only the reads", async () => {
    const s = await openO1({
      configure: (_fr, srv) => {
        srv.configs.p1 = { status: status("p1", "ok"), config: DEF };
      },
    });
    for (let i = 0; i < 2; i += 1) {
      s.fr.calls.length = 0;
      await click(button(row(), COPY.B5));
      expect(text(page().querySelector("h1"))).toBe(COPY.F1("alpha"));
      expect(
        page().querySelectorAll('.entry input[type="checkbox"]'),
      ).toHaveLength(9);
      expect(
        page().querySelectorAll('.entry input[type="checkbox"]:checked'),
      ).toHaveLength(0);
      expect(s.fr.calls.flatMap((c) => c.method ?? [])).toEqual([
        "projectConfig.get",
        "project.preferences",
      ]);
      expect(sent(s, "projectConfig.get")).toEqual([{ projectId: "p1" }]);
      await click(button(page(), COPY.F9[2]));
      expect(pages()).toHaveLength(0);
      expect(s.store.getSnapshot().openChatId).toBe("o1");
    }
  });
});

describe("H2: the held card in an onboarding chat", () => {
  test("T-O9-34 it sits above the line that stands for the composer", async () => {
    const s = await openO1();
    s.srv.configs.p1 = {
      status: status("p1", "changedOutside", { hash: HB }),
      config: DEF,
    };
    await push(s, [cfgStatus("p1", "changedOutside", { hash: HB })]);
    const line = must(chatPane().querySelector(".onboarding-bar"));
    expect(text(line)).toBe(COPY.B2("alpha"));
    expect(before(must(paneLine()), line)).toBe(true);
    expect(composerBox()).toBeNull();
  });
});

describe("E1: the project's name", () => {
  test("T-O9-124 shows escaped in the onboarding chat and on the form", async () => {
    const at = { folder: `C:\\work\\${HS_NAME}` };
    await openO1({
      chats: [
        o9Info("c1", { ...at, projectPath: at.folder }),
        o1Info({ ...at, projectPath: at.folder }),
      ],
    });
    const bar = must(chatPane().querySelector(".onboarding-bar"));
    expect(text(bar)).toBe(COPY.B2(HS_NAME_SHOWN));
    plainText(bar);
    await click(button(chatPane(), COPY.B5));
    const h1 = must(page().querySelector("h1"));
    expect(text(h1)).toBe(COPY.F1(HS_NAME_SHOWN));
    plainText(h1);
  });
});

describe("S13: Run onboarding again", () => {
  test("T-O9-32 it starts a run at the project's path and opens it", async () => {
    const s = await open9({
      chats: [
        o9Info("c1", { folder: "C:\\work\\alpha\\web" }),
        o9Info("c2", { folder: "C:\\work\\alpha\\api" }),
      ],
    });
    await openPage("alpha");
    expect(text(page())).toContain(COPY.S44);
    answersWith(s.fr, o1Info({ chatId: "o2", lastSeq: 0 }));
    await click(button(page(), COPY.S43));
    expect(sent(s, "onboarding.start")).toEqual([
      { folder: "C:\\work\\alpha" },
    ]);
    expect(pages()).toHaveLength(0);
    expect(s.store.getSnapshot().openChatId).toBe("o2");
  });

  test("T-O9-32 with no project path it sends the newest chat's folder", async () => {
    const chat = (id: "c1" | "c2", folder: string, day: string): ChatInfo => {
      const { projectPath, ...rest } = o9Info(id, {
        folder,
        createdAt: `2026-11-${day}T10:00:00Z`,
      });
      expect(projectPath).toBeDefined();
      return rest;
    };
    const s = await open9({
      chats: [
        chat("c1", "C:\\work\\older", "20"),
        chat("c2", "C:\\work\\newer", "25"),
      ],
      open: null,
    });
    await openPage("newer");
    await click(button(page(), COPY.S43));
    expect(sent(s, "onboarding.start")).toEqual([
      { folder: "C:\\work\\newer" },
    ]);
  });

  test("T-O9-32 each refusal shows its line, and it is off while disconnected or in flight", async () => {
    const s = await open9();
    await openPage("alpha");
    const again = () => button(page(), COPY.S43);
    for (const [reason, line] of START_ERRORS) {
      s.fr.on("onboarding.start", () => {
        throw rpcError(-32602, reason);
      });
      await click(again());
      expect(
        text(must(again().parentElement).querySelector(".field-error")),
      ).toBe(line);
    }
    const d = s.fr.hold("onboarding.start");
    await click(again());
    expect(again().disabled).toBe(true);
    d.reject(rpcError(-32602, "readOnly"));
    await settle();
    expect(again().disabled).toBe(false);
    await push(s, [conn("reconnecting")]);
    expect(again().disabled).toBe(true);
  });

  test("T-O9-32 an unsaved draft is still there after the run opens", async () => {
    const s = await open9();
    await openPage("alpha");
    await retries(7);
    answersWith(s.fr, o1Info({ chatId: "o2", lastSeq: 0 }));
    await click(button(page(), COPY.S43));
    expect(pages()).toHaveLength(0);
    await click(gear("alpha"));
    expect(field(COPY.S23).value).toBe("7");
    expect(text(page())).toContain(COPY.S35);
  });

  test("T-O9-32 opening a chat leaves the refusal's line behind", async () => {
    const s = await open9();
    await openPage("alpha");
    s.fr.on("onboarding.start", () => {
      throw rpcError(-32602, "onboardingRunning");
    });
    await click(button(page(), COPY.S43));
    await openChat(s, "c3");
    await openPage("alpha");
    expect(text(page())).not.toContain(COPY.S46);
  });
});
