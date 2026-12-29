// @vitest-environment jsdom
// The Memory page in a narrow window, and a chat that ends under it (ui3-shared-parts-tests.md U3-57, 58, 59, 92).
import { act } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { note, push, settle } from "./harness";
import { c } from "./m5-copy";
import {
  A1,
  C2,
  MEM,
  MEMP,
  OK,
  focus,
  h1,
  maybe,
  must,
  open5,
  openMemory,
  openP,
  openUser,
  press,
  row,
  stat,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import { button, chatRow, o9Info } from "./o9-fixtures";

useM5Env(["notify_waiting"]);

const wide = window.innerWidth;
const setWidth = (value: number) =>
  Object.defineProperty(window, "innerWidth", { configurable: true, value });
const nav = () => document.querySelector<HTMLElement>("nav.sidebar");
const over = () => document.querySelector(".under-sidebar") !== null;

async function slide(): Promise<void> {
  setWidth(720);
  act(() => {
    window.dispatchEvent(new Event("resize"));
  });
  await settle();
  await press("b", { ctrlKey: true });
  expect(over()).toBe(true);
}

beforeEach(() => {
  document.documentElement.style.fontSize = "14px";
  setWidth(1024);
});

afterEach(() => {
  document.documentElement.removeAttribute("style");
  setWidth(wide);
});

describe("U3-57 a Memory button closes it (NL2)", () => {
  test.each([
    ["the foot's", () => MEM(), c("PG-3")],
    ["a group's", () => MEMP("alpha"), "alpha"],
  ])("%s", async (_, from, title) => {
    await open5({ open: "c2" });
    await slide();
    await tap(from());
    expect([over(), nav()]).toEqual([false, null]);
    expect(text(h1())).toContain(title);
  });
});

test("U3-58 over a Memory page opened from c2 it opens on New chat (NL2)", async () => {
  await open5({ open: "c2" });
  await openP();
  await slide();
  expect(document.activeElement).toBe(button(must(nav()), "New chat Ctrl+N"));
  await press("Escape");
  expect(over()).toBe(false);
  expect(maybe()).not.toBeNull();
});

test("U3-59 it gives focus back to the tree's row, though the page re-reads (NL2)", async () => {
  const s = await open5({ open: "c2" });
  await openP();
  const id = row(titleOf(A1)).getAttribute("data-row");
  focus(row(titleOf(A1)));
  await slide();
  await stat(s, OK(C2));
  await press("Escape");
  expect(over()).toBe(false);
  expect(document.activeElement?.getAttribute("data-row")).toBe(id);
});

describe("U3-92 a chat that ends under a Memory page (FD1)", () => {
  const dot = () => chatRow("c2").querySelector(".finished-dot") !== null;
  const start = () =>
    open5({
      chats: [o9Info("c1"), o9Info("c2", { state: "running" }), o9Info("c3")],
      open: "c2",
    });

  test.each<[string, () => Promise<unknown>]>([
    ["the user page", () => openUser()],
    ["a project's list", () => openP()],
    [
      "a memory",
      async () => {
        await openP();
        await openMemory(A1);
      },
    ],
  ])("%s: it has a dot, gone after Back", async (_, go) => {
    const s = await start();
    await go();
    expect(dot()).toBe(false);
    await push(s, [
      note("chat.stateChanged", {
        chatId: "c2",
        state: "idle",
        lastSeq: 40,
        pendingAsk: false,
      }),
    ]);
    expect(dot()).toBe(true);
    while (maybe() !== null) {
      await press("Escape");
    }
    expect(dot()).toBe(false);
  });
});
