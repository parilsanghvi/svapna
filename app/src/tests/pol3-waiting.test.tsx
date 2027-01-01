// @vitest-environment jsdom
// "waiting on you" without a card (pol3-6-endings-keys-rename-tests.md T-POL3-29 to 31).
import { act } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { ChatWaitsFor } from "../generated/ChatWaitsFor";
import { must } from "./a4-fixtures";
import { push, settle } from "./harness";
import {
  START,
  type Setup9,
  chatRow,
  click,
  finishedG,
  openPage,
  text,
  useO9Env,
} from "./o9-fixtures";
import {
  BTNtext,
  type Id,
  hideSidebar,
  openFour,
  openId,
  usePol2Env,
} from "./pol2-fixtures";
import {
  BADGE,
  answer,
  ctrlJ,
  failedRun,
  gateCard,
  pill,
  rowsBox,
  said,
  stateNote,
} from "./ui2-fixtures";

useO9Env(["notify_waiting"]);
usePol2Env();
beforeEach(() => {
  Element.prototype.scrollTo = function (this: Element, o?: unknown) {
    this.scrollTop = (o as ScrollToOptions).top ?? 0;
    this.dispatchEvent(new Event("scroll"));
  };
  Element.prototype.scrollIntoView = () => undefined;
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockReturnValue(100_000);
});

const VALUES: ChatWaitsFor[] = ["bringBack", "failedCheck"];
const dot = (id: Id): boolean =>
  chatRow(id).querySelector(".finished-dot") !== null;
const note = (
  s: Setup9,
  id: Id,
  state: ChatInfo["state"],
  seq: number,
  o: Partial<ChatInfo> = {},
): Promise<number> => push(s, [stateNote(id, state, seq, o)]);

describe("CE5 the pill, the count and the dot", () => {
  test.each(VALUES)("T-POL3-29 %s from the list", async (waitsFor) => {
    await openFour({ B: { waitsFor }, C: { waitsFor, state: "stopped" } });
    expect([pill("B"), pill("C"), pill("D")]).toEqual([BADGE, BADGE, null]);
    await hideSidebar();
    expect(BTNtext()).toBe("2 chats waiting on you");
  });

  test.each(VALUES)(
    "T-POL3-29 %s live: the pill and no dot, gone with a run",
    async (waitsFor) => {
      const s = await openFour({ B: { state: "running" } });
      await note(s, "B", "idle", 20, { waitsFor });
      expect([pill("B"), dot("B")]).toEqual([BADGE, false]);
      await note(s, "B", "running", 21, { waitsFor });
      expect(pill("B")).not.toBe(BADGE);
      await note(s, "B", "idle", 22);
      expect([pill("B"), dot("B")]).toEqual([null, true]);
      await note(s, "B", "idle", 23, { waitsFor });
      expect([pill("B"), dot("B")]).toEqual([BADGE, false]);
      expect(s.fr.commands("notify_waiting")).toEqual([]);
    },
  );

  test.each(["running", "interrupted"] as const)(
    "T-POL3-29 not while it is %s: no pill, no count, no Ctrl+J",
    async (state) => {
      const s = await openFour({ B: { state, waitsFor: "bringBack" } });
      expect(pill("B")).not.toBe(BADGE);
      await ctrlJ(document.body);
      expect(openId(s)).toBe("A");
      await hideSidebar();
      expect(BTNtext()).toBeNull();
    },
  );

  test("T-POL3-29 no Windows notification, also not in Auto", async () => {
    const s = await openFour({ B: { state: "running", mode: "auto" } });
    await note(s, "B", "idle", 20, { waitsFor: "failedCheck" });
    expect(pill("B")).toBe(BADGE);
    expect(s.fr.commands("notify_waiting")).toEqual([]);
  });

  test("T-POL3-31 without the field all is as before", async () => {
    const s = await openFour({ B: { state: "running" } });
    await note(s, "B", "idle", 20);
    expect([pill("B"), dot("B")]).toEqual([null, true]);
    await ctrlJ(document.body);
    expect(openId(s)).toBe("A");
  });
});

describe("CE5 Ctrl+J", () => {
  test("T-POL3-30 round and round over the waiting chats, a card's among them", async () => {
    const s = await openFour({}, { open: "B" });
    await note(s, "C", "idle", 20, { waitsFor: "bringBack" });
    await note(s, "A", "idle", 20, { pendingGateCardId: "g1" });
    await note(s, "D", "idle", 20, { waitsFor: "failedCheck" });
    const went: (string | null)[] = [];
    for (let i = 0; i < 5; i += 1) {
      await ctrlJ(document.body);
      went.push(openId(s));
    }
    expect(went).toEqual(["C", "A", "D", "C", "A"]);
    await openPage("beta");
    await ctrlJ(document.body);
    expect(openId(s)).toBe("C");
  });

  const long = (name: string): ChatEvent[] =>
    Array.from({ length: 60 }, (_, i) =>
      answer(`${name}${String(i)}`, `${name} line ${String(i)}.`),
    ).flat();
  const heldTask = (taskId: string): ChatEvent[] => [
    said(`u-${taskId}`),
    { type: "taskState", taskId, state: "running" },
    finishedG({ taskId, commit: "c".repeat(40) }),
    {
      type: "taskBringBackHeld",
      taskIds: [taskId],
      reason: "changedSince",
      paths: ["a.txt"],
    },
  ];
  const openLong = (
    events: ChatEvent[],
    info: Partial<ChatInfo>,
    open: Id = "A",
  ): Promise<Setup9> =>
    openFour(
      { B: { lastSeq: events.length, ...info } },
      { stored: { B: events }, open },
    );
  const inView = (words: string): boolean => {
    const slot = Array.from(
      rowsBox().querySelectorAll<HTMLElement>(".row-slot"),
    ).find((el) => text(el).includes(words));
    if (slot === undefined) {
      return false;
    }
    const top =
      slot.style.top === ""
        ? Number(/translateY\((.*)px\)/.exec(slot.style.transform)?.[1])
        : parseFloat(slot.style.top);
    const from = rowsBox().scrollTop;
    return top >= from && top < from + 600;
  };
  const toTop = async (): Promise<void> => {
    act(() => {
      rowsBox().scrollTop = 0;
      rowsBox().dispatchEvent(new Event("scroll"));
    });
    await settle();
  };

  const HELD = [
    ...long("before"),
    ...heldTask("t8"),
    ...long("middle"),
    ...heldTask("t9"),
    said("u-last"),
    { type: "taskState", taskId: "t10", state: "running" } as ChatEvent,
    ...long("after"),
    { type: "taskState", taskId: "t10", state: "waiting" } as ChatEvent,
  ];

  test.each(["from another chat", "scrolled up in it"])(
    "T-POL3-30 bringBack, %s: the last finished task whose changes are held",
    async (where) => {
      const isIn = where !== "from another chat";
      const s = await openLong(
        HELD,
        { waitsFor: "bringBack" },
        isIn ? "B" : "A",
      );
      if (isIn) {
        await toTop();
      }
      await ctrlJ(document.body);
      expect(openId(s)).toBe("B");
      expect(inView("message u-t9") || inView("changed in")).toBe(true);
      expect(text(rowsBox())).toContain("middle line 59.");
      expect(text(rowsBox())).not.toContain("after line 59.");
    },
  );

  test("T-POL3-30 failedCheck: the chat's end", async () => {
    const events = [
      ...START,
      ...long("before"),
      failedRun(),
      ...answer("m-end", "It doesn't pass."),
      { type: "taskState", taskId: "t1", state: "waiting" } as ChatEvent,
    ];
    await openLong(events, { waitsFor: "failedCheck", openTask: true }, "B");
    await toTop();
    expect(text(rowsBox())).not.toContain("It doesn't pass.");
    await ctrlJ(document.body);
    expect(rowsBox().scrollTop).toBe(100_000);
    act(() => {
      rowsBox().dispatchEvent(new Event("scroll"));
    });
    await settle();
    expect(text(rowsBox())).toContain("It doesn't pass.");
  });

  test("T-POL3-30 a waiting card comes before an old held task", async () => {
    const events = [
      ...HELD.slice(0, -1),
      failedRun(undefined, { taskId: "t10" }),
      gateCard({ taskId: "t10" }),
      { type: "taskState", taskId: "t10", state: "waiting" } as ChatEvent,
    ];
    const s = await openLong(
      events,
      { waitsFor: "bringBack", pendingGateCardId: "g1", openTask: true },
      "B",
    );
    await toTop();
    await ctrlJ(document.body);
    expect(openId(s)).toBe("B");
    expect(inView("Checks still fail")).toBe(true);
  });

  test("T-POL3-30 the count's button opens it too", async () => {
    const s = await openFour({ C: { waitsFor: "failedCheck" } });
    await hideSidebar();
    await click(
      must(
        Array.from(document.querySelectorAll(".statusbar button")).find((b) =>
          text(b).includes("waiting on you"),
        ),
      ),
    );
    expect(openId(s)).toBe("C");
  });
});
