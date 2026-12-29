// @vitest-environment jsdom
// UI-2 TL and TM: a running tool's label, times and dates (ui2-stage1-daemon-tests.md U2-49, U2-51, U2-60, U2-62 to U2-64, U2-95); U2-61 is a browser check.
import { act } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import { must } from "./a4-fixtures";
import { appTimerCount, openFolds, push, queueChanged } from "./harness";
import {
  HS,
  HS_SHOWN,
  START,
  type Setup9,
  chatPane,
  chatRow,
  click,
  finishedG,
  next,
  plainText,
  tell,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  ASK,
  COPY2,
  type Timed,
  answer,
  nothingAnswered,
  openAt,
  rowsBox,
  said,
  setPc,
  tellAt,
  usePc,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePc();

type Call = Extract<ChatEvent, { type: "toolCall" }>;
type Result = Extract<ChatEvent, { type: "toolResult" }>;

function call(id: string, o: Partial<Call> = {}): ChatEvent {
  return {
    type: "toolCall",
    messageId: "m1",
    partIndex: 1,
    callId: id,
    name: "edit_file",
    args: { path: "src/model.rs" },
    ...o,
  };
}

function result(id: string, o: Partial<Result> = {}): ChatEvent {
  return {
    type: "toolResult",
    callId: id,
    name: "edit_file",
    outcome: "ok",
    display: `edited ${id}`,
    ...o,
  };
}

const bare = (...events: ChatEvent[]): Timed[] => events.map((e) => [e]);
const toolLines = () =>
  Array.from(document.querySelectorAll(".row.tool")).map((el) =>
    text(el.querySelector(".fold")),
  );
const times = (words: string) => text(chatPane()).split(words).length - 1;

describe("U2-51 the running line (TL1, TL2)", () => {
  test("each label shows as it came, once, also below a fold", async () => {
    for (const [name, , verb] of COPY2.TL1) {
      const label = `${must(verb)}a.ts…`;
      await openAt(
        bare(
          ...START,
          call("k0"),
          result("k0"),
          call("k1", { name: must(name), label }),
        ),
        "running",
      );
      expect(toolLines()).toEqual([label]);
      expect(times(label)).toBe(1);
      expect(document.querySelectorAll(".tool-group")).toHaveLength(1);
      next();
    }
  });

  test("the label wins over the arguments", async () => {
    await openAt(
      bare(...START, call("k1", { label: "Reading other.ts…" })),
      "running",
    );
    expect(toolLines()).toEqual(["Reading other.ts…"]);
  });

  test("a call from before has today's words and names no file", async () => {
    for (const [name, words] of [
      ["edit_file", "Editing a file…"],
      ["write_file", "Writing a file…"],
      ["read_file", "Reading a file…"],
      ["list", "Listing a folder…"],
      ["search", "Searching…"],
      ["run_shell", "Running a command…"],
      ["finish_task", "Finishing the task…"],
      ["zq_tool", "Using a tool…"],
    ] as const) {
      await openAt(
        bare(
          ...START,
          call("k1", { name, args: { path: "zq.ts", command: "zq go" } }),
        ),
        "running",
      );
      expect(toolLines()).toEqual([words]);
      expect(text(chatPane())).not.toContain("zq");
      next();
    }
  });

  test("the result replaces it, whatever came of the call, live and by replay", async () => {
    for (const outcome of ["ok", "error", "notRun"] as Result["outcome"][]) {
      const label = "Editing ZqLabel…";
      const first = [...START, call("k1", { label })];
      const end = result("k1", { outcome, display: `ZqDone ${outcome}` });
      const s = await openAt(bare(...first), "running");
      expect(toolLines()).toEqual([label]);
      await tell(s, end);
      await openFolds();
      expect(toolLines()).toEqual([`ZqDone ${outcome}`]);
      expect(text(chatPane())).not.toContain("ZqLabel");
      next();
      await openAt(bare(...first, end), "running");
      await openFolds();
      expect(toolLines()).toEqual([`ZqDone ${outcome}`]);
      expect(text(chatPane())).not.toContain("ZqLabel");
      next();
    }
  });

  test("a permission card for the call is as before", async () => {
    const card = async (label?: string) => {
      const o = { name: "run_shell", args: { command: "npm test" } };
      await openAt(
        bare(
          ...START,
          call("k1", label === undefined ? o : { ...o, label }),
          ASK,
        ),
        "running",
        {},
        { pendingAsk: true },
      );
      const drawn = must(document.querySelector("[data-ask-live]")).innerHTML;
      next();
      return drawn;
    };
    expect(await card("Running npm test…")).toBe(await card());
  });
});

test("U2-49 a hostile label shows escaped, with no link (TL2)", async () => {
  const s = await openAt(
    bare(...START, call("k1", { label: `Running ${HS} http://x…` })),
    "running",
  );
  expect(toolLines()).toEqual([`Running ${HS_SHOWN} http://x…`]);
  const row = must(document.querySelector(".row.tool"));
  plainText(row);
  await click(must(row.querySelector(".fold")));
  expect(s.fr.commands("open_url")).toEqual([]);
  nothingAnswered(s);
});

// "2026-12-23 14:05" on a PC in India, as the store writes it.
function ist(local: string): string {
  const at = new Date(`${local.replace(" ", "T")}:00+05:30`);
  return at.toISOString().replace(".000Z", "Z");
}

const AT = "2026-12-23T08:35:00Z";
const LATER = "2026-12-23T08:55:00Z";

const timeIn = (row: Element) =>
  Array.from(row.querySelectorAll("time")).map((el) => ({
    text: text(el),
    title: text({ textContent: el.title } as Element),
    hover: el.classList.contains("on-hover"),
  }));

describe("U2-60 where times show (TM2)", () => {
  const EVERY: Timed[] = [
    [said("u1"), AT],
    [must(START[1]), AT],
    [must(answer("m1", "An answer.")[0]), AT],
    [must(answer("m1", "An answer.")[1])],
    [must(answer("m1", "An answer.")[2]), LATER],
    [call("k1"), AT],
    [must(answer("m1", "")[3]), LATER],
    [result("k1"), LATER],
    [finishedG(), AT],
    [said("u2"), LATER],
    [{ type: "taskDiscarded", taskId: "t2", filesDiscarded: 4, flags: [] }, AT],
  ];
  const rows: [string, () => Element, boolean][] = [
    ["a message", () => must(document.querySelector(".row.user")), false],
    [
      "a divider",
      () => must(document.querySelectorAll(".task-divider")[0]),
      false,
    ],
    [
      "discarded changes",
      () => must(document.querySelectorAll(".task-divider")[1]),
      false,
    ],
    ["an answer", () => must(document.querySelector(".answer")), true],
    ["a tool line", () => must(document.querySelector(".row.tool")), true],
  ];

  test("each row has the time it was sent, began or ended, and the whole moment in its tooltip", async () => {
    const s = await openAt(EVERY);
    await openFolds();
    for (const [name, row, hover] of rows) {
      const shown = timeIn(row());
      expect(shown, name).toHaveLength(1);
      expect(shown[0]?.text, name).toBe("14:05");
      expect(shown[0]?.hover, name).toBe(hover);
      for (const part of ["23", "December", "2026", "14:05"]) {
        expect(shown[0]?.title, name).toContain(part);
      }
    }
    nothingAnswered(s);
  });

  test("a finish summary shown as the answer has its call's time", async () => {
    const finish = { name: "finish_task", args: { summary: "ZqSummary" } };
    await openAt([
      [said("u1"), AT],
      [must(START[1]), AT],
      [call("k1", finish), AT],
      [result("k1", { name: "finish_task", display: "finished" }), LATER],
      [finishedG(), LATER],
    ]);
    const row = must(
      Array.from(document.querySelectorAll(".answer")).find((el) =>
        text(el).includes("ZqSummary"),
      ),
    );
    expect(timeIn(row)).toMatchObject([{ text: "14:05", hover: true }]);
  });

  test.each<[string, unknown]>([
    ["none, from before", undefined],
    ["null", null],
    ["a word", "soon"],
    ["empty", ""],
    ["a number", 9],
  ])("a stored time that is %s shows nothing", async (_, at) => {
    await openAt(EVERY.map(([e]) => [e, at] as const));
    await openFolds();
    expect(document.querySelectorAll("time")).toHaveLength(0);
    expect(text(chatPane())).not.toMatch(/invalid|NaN|null|1970/i);
  });

  test("a PC with a 12-hour clock shows its own form", async () => {
    setPc("Asia/Kolkata", "en-US");
    await openAt(EVERY);
    expect(timeIn(must(document.querySelector(".row.user")))[0]?.text).toMatch(
      /^2:05\sPM$/,
    );
  });
});

// Each drawn slot from top to bottom: the day of the month above it, or null, and what it holds.
function days(): [number | null, string][] {
  return Array.from(document.querySelectorAll<HTMLElement>(".row-slot")).map(
    (slot) => {
      const date = slot.querySelector(".date-line");
      const row = slot.cloneNode(true) as HTMLElement;
      row.querySelectorAll(".date-line, time, .copy").forEach((el) => {
        el.remove();
      });
      return [
        date === null ? null : Number(/\b\d{1,2}\b/.exec(text(date))?.[0]),
        text(row),
      ];
    },
  );
}

const user = (id: string, local?: string): Timed =>
  local === undefined ? [said(id, id)] : [said(id, id), ist(local)];

const tool = (id: string, local?: string): Timed[] => [
  local === undefined ? [call(id)] : [call(id), ist(local)],
  local === undefined ? [result(id)] : [result(id), ist(local)],
];

describe("U2-62 the date above a day (TM2)", () => {
  test.each<[string, Timed[], (number | null)[]]>([
    [
      "two days a minute apart, one UTC day",
      [user("a", "2026-12-22 23:59"), user("b", "2026-12-23 00:00")],
      [22, 23],
    ],
    [
      "three rows on one day",
      [
        user("a", "2026-12-23 09:00"),
        user("b", "2026-12-23 12:00"),
        user("c", "2026-12-23 23:59"),
      ],
      [23, null, null],
    ],
    [
      "two old rows, then a new one",
      [user("a"), user("b"), user("c", "2026-12-23 09:00")],
      [null, null, 23],
    ],
    ["all old", [user("a"), user("b")], [null, null]],
    [
      "a clock that went back",
      [
        user("a", "2026-12-23 09:00"),
        user("b", "2026-12-22 09:00"),
        user("c", "2026-12-23 09:00"),
      ],
      [23, 22, 23],
    ],
    [
      "the same day of another month",
      [user("a", "2026-11-23 09:00"), user("b", "2026-12-23 09:00")],
      [23, 23],
    ],
    [
      "a day that changes inside an answer",
      [
        user("a", "2026-12-22 23:50"),
        [must(answer("m1", "Long.")[0]), ist("2026-12-22 23:58")],
        [must(answer("m1", "Long.")[1])],
        [must(answer("m1", "Long.")[2]), ist("2026-12-23 00:03")],
        [must(answer("m1", "Long.")[3]), ist("2026-12-23 00:03")],
        user("b", "2026-12-23 00:04"),
      ],
      [22, null, 23],
    ],
  ])("%s", async (_, events, dates) => {
    const s = await openAt(events);
    expect(days().map(([day]) => day)).toEqual(dates);
    nothingAnswered(s);
  });

  // The rows around a fold and, when open, in it, as [date, row]; the fold's own line is "fold".
  const around = () =>
    days().map(([day, row]) => [
      day,
      /^edited k\d$|^[a-z]$/.test(row) ? row : "fold",
    ]);

  async function closedAndOpen(
    events: Timed[],
    closed: [number | null, string][],
    open: [number | null, string][],
  ): Promise<void> {
    await openAt(events);
    for (let i = 0; i < 2; i += 1) {
      expect(around()).toEqual(closed);
      await click(must(document.querySelector(".tool-group .fold")));
      expect(around()).toEqual(open);
      await click(must(document.querySelector(".tool-group .fold")));
    }
    expect(around()).toEqual(closed);
  }

  test("a fold wholly on a new day", () =>
    closedAndOpen(
      [
        user("a", "2026-12-22 12:00"),
        ...tool("k1", "2026-12-23 08:00"),
        ...tool("k2", "2026-12-23 08:01"),
        user("b", "2026-12-23 09:00"),
      ],
      [
        [22, "a"],
        [23, "fold"],
        [null, "b"],
      ],
      [
        [22, "a"],
        [23, "fold"],
        [null, "edited k1"],
        [null, "edited k2"],
        [null, "b"],
      ],
    ));

  test("a fold over midnight, then a row of the new day", () =>
    closedAndOpen(
      [
        user("a", "2026-12-21 12:00"),
        ...tool("k1", "2026-12-22 23:58"),
        ...tool("k2", "2026-12-23 00:05"),
        user("b", "2026-12-23 00:06"),
      ],
      [
        [21, "a"],
        [22, "fold"],
        [23, "b"],
      ],
      [
        [21, "a"],
        [22, "fold"],
        [null, "edited k1"],
        [23, "edited k2"],
        [23, "b"],
      ],
    ));

  test("a fold over midnight whose day has begun above it", () =>
    closedAndOpen(
      [
        user("a", "2026-12-22 12:00"),
        ...tool("k1", "2026-12-22 23:58"),
        ...tool("k2", "2026-12-23 00:05"),
        user("b", "2026-12-23 00:06"),
      ],
      [
        [22, "a"],
        [null, "fold"],
        [23, "b"],
      ],
      [
        [22, "a"],
        [null, "fold"],
        [null, "edited k1"],
        [23, "edited k2"],
        [23, "b"],
      ],
    ));

  test("that fold, then a row of the day before", () =>
    closedAndOpen(
      [
        user("a", "2026-12-22 12:00"),
        ...tool("k1", "2026-12-22 23:58"),
        ...tool("k2", "2026-12-23 00:05"),
        user("b", "2026-12-22 23:59"),
      ],
      [
        [22, "a"],
        [null, "fold"],
        [null, "b"],
      ],
      [
        [22, "a"],
        [null, "fold"],
        [null, "edited k1"],
        [23, "edited k2"],
        [null, "b"],
      ],
    ));

  test("a fold whose first row is from before", () =>
    closedAndOpen(
      [user("a"), ...tool("k1"), ...tool("k2", "2026-12-23 00:05")],
      [
        [null, "a"],
        [null, "fold"],
      ],
      [
        [null, "a"],
        [null, "fold"],
        [null, "edited k1"],
        [23, "edited k2"],
      ],
    ));

  test("it is written out, is no heading, and is not in the row below it", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-23T09:00:00Z"));
    await openAt([
      user("a", "2026-12-22 09:00"),
      ...tool("k1", "2026-12-23 09:00"),
    ]);
    const lines = Array.from(document.querySelectorAll(".date-line"));
    expect(lines).toHaveLength(2);
    for (const line of lines) {
      expect(text(line)).toMatch(/December|Dec/);
      expect(text(line)).not.toMatch(/today|yesterday/i);
      expect(text(line)).not.toMatch(/\d:\d\d/);
      const tip = line.querySelector("[title]")?.getAttribute("title");
      expect(text(line) + (tip ?? "")).toContain("2026");
      expect(
        line.closest(".row, button, h1, h2, h3, [role=heading]"),
      ).toBeNull();
      expect(line.querySelector("button, h1, h2, h3, a")).toBeNull();
    }
    expect(days()[1]?.[0]).toBe(23);
  });
});

describe("U2-63 another zone, and no timer (TM2)", () => {
  test("the same records put the date elsewhere in Los Angeles", async () => {
    const events = [
      user("a", "2026-12-22 23:59"),
      user("b", "2026-12-23 00:01"),
      user("c", "2026-12-23 13:29"),
      user("d", "2026-12-23 13:31"),
    ];
    await openAt(events);
    expect(days().map(([day]) => day)).toEqual([22, 23, null, null]);
    next();
    setPc("America/Los_Angeles", "en-GB");
    await openAt(events);
    expect(days().map(([day]) => day)).toEqual([22, null, null, 23]);
  });

  test("times add no timer", async () => {
    const count = async (events: Timed[]) => {
      vi.useFakeTimers();
      await openAt(events);
      const n = await appTimerCount();
      next();
      vi.useRealTimers();
      return n;
    };
    const events = [
      user("a", "2026-12-22 23:59"),
      ...tool("k1", "2026-12-23 00:01"),
    ];
    expect(await count(events)).toBe(await count(events.map(([e]) => [e])));
  });

  test("midnight changes nothing until a row arrives, which has the new date", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(ist("2026-12-22 23:58")));
    const s = await openAt([user("a", "2026-12-22 23:57")]);
    const drawn = rowsBox().innerHTML;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5 * 60_000);
    });
    expect(rowsBox().innerHTML).toBe(drawn);
    await tellAt(s, user("b", "2026-12-23 00:03"));
    expect(days().map(([day]) => day)).toEqual([22, 23]);
  });
});

describe("U2-64 long chats (TM2)", () => {
  const scrollTo = (top: number) => {
    act(() => {
      rowsBox().scrollTop = top;
      rowsBox().dispatchEvent(new Event("scroll"));
    });
  };
  const dated = () =>
    days().filter(([day]) => day !== null) as [number, string][];

  test("5,000 events draw at most 60 rows, and scrolling or another chat gives the same dates", async () => {
    const events: Timed[] = [];
    for (let i = 0; i < 1250; i += 1) {
      const at = new Date(Date.UTC(2026, 10, 1) + i * 40 * 60_000);
      const stamp = at.toISOString().replace(".000Z", "Z");
      answer(`m${String(i)}`, `row ${String(i)}`).forEach((e) => {
        events.push(e.type === "textDelta" ? [e] : [e, stamp]);
      });
    }
    expect(events).toHaveLength(5000);
    await openAt(events);
    const seen = () => {
      const all = new Map<string, number | null>();
      for (const top of [0, 4000, 20_000, 48_000]) {
        scrollTo(top);
        expect(
          document.querySelectorAll(".row-slot").length,
        ).toBeLessThanOrEqual(60);
        for (const [day, row] of days()) {
          expect(all.get(row) ?? day).toBe(day);
          all.set(row, day);
        }
      }
      return all;
    };
    scrollTo(4000);
    expect(dated().length).toBeGreaterThan(0);
    const first = seen();
    expect(seen()).toEqual(first);
    await click(chatRow("c2"));
    await click(chatRow("c3"));
    expect(seen()).toEqual(first);
  });

  test("a date line splits no fold and hides no waiting card", async () => {
    await openAt(
      [
        user("a", "2026-12-22 12:00"),
        [must(START[1]), ist("2026-12-22 12:00")],
        ...tool("k2", "2026-12-22 23:58"),
        ...tool("k3", "2026-12-23 00:05"),
        [
          call("k1", { name: "run_shell", args: { command: "npm test" } }),
          ist("2026-12-24 00:01"),
        ],
        [ASK, ist("2026-12-24 00:01")],
      ],
      "running",
      {},
      { pendingAsk: true },
    );
    expect(document.querySelectorAll(".tool-group")).toHaveLength(1);
    expect(document.querySelectorAll("[data-ask-live]")).toHaveLength(1);
    expect(dated().map(([day]) => day)).toEqual([22, 24]);
  });
});

test("U2-95 a queued message shows no time until it is delivered, then that time (Q14)", async () => {
  const at14 = "2026-12-23 14:00";
  const s: Setup9 = await openAt(
    [user("a", at14), [must(START[1]), ist(at14)]],
    "running",
  );
  const spans = [{ text: "ZqQueued", origin: "typed" as const }];
  await push(s, [queueChanged("c3", [{ queueId: "q1", spans }], [])]);
  const holder = must(
    Array.from(document.querySelectorAll(".queued")).find((el) =>
      text(el).includes("ZqQueued"),
    ),
  );
  expect(holder.querySelector("time")).toBeNull();
  expect(text(holder)).not.toMatch(/\d\d:\d\d/);
  await push(s, [queueChanged("c3", [], [])]);
  await tellAt(s, [said("u2", "ZqQueued"), ist("2026-12-23 14:10")]);
  const row = must(
    Array.from(document.querySelectorAll(".row.user")).find((el) =>
      text(el).includes("ZqQueued"),
    ),
  );
  expect(timeIn(row).map((t) => t.text)).toEqual(["14:10"]);
  nothingAnswered(s);
});
