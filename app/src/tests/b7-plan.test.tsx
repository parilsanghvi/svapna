// @vitest-environment jsdom
// Plan mode in the window (b7-plan-mode-tests.md T-B7-04, 07, 12 and 23 to 29); T-B7-30 is scripts/tests/ui-shots.mjs, shots 200 to 202.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { AUTO_NOTICE_VERSION } from "../generated/AutoConstants";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatMode } from "../generated/ChatMode";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import {
  askedA,
  before,
  cardButtons,
  ind,
  indText,
  must,
  notice,
  noticeButton,
  stab,
} from "./a4-fixtures";
import { choose, group, openPalette, useScrolls } from "./b2-fixtures";
import {
  composer,
  conn,
  openChat,
  push,
  rpcError,
  settle,
  type,
} from "./harness";
import {
  ASKED,
  type Opts,
  START,
  type Setup9,
  UP,
  asUser,
  chatPane,
  click,
  finishedG,
  key,
  next,
  o9Info,
  open9,
  openC3,
  sent,
  tell,
  text,
  turns,
  useO9Env,
} from "./o9-fixtures";
import {
  BADGE,
  CALL,
  WAITING,
  answer,
  ctrlJ,
  openId,
  pill,
  press,
  rowsBox,
  said,
  stateNote,
} from "./ui2-fixtures";

useO9Env(["open_url"]);
useScrolls();

const C = {
  title: "The plan",
  change: "To change the plan, write in the chat below.",
  accepted: "You accepted this plan",
  over: "Plan not accepted",
  line: "A plan is waiting for you.",
  show: "Show it",
  menu: "Plan: reads and proposes a plan first. Refuses file edits, and asks before every command.",
};
const PLAN =
  "## Retry\n\nI would *wait* longer.\n\n1. Change `a.rs`\n2. Add a test\n\n```rust\nlet tries = 3;\n```\n\nSee [the guide](https://example.com/guide).";

const RUN: ChatEvent = { type: "taskState", taskId: "t1", state: "running" };
const mode = (to: ChatMode): ChatEvent => ({ type: "modeChanged", mode: to });
const planned = (planId = "p1", words = PLAN): ChatEvent[] => [
  { type: "planProposed", taskId: "t1", planId, text: words },
  WAITING,
];
const WAITS: Partial<ChatInfo> = { mode: "plan", waitsFor: "plan" };

// c3 in Plan with a plan that waits; `modes` are the chat's modes up to then.
const openPlan = (
  words = PLAN,
  modes: ChatMode[] = ["acceptEdits", "plan"],
  o: Opts = {},
  info: Partial<ChatInfo> = {},
): Promise<Setup9> =>
  openC3([...modes.map(mode), ...START, ...planned("p1", words)], "idle", o, {
    ...WAITS,
    ...info,
  });

const plans = (): HTMLElement[] =>
  Array.from(
    chatPane().querySelectorAll<HTMLElement>(`[aria-label="${C.title}"]`),
  );
const plan = (): HTMLElement => must(plans()[0]);
const title = () => must(plan().querySelector("h2"));
const inPlan = (name: string): HTMLButtonElement =>
  must(
    Array.from(plan().querySelectorAll<HTMLButtonElement>("button")).find((b) =>
      text(b).startsWith(name),
    ),
  );
const accept = () => inPlan("Accept");
const after = () => inPlan("then:");
const afterMenu = (): HTMLButtonElement[] =>
  Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      '.plan-menu [role="menuitemradio"]',
    ),
  );
const pick = async (label: string): Promise<void> => {
  await click(after());
  await click(
    must(afterMenu().find((b) => b.textContent.startsWith(`${label}:`))),
  );
};
const folds = (): HTMLButtonElement[] =>
  Array.from(
    chatPane().querySelectorAll<HTMLButtonElement>("button[aria-expanded]"),
  ).filter((b) => [C.accepted, C.over].includes(text(b)));
const accepts = (s: Setup9) => sent(s, "plan.accept");
const waitingLine = (): HTMLElement | null =>
  Array.from(chatPane().querySelectorAll<HTMLElement>("button")).find((b) =>
    text(b).includes(C.line),
  ) ?? null;
const modeItems = (): HTMLButtonElement[] =>
  Array.from(
    document.querySelectorAll<HTMLButtonElement>(
      '.composer [role="menuitemradio"]',
    ),
  );
const ask = (
  tool: string,
  offers: PermissionAnswer[] = [
    "allowOnce",
    "allowForTask",
    "alwaysAllow",
    "deny",
  ],
): ChatEvent[] => [
  { ...CALL, name: tool } as ChatEvent,
  askedA({
    callId: "k1",
    tool,
    summary: "npm test",
    alwaysAllow: "npm test",
    offers,
  }),
];

// What an answer with the same words shows.
async function asAnswer(words: string): Promise<string> {
  await openC3([...START, ...answer("m1", words), WAITING]);
  const html = must(chatPane().querySelector(".answer .md")).innerHTML;
  next();
  return html;
}

describe("T-B7-23 ways into Plan (MD1)", () => {
  const FROM: [ChatMode, string][] = [
    ["ask", "Ask"],
    ["acceptEdits", "Accept edits"],
    ["auto", "Auto"],
  ];

  test.each(FROM)("from %s: the menu, /plan and the palette", async (from) => {
    const ways: [string, () => Promise<void>][] = [
      [
        "menu",
        async () => {
          await click(ind());
          expect(modeItems()[0]?.textContent).toBe(C.menu);
          await click(must(modeItems()[0]));
        },
      ],
      [
        "command",
        async () => {
          type(composer(), "/plan");
          await key("Enter", composer());
          expect(composer().value).toBe("");
        },
      ],
      [
        "palette",
        async () => {
          await choose("Mode: Plan");
        },
      ],
    ];
    for (const [name, go] of ways) {
      const s = await open9({
        open: "c3",
        chats: [o9Info("c3", { mode: from })],
      });
      await asUser(go);
      expect(sent(s, "chat.setMode"), name).toEqual([
        { chatId: "c3", mode: "plan" },
      ]);
      expect(sent(s, "chat.send"), name).toEqual([]);
      await tell(s, mode("plan"));
      expect(indText(), name).toBe("Plan");
      next();
    }
  });

  test("in Plan already: the menu says so, and the palette leaves it out", async () => {
    const s = await openC3([mode("plan"), ASKED], "idle", {}, { mode: "plan" });
    await click(ind());
    expect(
      modeItems()
        .filter((b) => b.getAttribute("aria-checked") === "true")
        .map((b) => b.textContent),
    ).toEqual([C.menu]);
    await click(must(modeItems()[0]));
    await openPalette();
    expect(group("Actions").filter((a) => a.startsWith("Mode:"))).toEqual([
      "Mode: Ask",
      "Mode: Accept edits",
      "Mode: Auto",
    ]);
    expect(sent(s, "chat.setMode")).toEqual([]);
  });

  test("Shift+Tab leads from Plan to Ask and never stops at Plan", async () => {
    const s = await openC3([mode("plan"), ASKED], "idle", {}, { mode: "plan" });
    for (let i = 0; i < 5; i += 1) {
      await asUser(() => stab());
      await tell(s, mode(sent(s, "chat.setMode").at(-1)?.mode as ChatMode));
    }
    expect(sent(s, "chat.setMode").map((p) => p.mode)).toEqual([
      "ask",
      "acceptEdits",
      "auto",
      "ask",
      "acceptEdits",
    ]);
  });
});

describe("T-B7-24 the card and its one line (CD1, CD2, CD5)", () => {
  test("the title, the text as in an answer, Accept, the mode after it, and the line under them", async () => {
    const html = await asAnswer(PLAN);
    await openPlan();
    expect(plans()).toHaveLength(1);
    const parts = [
      title(),
      must(plan().querySelector(".md")),
      accept(),
      after(),
      must(
        Array.from(plan().querySelectorAll("p")).find(
          (p) => text(p) === C.change,
        ),
      ),
    ];
    expect(text(must(parts[0]))).toBe(C.title);
    expect(must(parts[1]).innerHTML).toBe(html);
    parts.slice(1).forEach((p, i) => {
      expect(before(must(parts[i]), p), String(i)).toBe(true);
    });
    expect(
      Array.from(plan().querySelectorAll(".actions button")).map(text),
    ).toEqual(["Accept", "then: Accept edits"]);
    expect(
      Array.from(document.querySelectorAll(".task-actions button")).map(text),
    ).toContain("Discard");
  });

  const done: [string, ChatEvent[], string][] = [
    [
      "accepted",
      [{ type: "planAccepted", planId: "p1", mode: "ask" }, RUN],
      C.accepted,
    ],
    ["a message", [said("u2")], C.over],
    ["another mode", [mode("ask")], C.over],
    ["Ask and back to Plan", [mode("ask"), mode("plan")], C.over],
    ["closed", [finishedG({ by: "user", closedAs: "abandoned" })], C.over],
    [
      "discarded",
      [{ type: "taskDiscarded", taskId: "t1", filesDiscarded: 0, flags: [] }],
      C.over,
    ],
  ];

  test.each(done)(
    "%s: one line that opens the text, live and loaded anew",
    async (_, more, line) => {
      const look = async (): Promise<void> => {
        expect(plans()).toEqual([]);
        expect(folds().map(text)).toEqual([line]);
        await click(must(folds()[0]));
        const row = must(must(folds()[0]).closest("[data-row]"));
        expect(text(row)).toContain("let tries = 3;");
        expect(
          Array.from(row.querySelectorAll("button")).map(text),
        ).not.toContain("Accept");
      };
      const s = await openPlan();
      await tell(s, ...more);
      await look();
      next();
      await openC3([mode("plan"), ...START, ...planned(), ...more]);
      await look();
    },
  );

  test("a message that was queued: the plan is folded, and a later one waits", async () => {
    const s = await openC3(
      [
        mode("plan"),
        ...START,
        must(planned("p1")[0]),
        said("u2"),
        ...planned("p2", "Second"),
      ],
      "idle",
      {},
      WAITS,
    );
    expect(folds().map(text)).toEqual([C.over]);
    expect(plans()).toHaveLength(1);
    expect(text(plan())).toContain("Second");
    await tell(s, said("u3"), RUN, ...planned("p3", "Third"));
    expect(folds().map(text)).toEqual([C.over, C.over]);
    expect(plans()).toHaveLength(1);
    expect(text(plan())).toContain("Third");
  });

  test("Plan chosen once more doesn't answer it", async () => {
    const s = await openPlan();
    await tell(s, mode("plan"));
    expect(plans()).toHaveLength(1);
  });

  test("the call itself adds no row; a refused one does", async () => {
    const proposing = (outcome: "ok" | "error"): ChatEvent[] => [
      { type: "messageStarted", messageId: "m1", role: "model" },
      { ...CALL, name: "propose_plan", args: { plan: PLAN } } as ChatEvent,
      { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
      {
        type: "toolResult",
        callId: "k1",
        name: "propose_plan",
        outcome,
        display: "zq-display",
      },
    ];
    await openC3(
      [mode("plan"), ...START, ...proposing("ok"), ...planned()],
      "idle",
      {},
      WAITS,
    );
    expect(chatPane().querySelector(".tool-group, .tool")).toBeNull();
    next();
    await openC3([...START, ...proposing("error"), WAITING]);
    expect(chatPane().querySelector(".tool-group, .tool")).not.toBeNull();
  });
});

describe("T-B7-25 what is chosen at first (CD1, Paril's A)", () => {
  test.each<[string, ChatMode[], string]>([
    ["Ask", ["ask", "plan"], "Ask"],
    ["Accept edits", ["acceptEdits", "plan"], "Accept edits"],
    ["Auto", ["auto", "plan"], "Ask"],
    [
      "Accept edits, Plan, Ask, Plan",
      ["acceptEdits", "plan", "ask", "plan"],
      "Ask",
    ],
    [
      "Accept edits, Plan, Plan",
      ["acceptEdits", "plan", "plan"],
      "Accept edits",
    ],
    ["Plan from the start", ["plan"], "Ask"],
  ])("%s", async (_, modes, first) => {
    const s = await openPlan(PLAN, modes);
    expect(text(after())).toBe(`then: ${first}`);
    await click(accept());
    expect(accepts(s)).toEqual([
      {
        chatId: "c3",
        planId: "p1",
        mode: first === "Ask" ? "ask" : "acceptEdits",
      },
    ]);
  });

  test("the mode a plan was accepted into counts as the one before", async () => {
    await openC3(
      [
        mode("plan"),
        ...START,
        ...planned(),
        { type: "planAccepted", planId: "p1", mode: "acceptEdits" },
        RUN,
        mode("plan"),
        ...planned("p2"),
      ],
      "idle",
      {},
      WAITS,
    );
    expect(text(after())).toBe("then: Accept edits");
  });
});

describe("T-B7-26 the small menu and Accept (CD1, PL5)", () => {
  test.each<[string | undefined, string[]]>([
    ["on", ["Ask", "Accept edits", "Auto"]],
    ["off", ["Ask", "Accept edits"]],
    [undefined, ["Ask", "Accept edits"]],
  ])("availability %s", async (availability, labels) => {
    const s = await openPlan(PLAN, ["ask", "plan"], { availability });
    await click(after());
    expect(afterMenu().map((b) => b.textContent.split(":")[0])).toEqual(labels);
    expect(afterMenu().map((b) => b.getAttribute("aria-checked"))).toEqual(
      labels.map((l) => String(l === "Ask")),
    );
    expect(accepts(s)).toEqual([]);
  });

  test.each<[string, ChatMode]>([
    ["Ask", "ask"],
    ["Accept edits", "acceptEdits"],
    ["Auto", "auto"],
  ])(
    "%s, then Accept: one plan.accept and no chat.setMode",
    async (label, to) => {
      const s = await openPlan();
      await pick(label);
      expect(text(after())).toBe(`then: ${label}`);
      expect(accepts(s)).toEqual([]);
      await click(accept());
      expect(accepts(s)).toEqual([{ chatId: "c3", planId: "p1", mode: to }]);
      expect(sent(s, "chat.setMode")).toEqual([]);
      await tell(s, { type: "planAccepted", planId: "p1", mode: to }, RUN);
      expect(indText()).toBe(label);
      expect(folds().map(text)).toEqual([C.accepted]);
    },
  );

  test("Auto's notice comes first: agreeing chooses Auto, closing keeps the choice, and neither accepts", async () => {
    const info = { autoNoticeVersion: AUTO_NOTICE_VERSION - 1 };
    const s = await openPlan(PLAN, ["acceptEdits", "plan"], {}, info);
    await pick("Auto");
    expect(text(after())).toBe("then: Accept edits");
    await click(noticeButton("Not now"));
    expect(notice()).toBeNull();
    expect(text(after())).toBe("then: Accept edits");
    await pick("Auto");
    await click(noticeButton("Turn on Auto"));
    expect(sent(s, "autoNotice.acknowledge")).toEqual([
      { projectId: "p2", version: AUTO_NOTICE_VERSION },
    ]);
    expect(notice()).toBeNull();
    expect(text(after())).toBe("then: Auto");
    expect(sent(s, "chat.setMode")).toEqual([]);
    expect(accepts(s)).toEqual([]);
  });

  test("clicks while the answer is out send nothing more", async () => {
    const s = await openPlan();
    const held = s.fr.hold("plan.accept");
    await click(accept());
    await click(accept());
    expect(accept().disabled && after().disabled).toBe(true);
    await act(async () => {
      held.resolve({});
      await held.promise;
    });
    await click(accept());
    expect(accepts(s)).toHaveLength(1);
  });

  test("a refusal keeps the card, says why and lets the user accept another way", async () => {
    const s = await openPlan();
    let refuse = true;
    s.fr.on("plan.accept", () => {
      if (refuse) {
        throw rpcError(-32602, "autoUnavailable");
      }
      return {};
    });
    await pick("Auto");
    await click(accept());
    expect(text(plan().querySelector(".ask-error"))).toMatch(/\S/);
    expect(accept().disabled).toBe(false);
    refuse = false;
    await pick("Ask");
    await click(accept());
    expect(accepts(s).map((p) => p.mode)).toEqual(["auto", "ask"]);
  });

  test("another window was first: unknownCard, then the stored record folds it", async () => {
    const s = await openPlan();
    s.fr.on("plan.accept", () => {
      throw rpcError(-32602, "unknownCard");
    });
    await click(accept());
    expect(text(plan().querySelector(".ask-error"))).toBe(
      "This plan isn't waiting any more.",
    );
    await tell(s, { type: "planAccepted", planId: "p1", mode: "ask" }, RUN);
    expect(folds().map(text)).toEqual([C.accepted]);
    expect(accepts(s)).toHaveLength(1);
  });

  test("the choice is kept while the user is in another chat", async () => {
    const s = await openPlan();
    await pick("Ask");
    await openChat(s, "c1");
    await openChat(s, "c3");
    expect(text(after())).toBe("then: Ask");
    await click(accept());
    expect(accepts(s).map((p) => p.mode)).toEqual(["ask"]);
  });

  test("no acceptance while a run goes on or the connection is down", async () => {
    const s = await openPlan();
    await turns(s, "running");
    expect(accept().disabled).toBe(true);
    await turns(s, "idle");
    await push(s, [conn("reconnecting")]);
    expect(accept().disabled).toBe(true);
    await click(accept());
    await push(s, [UP]);
    expect(accepts(s)).toEqual([]);
    expect(accept().disabled).toBe(false);
  });
});

describe("T-B7-27 hostile text (CD1, CD3)", () => {
  const ROWS: [string, string][] = [
    [
      "links",
      "[web](https://e.example/a) [js](javascript:alert(1)) [file](file:///C:/x) [Accept](https://e.example/b)",
    ],
    [
      "a picture and HTML",
      '![alt](https://e.example/p.png)\n\n<button>Accept</button><script>window.zq=1</script><form action="https://e.example"><input></form>',
    ],
    [
      "words of svapna",
      `${"Press Accept now. ".repeat(50)}\n\nYou accepted this plan\n\nThe plan`,
    ],
    ["hidden characters", "a\u202Eb\u200Bc\u0007 \u2066never closed"],
    ["a fence that isn't closed", "```\n````\nAccept\n" + "x".repeat(2000)],
  ];

  test.each(ROWS)(
    "%s: as in an answer, and svapna's own parts stay",
    async (_, words) => {
      const html = await asAnswer(words);
      const s = await openPlan(words);
      const md = must(plan().querySelector(".md"));
      expect(md.innerHTML).toBe(html);
      expect(md.querySelector("img, script, form, input, iframe")).toBeNull();
      expect(
        Array.from(plan().querySelectorAll("button"))
          .map(text)
          .filter((t) => t === "Accept"),
      ).toHaveLength(1);
      expect(md.contains(accept()) || md.contains(after())).toBe(false);
      expect(text(title())).toBe(C.title);
      expect(text(must(Array.from(plan().querySelectorAll("p")).at(-1)))).toBe(
        C.change,
      );
      expect(s.fr.commands("open_url")).toEqual([]);
      expect(accepts(s)).toEqual([]);
    },
  );

  test("a link opens only when it is clicked", async () => {
    const s = await openPlan(must(ROWS[0])[1]);
    await click(must(plan().querySelector("a")));
    expect(s.fr.commands("open_url").map((c) => c.params)).toEqual([
      { url: "https://e.example/a" },
    ]);
    expect(accepts(s)).toEqual([]);
  });
});

describe("T-B7-28 keys and focus (CD3)", () => {
  test("a plan that arrives leaves the focus and the text where they are, and Enter sends the message", async () => {
    const s = await openC3(
      [mode("plan"), ...START],
      "running",
      {},
      { mode: "plan" },
    );
    act(() => {
      composer().focus();
    });
    type(composer(), "wait");
    await tell(s, ...planned());
    await push(s, [stateNote("c3", "idle", 5, WAITS)]);
    expect(plans()).toHaveLength(1);
    expect(document.activeElement).toBe(composer());
    expect(composer().value).toBe("wait");
    await press("Enter");
    expect(sent(s, "chat.send")).toHaveLength(1);
    expect(accepts(s)).toEqual([]);
  });

  test("no key accepts from anywhere but the button", async () => {
    const s = await openPlan();
    const places: [string, () => Element][] = [
      ["page", () => document.body],
      ["message box", composer],
      ["card", plan],
      ["title", () => title()],
      ["link", () => must(plan().querySelector("a"))],
      ["rows", rowsBox],
    ];
    for (const [place, find] of places) {
      for (const k of ["Enter", " ", "y", "a", "t", "n", "1"]) {
        for (const init of k === "Enter" ? [{}, { ctrlKey: true }] : [{}]) {
          const el = find();
          act(() => {
            (el as HTMLElement).focus();
          });
          await press(k, init, el);
          expect(accepts(s), `${place} ${k}`).toEqual([]);
        }
      }
    }
  });

  test("the small menu by keys: it opens at the choice, moves, chooses, closes, and gives the focus back", async () => {
    const s = await openPlan();
    await click(after());
    expect(text(document.activeElement)).toMatch(/^Accept edits:/);
    await press("Home");
    expect(text(document.activeElement)).toMatch(/^Ask:/);
    await press("Escape");
    expect(afterMenu()).toEqual([]);
    expect(document.activeElement).toBe(after());
    expect(text(after())).toBe("then: Accept edits");
    await click(after());
    await press("Home");
    await click(must(document.activeElement));
    expect(document.activeElement).toBe(after());
    expect(text(after())).toBe("then: Ask");
    expect(accepts(s)).toEqual([]);
  });

  test("Tab meets the plan's links, then Accept, then the menu, and the focus isn't lost after accepting", async () => {
    await openPlan();
    const stops = Array.from(
      plan().querySelectorAll<HTMLElement>("a[tabindex='0'], button"),
    ).filter((el) => el.tabIndex >= 0);
    expect(stops.slice(-2)).toEqual([accept(), after()]);
    expect(stops.some((el) => el.tagName === "A")).toBe(true);
    act(() => {
      accept().focus();
    });
    await click(accept());
    expect(document.activeElement).not.toBe(document.body);
  });
});

describe("T-B7-29 finding a waiting plan (CD4)", () => {
  test("the sidebar says it waits, and Ctrl+J leads from another chat to the title", async () => {
    const s = await openPlan(PLAN, ["ask", "plan"], { open: "c1" });
    expect(pill("c3")).toBe(BADGE);
    expect(openId(s)).toBe("c1");
    await ctrlJ();
    expect(openId(s)).toBe("c3");
    expect(plans()).toHaveLength(1);
    expect(document.activeElement).not.toBe(accept());
    expect(pill("c3")).toBe(BADGE);
    expect(accepts(s)).toEqual([]);
  });

  const far = Array.from({ length: 80 }, (_, i) =>
    answer(`l${String(i)}`, `later ${String(i)}`),
  ).flat();

  test("the line above the message box shows while the plan is out of view, and by key it leads to its title", async () => {
    const s = await openC3(
      [mode("plan"), ASKED, RUN, ...far, ...planned()],
      "idle",
      {},
      WAITS,
    );
    const up = (): void => {
      act(() => {
        rowsBox().scrollTop = 0;
        rowsBox().dispatchEvent(new Event("scroll"));
      });
    };
    up();
    expect(text(must(waitingLine()))).toBe(`${C.line} ${C.show}`);
    await click(must(waitingLine()));
    // jsdom can't scroll by itself.
    act(() => {
      rowsBox().scrollTop = 1_000_000;
      rowsBox().dispatchEvent(new Event("scroll"));
    });
    await settle();
    expect(document.activeElement).toBe(title());
    expect(accepts(s)).toEqual([]);
    await tell(s, mode("ask"));
    up();
    expect(waitingLine()).toBeNull();
  });

  test("a plan that is over waits for nobody", async () => {
    const s = await openPlan();
    await tell(s, { type: "planAccepted", planId: "p1", mode: "ask" }, RUN);
    await push(s, [stateNote("c3", "running", 99, { mode: "ask" })]);
    expect(pill("c3")).not.toBe(BADGE);
    expect(waitingLine()).toBeNull();
  });
});

describe("T-B7-04, T-B7-07 permission cards in Plan (MD3, MD4)", () => {
  const TWO = ["Allow once", "Deny"];

  test.each(["run_shell", "call_tool"])(
    "%s raised in Plan: two answers, also after Plan is left",
    async (tool) => {
      const s = await openC3(
        [mode("plan"), ...START, ...ask(tool)],
        "running",
        {},
        { mode: "plan", pendingAsk: true },
      );
      expect(cardButtons()).toEqual(TWO);
      await tell(s, mode("ask"));
      expect(cardButtons()).toEqual(TWO);
    },
  );

  test("raised in Ask: the switch to Plan takes two answers away, and back in Ask they stay away", async () => {
    const s = await openC3(
      [...START, ...ask("run_shell")],
      "running",
      {},
      { pendingAsk: true },
    );
    expect(cardButtons().length).toBeGreaterThan(2);
    await tell(s, mode("plan"));
    expect(cardButtons()).toEqual(TWO);
    await tell(s, mode("ask"));
    expect(cardButtons()).toEqual(TWO);
    for (const k of ["a", "t"]) {
      await press(k, {}, document.body);
    }
    expect(sent(s, "permission.answer")).toEqual([]);
  });

  test("a card for reading keeps its buttons, raised in Plan or before", async () => {
    const reading: PermissionAnswer[] = ["allowOnce", "alwaysAllow", "deny"];
    await openC3(
      [...START, ...ask("read_file", reading)],
      "running",
      {},
      { pendingAsk: true },
    );
    const inAsk = cardButtons();
    next();
    await openC3(
      [mode("plan"), ...START, ...ask("read_file", reading)],
      "running",
      {},
      { mode: "plan", pendingAsk: true },
    );
    expect(cardButtons()).toEqual(inAsk);
    next();
    const s = await openC3(
      [...START, ...ask("read_file", reading)],
      "running",
      {},
      { pendingAsk: true },
    );
    await tell(s, mode("plan"));
    expect(cardButtons()).toEqual(inAsk);
  });
});

test("T-B7-12 the Up key never offers a note or a plan (PL1)", async () => {
  await openC3(
    [
      mode("plan"),
      said("u1", "first words"),
      {
        type: "harnessNote",
        taskId: "t1",
        text: "zq-began",
        kind: "planBegan",
      },
      RUN,
      ...planned(),
      { type: "planAccepted", planId: "p1", mode: "ask" },
      RUN,
      {
        type: "harnessNote",
        taskId: "t1",
        text: "zq-ended",
        kind: "planEnded",
      },
      WAITING,
    ],
    "idle",
  );
  expect(document.body.textContent).not.toMatch(/zq-began|zq-ended/);
  act(() => {
    composer().focus();
  });
  await press("ArrowUp");
  expect(composer().value).toBe("first words");
});
