// @vitest-environment jsdom
// The badge and the notice in a chat (m5-memory-view-tests.md T-M5-25 to 28).
import { describe, expect, test } from "vitest";
import type { MemoryStatus } from "../generated/MemoryStatus";
import { note } from "./harness";
import { c } from "./m5-copy";
import {
  ASSERT,
  C1,
  C2,
  HELD,
  HELD0,
  MEM,
  OK,
  POLITE,
  REASONS,
  type S5,
  START,
  UNAV,
  btn,
  card,
  forget,
  hides,
  maybe,
  memory,
  must,
  named,
  nameOf,
  open5,
  openUser,
  press,
  push,
  rest,
  rows,
  shows,
  stat,
  tap,
  text,
  useM5Env,
} from "./m5-fixtures";
import { chatRow, o1Info, o9Info } from "./o9-fixtures";

useM5Env();

// The notice, found by its button.
const notice = (): HTMLElement | null =>
  named(document, c("SN-5", {}, 1))[0]?.closest<HTMLElement>(".notice") ?? null;
const name = () => nameOf(MEM());

describe("T-M5-25 the badge (SN1, KB6)", () => {
  test.each<[string, MemoryStatus]>([
    ["ok", OK(C1)],
    ["starting", START],
  ])("%s has none", async (_, status) => {
    await open5({ status });
    expect(name()).toBe(c("PG-1"));
  });

  test.each<[string, MemoryStatus, "SN-1" | "SN-2"]>([
    ["held", HELD, "SN-1"],
    ["held with nothing accepted", HELD0, "SN-1"],
    ...[...REASONS, "somethingNew"].map(
      (r) => [r, UNAV(r), "SN-2"] as [string, MemoryStatus, "SN-2"],
    ),
  ])("%s", async (_, status, id) => {
    await open5({ status });
    shows(MEM(), c(id));
    expect(name()).toContain(c("PG-1"));
    expect(name()).toContain(c(id));
  });

  test("it follows the status with no page open", async () => {
    const s = await open5();
    expect(maybe()).toBeNull();
    await stat(s, HELD);
    shows(MEM(), c("SN-1"));
    await stat(s, UNAV("ioFailed"));
    shows(MEM(), c("SN-2"));
    hides(MEM(), c("SN-1"));
    await stat(s, OK(C2));
    expect(name()).toBe(c("PG-1"));
  });
});

test("T-M5-26 held: the card comes first (SN2, HC1)", async () => {
  await open5({ status: HELD });
  await openUser();
  const h = must(memory().querySelector("h1"));
  const first = must(
    Array.from(memory().querySelectorAll<HTMLElement>("*")).find(
      (e) =>
        h.compareDocumentPosition(e) & Node.DOCUMENT_POSITION_FOLLOWING &&
        !h.contains(e) &&
        text(e) !== "" &&
        !e.contains(card()),
    ),
  );
  expect(card().contains(first)).toBe(true);
  for (const r of rows()) {
    expect(
      card().compareDocumentPosition(r) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
  }
});

describe("T-M5-27 the notice in a chat with no task yet (SN4, SN7)", () => {
  const above = () => {
    const box = must(document.querySelector("textarea"));
    return (
      (must(notice()).compareDocumentPosition(box) &
        Node.DOCUMENT_POSITION_FOLLOWING) !==
      0
    );
  };

  test("it follows the status, one line, above the composer", async () => {
    const s = await open5({ status: HELD, open: "c1" });
    expect(text(notice())).toBe(`${c("SN-5")} ${c("SN-5", {}, 1)}`);
    expect(above()).toBe(true);
    await stat(s, UNAV("corruptObject"));
    expect(text(notice())).toBe(`${c("SN-6")} ${c("SN-6", {}, 1)}`);
    await stat(s, OK(C1));
    expect(notice()).toBeNull();
  });

  test("Open Memory opens the user page; nothing dismisses it", async () => {
    await open5({ status: HELD, open: "c1" });
    expect(must(notice()).querySelectorAll("button")).toHaveLength(1);
    await press("Escape");
    expect(notice()).not.toBeNull();
    await tap(btn(c("SN-5", {}, 1), must(notice())));
    shows(card(), c("HC-1"));
  });

  test("before a chat exists", async () => {
    const s = await open5({ status: HELD, chats: [], open: null });
    shows(notice(), c("SN-5"));
    await stat(s, UNAV("ioFailed"));
    shows(notice(), c("SN-6"));
  });

  test("an onboarding chat never has one", async () => {
    const s = await open5({
      status: HELD,
      chats: [o9Info("c1"), o1Info()],
      open: "o1",
    });
    for (const status of [HELD, HELD0, UNAV("corruptObject"), OK(C1)]) {
      await stat(s, status);
      expect(notice()).toBeNull();
      hides(document.body, c("SN-7"), c("SN-8"));
    }
  });

  test("a chat with a task has none, and c1's goes when its first task starts", async () => {
    const s = await open5({ status: HELD, open: "c2" });
    expect(notice()).toBeNull();
    await tap(chatRow("c1"));
    expect(notice()).not.toBeNull();
    await startTask(s, "c1");
    expect(notice()).toBeNull();
  });
});

async function startTask(s: S5, chatId: string): Promise<void> {
  await push(s, [
    note("chat.event", {
      chatId,
      seq: 1 + must(s.store.getSnapshot().views[chatId]).lastSeq,
      event: {
        type: "userMessage",
        messageId: "m1",
        spans: [{ text: "Do it", origin: "typed" }],
      },
    }),
  ]);
  await rest();
}

describe("T-M5-28 no notice for git, or while starting (SN6, SN4, KB5)", () => {
  test.each<[string, MemoryStatus]>([
    ["gitMissing", UNAV("gitMissing")],
    ["gitTooOld", UNAV("gitTooOld")],
    ["starting", START],
  ])("%s: no notice, and nothing said", async (_, status) => {
    const s = await open5({ open: "c1", status: START });
    forget();
    await stat(s, status);
    expect(notice()).toBeNull();
    hides(document.body, c("SN-5"), c("SN-6"));
    expect(POLITE()).toEqual([]);
    expect(ASSERT()).toEqual([]);
  });

  test("from held to git missing: the notice goes away", async () => {
    const s = await open5({ open: "c1", status: HELD });
    expect(notice()).not.toBeNull();
    await push(s, [note("memory.status", UNAV("gitMissing"))]);
    await rest();
    expect(notice()).toBeNull();
    expect(named(document, c("SN-5", {}, 1))).toHaveLength(0);
  });
});
