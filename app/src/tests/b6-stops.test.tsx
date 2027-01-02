// @vitest-environment jsdom
// A chat stopped by a daily limit: its words, its one button, where that leads, and a check that couldn't run for it (usage-and-limits-tests.md T-USE-21, 28, 29, 30, 33, 35), written by the test agent.
import { act, fireEvent, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { PromptStop } from "../generated/PromptStop";
import type { ProviderId } from "../generated/ProviderId";
import type { StopReason } from "../generated/StopReason";
import { c } from "./claude5-copy";
import {
  BOTH,
  type Opts,
  be,
  button,
  buttons,
  changed,
  click,
  drop,
  failure,
  focused,
  hasButton,
  infoOf,
  isOff,
  must,
  pick,
  reconnect,
  reload,
  rowsShown,
  stopText,
  stopped,
  tell,
  text,
  way,
  ways,
} from "./claude5-fixtures";
import {
  CHANGE,
  GO_ON,
  MODEL_OF,
  type Meter,
  NAME,
  NO_RECORDS,
  NO_TABLE,
  SOLVED,
  SOLVED_UNREAD,
  TC,
  TD,
  TF,
  TM,
  TN,
  USAGE,
  type Use,
  callsOut,
  change,
  field,
  fill,
  held,
  limitStop,
  openPage,
  otherOf,
  section,
  sent,
  spent,
  stuck,
  unread,
  usagePage,
  use,
  useUsageEnv,
} from "./b6-fixtures";
import {
  composer,
  disconnected,
  note,
  openChat,
  push,
  queueChanged,
  rpcError,
  settle,
  useComponentEnv,
} from "./harness";

useComponentEnv();
useUsageEnv();

const MENU: Record<ProviderId, string> = {
  gemini: c("menu.gemini"),
  claude: c("menu.sonnet"),
};
const tries = () => document.querySelectorAll("[data-try-again]").length;
const stopRow = (): HTMLElement =>
  must([...document.querySelectorAll<HTMLElement>(".row.stop")].at(-1));
const isMuted = () => stopRow().classList.contains("is-solved");

const mustChange = (words: string): void => {
  expect([ways(), tries()]).toEqual([[CHANGE], 0]);
  expect(stopText()).toEqual([words]);
  expect(isMuted()).toBe(false);
};
const canGoOn = (words: string): void => {
  expect([ways(), tries()]).toEqual([[GO_ON], 0]);
  expect(stopText()).toContain(words);
  expect(isMuted()).toBe(true);
};
const resumes = (s: Use) => s.fr.requests("chat.resume");

const damaged = (p: ProviderId) => (m: Meter) => {
  m.limit(p, { damaged: ["calls"] });
};
const restart = async (s: Use, does: (m: Meter) => void): Promise<void> => {
  await drop(s);
  does(s.m);
  await reconnect(s);
  await change(s);
};

describe("T-USE-29 which button, and when (R3)", () => {
  describe.each(BOTH)("%s", (p) => {
    const q = otherOf(p);
    const out = callsOut(p);

    test("no room, a new day, a limit raised, set to today's use, lowered and taken out", async () => {
      const s = await stuck(p, out, spent(p));
      mustChange(TC(p));
      const row: [(m: Meter) => void, boolean][] = [
        [
          (m) => {
            m.limit(p, { calls: 501 });
          },
          true,
        ],
        [
          (m) => {
            m.limit(p, { calls: 500 });
          },
          false,
        ],
        [
          (m) => {
            m.limit(p, {});
          },
          true,
        ],
        [
          (m) => {
            m.limit(p, { calls: 300 });
          },
          false,
        ],
        [
          (m) => {
            m.midnight();
          },
          true,
        ],
      ];
      for (const [does, hasRoom] of row) {
        await change(s, does);
        if (hasRoom) {
          canGoOn(SOLVED(p));
        } else {
          mustChange(TC(p));
        }
      }
      expect(resumes(s)).toEqual([]);
    });

    test("the other provider's model: with room the chat goes on, and the line names the one that stopped it", async () => {
      const s = await stuck(p, out, (m) => {
        spent(p)(m);
        m.of[q] = held();
      });
      await pick(MENU[q]);
      canGoOn(SOLVED(p));
      await pick(MENU[p]);
      expect(ways()).toEqual([CHANGE]);
      expect(resumes(s)).toEqual([]);
    });

    test("without room there either: the button leads to that other provider", async () => {
      await stuck(p, out, (m) => {
        spent(p)(m);
        spent(q, 40)(m);
      });
      await pick(MENU[q]);
      expect(ways()).toEqual([CHANGE]);
      await click(way(CHANGE));
      expect(focused()).toBe(field(q, "calls"));
    });

    test("a limit that can't be read, and one that is set again", async () => {
      const s = await stuck(p, unread(p), damaged(p));
      mustChange(TD(p));
      await change(s, (m) => {
        m.save([{ provider: p, unit: "calls", value: 900 }]);
      });
      canGoOn(SOLVED_UNREAD(p));
      await change(s, damaged(p));
      mustChange(TD(p));
      await change(s, (m) => {
        m.save([{ provider: p, unit: "calls", value: null }]);
      });
      canGoOn(SOLVED_UNREAD(p));
    });

    test("a meter that can be read again", async () => {
      const s = await stuck(p, unread(p, TM(p)), (m) => {
        m.limit(p, { calls: 500 });
        m.lose(p);
      });
      mustChange(TM(p));
      await change(s, (m) => {
        m.use(p, 3);
      });
      canGoOn(SOLVED_UNREAD(p));
      expect(resumes(s)).toEqual([]);
    });

    test.each([
      ["daily_limits isn't a table", "limitsNotATable", TN],
      ["config.toml can't be read", "unreadable", TF],
    ] as const)(
      "%s: no model helps, and only a new start does",
      async (_, config, words) => {
        const s = await stuck(p, unread(p, words), (m) => {
          m.config = config;
        });
        mustChange(words);
        for (const name of [MENU[q], c("menu.opus")]) {
          await pick(name);
          expect(ways()).toEqual([CHANGE]);
        }
        await pick(MENU[p]);
        await change(s);
        mustChange(words);
        await restart(s, (m) => {
          m.config = "ok";
        });
        canGoOn(SOLVED_UNREAD(p));
        expect(resumes(s)).toEqual([]);
      },
    );

    test("the last place goes to another chat, which then sends nothing", async () => {
      const s = await stuck(p, out, (m) => {
        m.use(p, 499);
        m.limit(p, { calls: 500 });
      });
      canGoOn(SOLVED(p));
      await change(s, (m) => {
        m.of[p].used = { calls: 500, tokens: 0 };
      });
      mustChange(TC(p));
      await change(s, (m) => {
        m.of[p].used = { calls: 499, tokens: 0 };
      });
      canGoOn(SOLVED(p));
    });

    test.each([
      ["tokens", "tokens", 2_000_000, SOLVED(p, "2,000,000", "tokens")],
      ["one call", "calls", 1, SOLVED(p, "1", "call")],
      ["one token", "tokens", 1, SOLVED(p, "1", "token")],
    ] as const)(
      "the words when it is solved: %s",
      async (_, unit, amount, words) => {
        await stuck(
          p,
          limitStop({ provider: p, unit, amount }),
          () => undefined,
        );
        canGoOn(words);
      },
    );

    test("the daemon starts again: the same", async () => {
      const s = await stuck(p, out, spent(p));
      await restart(s, () => undefined);
      mustChange(TC(p));
      await restart(s, (m) => {
        m.midnight();
      });
      canGoOn(SOLVED(p));
    });
  });

  test("a new window shows it from what is stored", async () => {
    const events = callsOut("gemini");
    const s = await stuck("gemini", events, spent("gemini"));
    const START: ChatEvent[] = [
      {
        type: "userMessage",
        messageId: "u1",
        spans: [{ text: "Fix it", origin: "typed" }],
      },
      { type: "taskState", taskId: "t1", state: "running" },
    ];
    const again = await reload(s, [...START, ...events]);
    await push(again, [note("usage.totals", s.m.totals())]);
    mustChange(TC("gemini"));
  });

  test("none while the task runs or once it is over, and none on an older one", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"));
    await tell(s, [
      { type: "resumed", taskId: "t1" },
      { type: "taskState", taskId: "t1", state: "running" },
    ]);
    await be(s, "running");
    expect(ways()).toEqual([]);
    await tell(s, callsOut("gemini", 300));
    await be(s, "stopped");
    expect(ways()).toEqual([CHANGE]);
    expect(
      [...document.querySelectorAll(".row.stop")].map(
        (row) => row.querySelectorAll("button").length,
      ),
    ).toEqual([0, 1]);
    await tell(s, [
      {
        type: "taskFinished",
        taskId: "t1",
        by: "user",
        closedAs: "abandoned",
        filesChanged: 0,
        checks: "noneRan",
        flags: [],
      },
    ]);
    await be(s, "idle");
    expect(ways()).toEqual([]);
  });

  const LINE: Record<StopReason, boolean> = {
    dailyLimit: true,
    limitUnreadable: true,
    quotaExhausted: false,
    rateLimited: false,
    requestTooLarge: false,
    modelNotFound: false,
    blocked: false,
    invalidRequest: false,
    transient: false,
    userStopped: false,
    contextLimit: false,
    layer1RetriesExhausted: false,
    repeatedToolFailure: false,
    interruptedByRestart: false,
    commitFailed: false,
    onboardingLimit: false,
    declined: false,
    authFailed: false,
  };
  test.each(Object.entries(LINE) as [StopReason, boolean][])(
    "%s offers it: %s",
    async (reason, has) => {
      const events =
        reason === "dailyLimit"
          ? callsOut("gemini")
          : reason === "limitUnreadable"
            ? unread("gemini")
            : stopped(reason);
      await stuck("gemini", events, spent("gemini"));
      expect(ways().includes(CHANGE)).toBe(has);
    },
  );

  test("the model of a provider that stopped nothing keeps its own way on", async () => {
    await stuck(
      "gemini",
      [...callsOut("gemini"), changed(MODEL_OF.claude, MODEL_OF.gemini)],
      spent("gemini"),
      {
        model: MODEL_OF.claude,
      },
    );
    canGoOn(SOLVED("gemini"));
  });
});

describe("T-USE-29 where Change daily limit puts the focus (R3)", () => {
  type At = (p: ProviderId) => Element;
  const para = (p: ProviderId, words: string): Element =>
    must(
      [...section(p).querySelectorAll("p")].find((one) => text(one) === words),
      words,
    );
  const ROWS: [string, (p: ProviderId) => (m: Meter) => void, At][] = [
    ["calls ran out", (p) => spent(p), (p) => field(p, "calls")],
    [
      "tokens ran out",
      (p) => (m) => {
        m.use(p, 10, 2_000);
        m.limit(p, { calls: 500, tokens: 2_000 });
      },
      (p) => field(p, "tokens"),
    ],
    [
      "both ran out",
      (p) => (m) => {
        m.use(p, 10, 2_000);
        m.limit(p, { calls: 10, tokens: 2_000 });
      },
      (p) => field(p, "calls"),
    ],
    [
      "both are damaged",
      (p) => (m) => {
        m.limit(p, { damaged: ["tokens", "calls"] });
      },
      (p) => field(p, "calls"),
    ],
    [
      "the tokens are damaged, the calls are fine",
      (p) => (m) => {
        m.limit(p, { calls: 500, damaged: ["tokens"] });
      },
      (p) => field(p, "tokens"),
    ],
    [
      "daily_limits isn't a table",
      () => (m) => {
        m.config = "limitsNotATable";
      },
      (p) => para(p, NO_TABLE),
    ],
    [
      "config.toml can't be read",
      () => (m) => {
        m.config = "unreadable";
      },
      (p) => para(p, TF),
    ],
    [
      "the meter can't be read",
      (p) => (m) => {
        m.limit(p, { calls: 500 });
        m.lose(p);
      },
      (p) => para(p, NO_RECORDS),
    ],
  ];

  test.each(ROWS)("%s", async (_, given, at) => {
    for (const p of BOTH) {
      document.body.innerHTML = "";
      const s = await stuck(p, callsOut(p), (m) => {
        m.of[otherOf(p)] = held();
        given(p)(m);
      });
      await click(way(CHANGE));
      expect(focused()).toBe(at(p));
      expect(sent(s)).toEqual([]);
      expect(resumes(s)).toEqual([]);
    }
  });

  test("the meter can't be read any more since the page was last open", async () => {
    const s = await stuck("gemini", unread("gemini", TM("gemini")), (m) => {
      m.limit("gemini", { calls: 500 });
    });
    await openPage();
    await click(button("Back", usagePage()));
    await change(s, (m) => {
      m.lose("gemini");
    });
    await click(way(CHANGE));
    expect(focused()).toBe(para("gemini", NO_RECORDS));
  });

  test("Back leads to the chat again, with the focus on the button", async () => {
    await stuck("gemini", callsOut("gemini"), spent("gemini"));
    await click(way(CHANGE));
    await click(button("Back", usagePage()));
    expect(USAGE()).toBeNull();
    await waitFor(() => {
      expect(focused()).toBe(way(CHANGE));
    });
  });

  test("a limit raised there: the chat can go on, and doesn't by itself", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"));
    await click(way(CHANGE));
    await fill("gemini", "calls", "900");
    await click(button("Save limits", usagePage()));
    await click(button("Back", usagePage()));
    canGoOn(SOLVED("gemini"));
    await waitFor(() => {
      expect([way(GO_ON), composer()]).toContain(focused());
    });
    expect(resumes(s)).toEqual([]);
  });
});

describe("T-USE-30 Continue, pressed (R3, pol1 TB2, TB4 to TB7)", () => {
  const ready = (o: Opts = {}) =>
    stuck("gemini", callsOut("gemini"), () => undefined, o);
  const press = (times = 1): void => {
    act(() => {
      way(GO_ON).focus();
      for (let i = 0; i < times; i += 1) {
        way(GO_ON).click();
      }
    });
  };
  const runs: ChatEvent[] = [
    { type: "resumed", taskId: "t1" },
    { type: "taskState", taskId: "t1", state: "running" },
  ];

  test.each([1, 2, 8])("%i presses at once: one request", async (times) => {
    const s = await ready();
    const answer = s.fr.hold("chat.resume");
    press(times);
    await settle();
    expect(resumes(s)).toEqual([{ chatId: "c1" }]);
    expect(isOff(way(GO_ON))).toBe(true);
    expect(focused()).toBe(way(GO_ON));
    answer.resolve({ taskId: "t1" });
    await settle();
    await tell(s, runs);
    await be(s, "running");
    expect(ways()).toEqual([]);
    expect(focused()).toBe(composer());
    expect(resumes(s)).toHaveLength(1);
  });

  test("off until the chat runs, also after the daemon's answer", async () => {
    const s = await ready();
    press();
    await settle();
    expect(isOff(way(GO_ON))).toBe(true);
    press();
    await settle();
    expect(resumes(s)).toHaveLength(1);
  });

  test("Enter in the empty message box sends nothing", async () => {
    for (const given of [spent("gemini"), () => undefined]) {
      document.body.innerHTML = "";
      const s = await stuck("gemini", callsOut("gemini"), given);
      act(() => {
        composer().focus();
      });
      fireEvent.keyDown(composer(), { key: "Enter" });
      await settle();
      expect(resumes(s)).toEqual([]);
      expect(s.fr.requests("chat.send")).toEqual([]);
    }
  });

  test("offline: off, nothing goes out then or on the reconnect; Change daily limit still opens the page", async () => {
    const s = await ready();
    await drop(s);
    expect(isOff(way(GO_ON))).toBe(true);
    press();
    await reconnect(s);
    expect(resumes(s)).toEqual([]);
    expect(isOff(way(GO_ON))).toBe(false);
    await change(s, spent("gemini"));
    await drop(s);
    await click(way(CHANGE));
    expect(USAGE()).not.toBeNull();
  });

  test("it drops during the press: on again after the reconnect, and nothing is sent twice", async () => {
    const s = await ready();
    const answer = s.fr.hold("chat.resume");
    press();
    await drop(s);
    answer.reject(disconnected());
    await settle();
    expect(isOff(way(GO_ON))).toBe(true);
    await reconnect(s);
    expect(isOff(way(GO_ON))).toBe(false);
    expect(resumes(s)).toHaveLength(1);
  });

  test("refused: the chat's line says so, and the button is on again with the focus", async () => {
    const s = await ready();
    const answer = s.fr.hold("chat.resume");
    press();
    answer.reject(rpcError(-32603));
    await settle();
    expect(failure()).not.toBeNull();
    expect(isOff(way(GO_ON))).toBe(false);
    expect(focused()).toBe(way(GO_ON));
  });

  test("notResumable, as when another window was first: no error", async () => {
    const s = await ready();
    const answer = s.fr.hold("chat.resume");
    press();
    answer.reject(rpcError(-32602, "notResumable"));
    await settle();
    expect(failure()).toBeNull();
  });

  test("a press, then another chat: the focus isn't pulled away", async () => {
    const s = await ready({ others: [infoOf("c2")] });
    const answer = s.fr.hold("chat.resume");
    press();
    await openChat(s, "c2");
    const on = must(document.querySelector<HTMLElement>("nav.sidebar button"));
    act(() => {
      on.focus();
    });
    answer.resolve({ taskId: "t1" });
    await settle();
    expect(focused()).toBe(on);
  });

  test.each([CHANGE, GO_ON])(
    "Tab in the message box reaches %s",
    async (name) => {
      await stuck(
        "gemini",
        callsOut("gemini"),
        name === CHANGE ? spent("gemini") : () => undefined,
      );
      act(() => {
        composer().focus();
      });
      fireEvent.keyDown(composer(), { key: "Tab" });
      await settle();
      expect(focused()).toBe(way(name));
    },
  );

  test.each([CHANGE, GO_ON])(
    "the task is closed elsewhere with the focus on %s: the message box gets it",
    async (name) => {
      const s = await stuck(
        "gemini",
        callsOut("gemini"),
        name === CHANGE ? spent("gemini") : () => undefined,
      );
      act(() => {
        way(name).focus();
      });
      await tell(s, [
        { type: "taskDiscarded", taskId: "t1", filesDiscarded: 1, flags: [] },
      ]);
      await be(s, "idle");
      expect(ways()).toEqual([]);
      expect(focused()).toBe(composer());
    },
  );

  test("Change daily limit becomes Continue under the focus: the focus stays on the stop's button", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"));
    act(() => {
      way(CHANGE).focus();
    });
    await change(s, (m) => {
      m.midnight();
    });
    expect([way(GO_ON), composer()]).toContain(focused());
  });

  test("neither is the primary button", async () => {
    const s = await stuck("gemini", callsOut("gemini"), spent("gemini"));
    expect(way(CHANGE).classList.contains("primary")).toBe(false);
    await change(s, (m) => {
      m.midnight();
    });
    expect(way(GO_ON).classList.contains("primary")).toBe(false);
  });
});

test("T-USE-28 queued messages come back into the message box (R1, C13)", async () => {
  const s = await use(spent("gemini"), { info: { state: "running" } });
  const queued = (["B", "C"] as const).map((words) => ({
    queueId: `q-${words}`,
    spans: [{ text: `message ${words}`, origin: "typed" as const }],
  }));
  s.fr.on("chat.unqueue", (p) => ({
    spans: must(queued.find((one) => one.queueId === p.queueId)).spans,
  }));
  await push(s, [queueChanged("c1", queued, [])]);
  await tell(s, [
    { type: "taskState", taskId: "t1", state: "running" },
    ...callsOut("gemini"),
  ]);
  await push(s, [queueChanged("c1", [], queued)]);
  await be(s, "stopped");
  expect(ways()).toEqual([CHANGE]);
  expect(composer().value).toMatch(/message B[\s\S]*message C/);
  expect(s.fr.requests("chat.send")).toEqual([]);
});

describe("T-USE-33 the card of a check that couldn't run (R6)", () => {
  const card = async (stop: PromptStop): Promise<string> => {
    document.body.innerHTML = "";
    await use(() => undefined, {
      info: { state: "running", mode: "auto", pendingAsk: true },
      events: [
        { type: "taskState", taskId: "t1", state: "running" },
        {
          type: "toolCall",
          messageId: "m1",
          partIndex: 0,
          callId: "k1",
          name: "run_shell",
          args: { command: "echo one" },
        },
        {
          type: "permissionAsked",
          askId: "a1",
          callId: "k1",
          tool: "run_shell",
          summary: "echo one",
          reasons: ["defaultAsk"],
          alwaysAllow: null,
          offers: ["allowOnce", "deny"],
          stop,
        },
      ],
    });
    return text(document.querySelector("[data-ask-live]"));
  };

  test.each(BOTH)("%s's limit, whole", async (p) => {
    for (const [cause, why] of [
      ["dailyLimit", `your limit for ${NAME[p]} is used up for today`],
      ["limitUnreadable", `svapna can't read your daily limit for ${NAME[p]}`],
    ] as const) {
      expect(
        await card({ kind: "judgeUnavailable", cause, limit: p }),
      ).toContain(
        `The judge couldn't run (${why}), so svapna asks, as it would in Ask mode.`,
      );
    }
  });
});

describe("T-USE-35 a setup run (R8)", () => {
  const RUN = (p: ProviderId, what: string) =>
    `You've reached your limit of ${what} for today. Run the setup again once the count has started over, or change the limit.`.replace(
      "<P>",
      NAME[p],
    );
  const setup = (
    p: ProviderId,
    events: ChatEvent[],
    given: (m: Meter) => void,
  ) => stuck(p, events, given, { info: { kind: "onboarding" } });

  test.each(BOTH)(
    "%s: its own words, Change daily limit, and never Continue",
    async (p) => {
      const words = RUN(p, "2 <P> calls");
      const s = await setup(
        p,
        limitStop({ provider: p, unit: "calls", amount: 2 }, words),
        spent(p, 2),
      );
      const look = () => {
        expect(stopText()).toEqual([words]);
        expect(ways()).toEqual([CHANGE]);
        expect(buttons().filter((b) => text(b) === GO_ON)).toEqual([]);
        expect(tries()).toBe(0);
        expect(rowsShown().join()).not.toContain("Finished steps are kept");
      };
      look();
      await change(s, (m) => {
        m.midnight();
      });
      look();
      await click(way(CHANGE));
      expect(focused()).toBe(field(p, "calls"));
      expect(resumes(s)).toEqual([]);
    },
  );

  test("a limit that can't be read", async () => {
    await setup("gemini", unread("gemini"), damaged("gemini"));
    expect(stopText()).toEqual([TD("gemini")]);
    expect(ways()).toEqual([CHANGE]);
    expect(hasButton(GO_ON)).toBe(false);
  });
});
