// @vitest-environment jsdom
// The hidden alert text empties, and what never touches a chat's error (pol2-window-errors-tests.md T-POL2-04 in part, 06, 13 to 16).
import { beforeEach, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { MemoryProblem } from "../generated/MemoryProblem";
import {
  type SD,
  box,
  button,
  command,
  focusMayMove,
  hold,
  main,
  must,
  openD,
  openDP,
  openLearning,
  refuseP,
  tap,
  text,
  useD10bEnv,
  user,
  HOLD,
  NEW,
  acceptButton,
  seeAll,
  theDialog,
  wrong,
} from "./d10b-fixtures";
import { edit, ev, push, rpcError, type } from "./harness";
import {
  A1,
  HELD,
  P1,
  PROB,
  btn,
  failing,
  memory,
  openP,
  openUser,
  refuse,
  working,
  write,
} from "./m5-fixtures";
import {
  type SB,
  discard,
  openB,
  save as saveMemory,
  summary,
  toEdit,
  type as typeIn,
} from "./m5b-fixtures";
import {
  chatPane,
  chatRow,
  openPage,
  page,
  retries,
  save,
} from "./o9-fixtures";
import {
  ASSERT,
  type Id,
  LINE,
  MARK,
  POLITE,
  asked,
  begun,
  emptyBox,
  fourChats,
  hear,
  sending,
  usePol2Env,
} from "./pol2-fixtures";
import { answer, stateNote } from "./ui2-fixtures";

useD10bEnv();
usePol2Env();
beforeEach(() => {
  focusMayMove();
});

const LOAD_FAILED = "svapna couldn't read memory just now.";
const SAVE_FAILED =
  "svapna couldn't find this project. Open its settings again from the sidebar.";

const openAll = (
  o: Parameters<typeof openD>[0] & {
    patch?: Parameters<typeof fourChats>[0];
  } = {},
): Promise<SD> => {
  const { patch, ...rest } = o;
  return openD({ chats: fourChats(patch), open: "A", ...rest });
};

const go = (id: Id): Promise<void> => tap(chatRow(id));

let messages = 0;
// The events that end a run of the open chat A, with the words of its stop.
async function stop(
  s: SD,
  kind: Extract<ChatEvent, { type: "error" }>["kind"],
  message: string,
): Promise<void> {
  const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
  messages += 1;
  await push(s, [
    ev("A", at + 1, {
      type: "taskState",
      taskId: `t${String(messages)}`,
      state: "running",
    }),
    stateNote("A", "running", at + 1),
  ]);
  await push(s, [
    ev("A", at + 2, { type: "error", kind, message }),
    ev("A", at + 3, {
      type: "taskState",
      taskId: `t${String(messages)}`,
      state: "stopped",
      reason: kind,
    }),
    stateNote("A", "stopped", at + 3),
  ]);
}
const runs = async (s: SB): Promise<void> => {
  const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
  await push(s, [
    ev("A", at + 1, { type: "taskState", taskId: "t99", state: "running" }),
    stateNote("A", "running", at + 1),
  ]);
};

describe("T-POL2-04 the Dreams page covers the chat (WE0, WE4)", () => {
  test("the mark, and no line on the page", async () => {
    const s = await openAll();
    const a = await sending(s, "A", "aa");
    await openDP();
    await a.fail();
    expect(LINE()).toBeNull();
    expect(document.querySelector("main")?.textContent).not.toContain(
      "A broke",
    );
    expect(MARK("A")).toBe("not sent");
    await go("A");
    expect(LINE()).toBe("A broke");
    expect(MARK("A")).toBeNull();
    asked(s, { "chat.send": 1 });
  });
});

describe("T-POL2-06 what never touches it (WE2)", () => {
  const STEPS: [string, (s: SD) => Promise<void>, object][] = [
    [
      "/remember that works",
      async () => {
        await command("/remember Use tabs.");
        expect(box().value).toBe("");
      },
      { "pending.add": 1 },
    ],
    [
      "/remember that is refused",
      async (s) => {
        failing(s, "pending.add", refuseP("listFull"));
        await command("/remember Use tabs.");
        expect(box().value).toBe("/remember Use tabs.");
      },
      { "pending.add": 1 },
    ],
    [
      "/dream now",
      async () => {
        await command("/dream now");
        await go("A");
        expect(box().value).toBe("");
      },
      { "dream.now": 1 },
    ],
    [
      "your own stop",
      async (s) => {
        await stop(s, "userStopped", "You stopped this answer.");
      },
      {},
    ],
  ];

  test.each(STEPS)("%s, without an error before", async (_, does, did) => {
    const s = await openAll();
    await does(s);
    expect(LINE()).toBeNull();
    await go("B");
    expect(MARK("A")).not.toBe("not sent");
    asked(s, did);
  });

  test.each(STEPS.slice(0, 3))(
    "%s, with an error of a change of mode showing",
    async (_, does, did) => {
      const s = await openAll();
      await (await begun(s, "A", "mode")).fail();
      expect(LINE()).toBe("A broke");
      await does(s);
      expect(LINE()).toBe("A broke");
      asked(s, { "chat.setMode": 1, ...did });
    },
  );

  test("your own stop of a run, with the error of a queued message showing", async () => {
    const s = await openAll({ patch: { A: { state: "running" } } });
    await (await sending(s, "A", "aa", "queue")).fail();
    const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
    await push(s, [
      ev("A", at + 1, {
        type: "error",
        kind: "userStopped",
        message: "You stopped this answer.",
      }),
      ev("A", at + 2, {
        type: "taskState",
        taskId: "t1",
        state: "stopped",
        reason: "userStopped",
      }),
      stateNote("A", "stopped", at + 20),
    ]);
    expect(LINE()).toBe("A broke");
    asked(s, { "chat.queue": 1 });
  });

  test("a refused /remember has its own line beside the error, and goes by itself", async () => {
    const s = await openAll();
    await (await begun(s, "A", "mode")).fail();
    failing(s, "pending.add", refuseP("listFull"));
    await command("/remember Use tabs.");
    const both = (): string[] =>
      Array.from(document.querySelectorAll(".composer > *"))
        .map((el) => text(el))
        .filter((t) => t !== "");
    const during = both();
    expect(during).toContain("A broke");
    const refusal = ASSERT();
    expect(refusal).not.toBe("");
    expect(during.join(" ")).toContain(refusal);
    await user(emptyBox);
    expect(both().join(" ")).not.toContain(refusal);
    asked(s, { "chat.setMode": 1, "pending.add": 1 });
  });
});

const THREE: MemoryProblem[] = [
  PROB("tooLong", { id: A1, scope: P1, field: "summary", actual: 9, limit: 7 }),
  PROB("empty", { id: A1, scope: P1, field: "title" }),
  PROB("empty", { id: A1, scope: P1, field: "openWhen" }),
];

// One problem of each source: how it comes, its words, and each way it ends.
interface Source {
  name: string;
  open?: () => Promise<SB>;
  begin: (s: SB) => Promise<void>;
  words: string;
  ends: [string, (s: SB) => Promise<void>][];
}
// The window with M5's own memories, whose form can be refused.
const openForms = (): Promise<SB> => openB({ chats: fourChats(), open: "A" });
const memoryFails = async (s: SB): Promise<void> => {
  failing(s, "memory.graph", refuse("busy"));
  await openP();
};
const formRefused = async (s: SB): Promise<void> => {
  await openP();
  await toEdit(A1);
  await typeIn(summary(), "Typed summary.");
  s.fr.on("memory.edit", () => {
    throw refuse("checkFailed", { problems: THREE, more: 0 });
  });
  await tap(saveMemory());
};
const settingsRefused = async (s: SB): Promise<void> => {
  await user(() => openPage("beta").then(() => undefined));
  await retries(3);
  s.fr.on("projectConfig.set", () => {
    throw rpcError(-32602, "unknownProject");
  });
  await tap(save());
};
const SOURCES: Source[] = [
  {
    name: "the Memory page",
    begin: memoryFails,
    words: LOAD_FAILED,
    ends: [
      [
        "Try again works",
        async (s) => {
          working(s, "memory.graph");
          await tap(btn("Try again"));
        },
      ],
      ["the page is left", () => tap(btn("Back"))],
      ["a chat is opened", () => go("B")],
    ],
  },
  {
    name: "a list of 3 problems in the memory form",
    open: openForms,
    begin: formRefused,
    words: "3 problems",
    ends: [
      [
        "saved",
        async (s) => {
          working(s, "memory.edit");
          await typeIn(summary(), "Shorter.");
          await tap(saveMemory());
        },
      ],
      ["Discard", () => tap(discard())],
      ["Back", () => tap(btn("Back"))],
      ["a chat is opened", () => go("B")],
    ],
  },
  {
    name: "a settings form",
    begin: settingsRefused,
    words: SAVE_FAILED,
    ends: [
      [
        "saved",
        async (s) => {
          s.fr.on("projectConfig.set", () => ({ hash: "b".repeat(64) }));
          await tap(save());
          expect(text(page())).toContain("Saved.");
        },
      ],
      [
        "Discard, and the page is left",
        async () => {
          await tap(button("Discard changes"));
          await go("A");
        },
      ],
    ],
  },
  {
    name: "the message box",
    begin: async (s) => {
      await (await sending(s, "A", "aa")).fail();
    },
    words: "A broke",
    ends: [
      ["the box is emptied", () => user(emptyBox)],
      [
        "the next send works",
        async (s) => {
          await (await sending(s, "A", null)).works();
        },
      ],
      ["the chat runs", runs],
    ],
  },
  {
    name: "a chat that isn't open",
    begin: async (s) => {
      const b = await sending(s, "B", "bb");
      await go("A");
      await b.fail();
    },
    words: "Add search: not sent. B broke",
    ends: [
      [
        "it runs",
        (s) => push(s, [stateNote("B", "running", 17)]).then(() => undefined),
      ],
      [
        "it is opened and its box emptied",
        async () => {
          await go("B");
          await user(emptyBox);
        },
      ],
    ],
  },
];

describe("T-POL2-13 it empties when its problem is gone (LR1, LR4)", () => {
  const cases = SOURCES.flatMap((source) =>
    source.ends.map(([how, end]) => [source.name, how, source, end] as const),
  );
  test.each(cases)("%s: %s", async (_, _how, source, end) => {
    const s = await (source.open ?? openAll)();
    const heard = hear();
    expect(ASSERT()).toBe("");
    await source.begin(s);
    expect(ASSERT()).toBe(source.words);
    await push(s, [stateNote("D", "running", 17)]);
    expect(ASSERT()).toBe(source.words);
    await end(s);
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual([source.words]);
  });
});

describe("T-POL2-14 two problems at once (LR1, LR4)", () => {
  // The message box's problem of A, and the Memory page's.
  const boxFails = async (s: SD, words = "A broke"): Promise<void> => {
    await (await sending(s, "A", "aa", "send", words)).fail();
  };
  const memoryWorks = async (s: SD): Promise<void> => {
    working(s, "memory.graph");
    await tap(btn("Try again"));
  };
  const aRuns = (s: SD): Promise<void> =>
    push(s, [stateNote("A", "running", 30)]).then(() => undefined);

  test("message box, then Memory page: the first ends first", async () => {
    const s = await openAll();
    const heard = hear();
    await boxFails(s);
    await memoryFails(s);
    expect(ASSERT()).toBe(LOAD_FAILED);
    await aRuns(s);
    expect(ASSERT()).toBe(LOAD_FAILED);
    await memoryWorks(s);
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual(["A broke", LOAD_FAILED]);
  });

  test("message box, then Memory page: the second ends first", async () => {
    const s = await openAll();
    const heard = hear();
    await boxFails(s);
    await memoryFails(s);
    await memoryWorks(s);
    expect(ASSERT()).toBe("");
    await go("A");
    expect(LINE()).toBe("A broke");
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual(["A broke", LOAD_FAILED]);
  });

  test("a settings form, then a chat that isn't open", async () => {
    const s = await openAll();
    const a = await sending(s, "A", "aa");
    const heard = hear();
    await settingsRefused(s);
    await a.fail();
    const away = "Fix login: not sent. A broke";
    expect(ASSERT()).toBe(away);
    await tap(button("Discard changes"));
    expect(ASSERT()).toBe(away);
    await aRuns(s);
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual([SAVE_FAILED, away]);
  });

  test("a stop, then the message box", async () => {
    const s = await openAll();
    const heard = hear();
    await stop(s, "transient", "Gemini had a problem.");
    await boxFails(s);
    expect(ASSERT()).toBe("A broke");
    await user(emptyBox);
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual(["Gemini had a problem.", "A broke"]);
  });

  test("the message box, then a stop", async () => {
    const s = await openAll({ patch: { A: { state: "running" } } });
    const heard = hear();
    await (await sending(s, "A", "aa", "queue")).fail();
    const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
    await push(s, [
      ev("A", at + 1, {
        type: "error",
        kind: "transient",
        message: "Gemini had a problem.",
      }),
      stateNote("A", "stopped", at + 20),
    ]);
    expect(ASSERT()).toBe("Gemini had a problem.");
    await user(emptyBox);
    expect(LINE()).toBeNull();
    expect(ASSERT()).toBe("Gemini had a problem.");
    expect(heard.assertive()).toEqual(["A broke", "Gemini had a problem."]);
  });

  test("the first changes its text while the second is held: said once", async () => {
    const s = await openAll();
    const heard = hear();
    const mode = await begun(s, "A", "mode", "no such mode");
    await (await sending(s, "A", "aa")).fail();
    await memoryFails(s);
    await mode.fail();
    expect(ASSERT()).toBe("Fix login: no such mode");
    expect(heard.assertive()).toEqual([
      "A broke",
      LOAD_FAILED,
      "Fix login: no such mode",
    ]);
  });

  test("equal words from two chats: the end of the first leaves the second's", async () => {
    const s = await openAll();
    await (await sending(s, "A", "aa", "send", "same words")).fail();
    await (await sending(s, "B", "bb", "send", "same words")).fail();
    expect(ASSERT()).toBe("same words");
    await aRuns(s);
    expect(ASSERT()).toBe("same words");
    await push(s, [stateNote("B", "running", 30)]);
    expect(ASSERT()).toBe("");
  });
});

describe("T-POL2-15 a stop, and one-time messages (LR2, LR3)", () => {
  const STOPS = [
    ["you", "userStopped", "You stopped this answer."],
    ["a provider error", "transient", "Gemini had a problem."],
    [
      "the daemon's restart",
      "interruptedByRestart",
      "svapna was restarted while answering.",
    ],
  ] as const;
  const ENDS: [string, (s: SD) => Promise<void>][] = [
    ["the chat runs again", runs],
    ["another chat is opened", () => go("B")],
    ["a page is opened", () => openUser()],
  ];
  const rowsOf = STOPS.flatMap(([by, kind, words]) =>
    ENDS.map(([how, end]) => [by, how, kind, words, end] as const),
  );

  test.each(rowsOf)(
    "a stop by %s, until %s",
    async (_, _how, kind, words, end) => {
      const s = await openAll();
      const heard = hear();
      await stop(s, kind, words);
      expect(ASSERT()).toBe(words);
      await push(s, [stateNote("D", "running", 17)]);
      expect(ASSERT()).toBe(words);
      await end(s);
      expect(ASSERT()).toBe("");
      await go("A");
      expect(ASSERT()).toBe("");
      expect(heard.assertive()).toEqual([words]);
    },
  );

  test("a changed mode under a stop leaves its text", async () => {
    const s = await openAll();
    await stop(s, "transient", "Gemini had a problem.");
    const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
    await push(s, [
      ev("A", at + 1, { type: "modeChanged", mode: "acceptEdits" }),
    ]);
    expect(ASSERT()).toBe("Gemini had a problem.");
  });

  test("something noted under a stop leaves its text", async () => {
    const s = await openAll();
    await stop(s, "transient", "Gemini had a problem.");
    await command("/remember Use tabs.");
    expect(text(chatPane())).toContain("Noted:");
    expect(ASSERT()).toBe("Gemini had a problem.");
  });

  const checkProblems = async (s: SD): Promise<void> => {
    const h = hold(s, "memory.checkOutside");
    await openUser();
    await h.release();
  };
  const held = () =>
    openAll({
      memory: HELD,
      answer: {
        "memory.checkOutside": () => ({
          problems: [PROB("notCanonical"), PROB("notCanonical")],
          more: 0,
        }),
      },
    });

  test("a message of the Memory page goes when the page is left", async () => {
    const s = await held();
    const heard = hear();
    await checkProblems(s);
    expect(ASSERT()).toBe("2 problems");
    await tap(btn("Back"));
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual(["2 problems"]);
  });

  test("a message of the Memory page goes when its next one comes", async () => {
    const s = await openForms();
    await formRefused(s);
    expect(ASSERT()).toBe("3 problems");
    s.fr.on("memory.edit", () => {
      throw refuse("checkFailed", { problems: THREE.slice(0, 2), more: 0 });
    });
    await tap(saveMemory());
    expect(ASSERT()).toBe("2 problems");
    working(s, "memory.edit");
    await tap(saveMemory());
    expect(POLITE()).not.toBe("");
    expect(ASSERT()).toBe("");
  });

  const acceptFails = async (s: SD): Promise<void> => {
    await openLearning(HOLD);
    await seeAll();
    failing(s, "dream.accept", refuseP("changed"));
    await tap(acceptButton());
  };

  test.each<[string, () => Promise<void>]>([
    ["a chat", () => go("A")],
    ["the page before", () => tap(btn("Back", main()))],
  ])(
    "a message of a dream page goes when the page is left for %s",
    async (_, leave) => {
      const s = await openAll();
      await acceptFails(s);
      expect(ASSERT()).not.toBe("");
      await leave();
      expect(ASSERT()).toBe("");
    },
  );

  test("a message of a dream page goes when its next one comes", async () => {
    const s = await openAll();
    await acceptFails(s);
    const first = ASSERT();
    expect(first).not.toBe("");
    await openLearning(NEW);
    failing(s, "dream.reject", refuseP("unknownLearning"));
    await tap(wrong());
    await tap(button("It's wrong", theDialog()));
    expect(ASSERT()).not.toBe(first);
  });

  test("a refused /remember goes with its line", async () => {
    const s = await openAll();
    failing(s, "pending.add", refuseP("tooLong"));
    const heard = hear();
    await command("/remember x");
    const words = ASSERT();
    expect(words).not.toBe("");
    expect(text(chatPane())).toContain(words);
    await user(() => {
      type(box(), "!");
    });
    expect(text(chatPane())).toContain(words);
    expect(ASSERT()).toBe(words);
    await user(() => {
      edit(box(), "", "deleteContentBackward", [0, box().value.length]);
    });
    expect(text(chatPane())).not.toContain(words);
    expect(ASSERT()).toBe("");
    expect(heard.assertive()).toEqual([words]);
  });
});

describe("T-POL2-16 the calm region is as before (LR5)", () => {
  test("its texts and their order, while problems come and go", async () => {
    const s = await openAll();
    const heard = hear();
    await (await sending(s, "A", "aa")).fail();
    const at = s.store.getSnapshot().views.A?.lastSeq ?? 0;
    await push(s, [
      ev("A", at + 1, { type: "taskState", taskId: "t1", state: "running" }),
      stateNote("A", "running", at + 1),
    ]);
    expect(ASSERT()).toBe("");
    expect(POLITE()).toBe("Working…");
    await push(s, [
      ...answer("m1", "An answer.").map((e, i) => ev("A", at + 2 + i, e)),
      ev("A", at + 6, { type: "taskState", taskId: "t1", state: "waiting" }),
      stateNote("A", "idle", at + 6),
    ]);
    await (await begun(s, "A", "mode")).fail();
    await tap(button("Copy", chatPane()));
    await user(async () => {
      await (await begun(s, "A", "mode")).works();
    });
    expect(ASSERT()).toBe("");
    expect(POLITE()).toBe("Copied");
    await openP();
    const filter = memory().querySelector('[data-focus="memory-filter"]');
    await user(() => write(must(filter), "zzzz"));
    await tap(btn("Back"));
    expect(heard.polite()).toEqual([
      "Working…",
      "Finished.",
      "Copied",
      "6 memories",
      "0 memories",
    ]);
  });
});
