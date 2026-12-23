// @vitest-environment jsdom
// UI-1 NC1 to NC3: the start screen, a new chat's text and the setup card's order (ui1-app-fixes-tests.md U1-43 to U1-45); NC4 and the measurements are in scripts/tests/ui-shots.mjs.
import { within } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import type { WorkspaceState } from "../generated/WorkspaceState";
import { must } from "./a4-fixtures";
import { push, stateChanged } from "./harness";
import {
  ASKED,
  COPY,
  HS_NAME,
  HS_NAME_SHOWN,
  button,
  chatPane,
  click,
  drafted,
  next,
  o1Info,
  o9Info,
  open9,
  openC3,
  setupCard,
  tell,
  text,
  useO9Env,
  wsNote,
} from "./o9-fixtures";

useO9Env(["notify_waiting", "pick_folder"]);

const NC1 = "Start with a folder";
const NC2 =
  "Pick a folder and tell svapna what to change. It works in its own copy, and your files change only when a finished task is brought back.";
const NC3 = "What should svapna work on?";
const NC4 = (folder: string) =>
  `It works in its own copy of ${folder}. Your files change only when a finished task is brought back.`;

function has(s: string): boolean {
  return Array.from(document.querySelectorAll("h1, h2, p")).some(
    (e) => text(e) === s,
  );
}

describe("U1-43 no chat open (NC1)", () => {
  test.each<[string, ChatInfo[]]>([
    ["no chats at all", []],
    ["chats, none open", [o9Info("c1"), o9Info("c2")]],
  ])("%s", async (_, chats) => {
    const s = await open9({ chats, open: null });
    const h = within(document.body).getByRole("heading", { level: 1 });
    expect(text(h)).toBe(NC1);
    expect(text(h.nextElementSibling)).toBe(NC2);
    expect(has(NC3)).toBe(false);
    const go = button(must(h.parentElement), "New chat Ctrl+N");
    expect(go.className).toBe("primary");
    await click(go);
    expect(s.fr.commands("pick_folder")).toHaveLength(1);
  });
});

describe("U1-44 a new chat (NC2)", () => {
  test.each<[string, WorkspaceState, "installing" | null, boolean]>([
    ["ready", "ready", null, true],
    ["preparing", "preparing", null, true],
    ["installing", "preparing", "installing", true],
    ["read-only", "readOnly", null, false],
    ["failed", "failed", null, false],
    ["damaged", "damaged", null, false],
  ])("%s", async (_, state, stage, copied) => {
    const s = await open9({ chats: [o9Info("c1", { workspaceState: state })] });
    await push(s, [wsNote("c1", { state, stage })]);
    expect(has(NC3)).toBe(true);
    expect(has(NC4("alpha"))).toBe(copied);
  });

  test("with only a modeChanged record both show", async () => {
    await openC3([{ type: "modeChanged", mode: "acceptEdits" }]);
    expect([has(NC3), has(NC4("beta"))]).toEqual([true, true]);
  });

  test("not while the history loads, nor in an onboarding chat", async () => {
    const s = await open9({
      chats: [o9Info("c1"), o9Info("c3", { lastSeq: 1 })],
      configure: (fr) => {
        fr.hold("chat.subscribe");
      },
    });
    expect([has(NC3), has(NC4("alpha"))]).toEqual([false, false]);
    expect(s.fr.requests("chat.subscribe")).toHaveLength(1);
    next();
    await open9({
      chats: [o9Info("c1"), o1Info({ lastSeq: 0 })],
      stored: { o1: [] },
      open: "o1",
    });
    expect([has(NC3), has(NC4("alpha"))]).toEqual([false, false]);
  });

  test("not once it has a user message, also when its run was stopped", async () => {
    const stopped: ChatEvent = {
      type: "error",
      kind: "userStopped",
      message: "Stopped.",
    };
    await openC3([ASKED, stopped], "stopped");
    expect([has(NC3), has(NC4("beta"))]).toEqual([false, false]);
  });

  test("the first message takes both away for good", async () => {
    const s = await openC3([]);
    expect([has(NC3), has(NC4("beta"))]).toEqual([true, true]);
    await tell(s, ASKED);
    expect([has(NC3), has(NC4("beta"))]).toEqual([false, false]);
    await tell(s, { type: "error", kind: "userStopped", message: "Stopped." });
    await push(s, [stateChanged("c3", "stopped", 2)]);
    expect([has(NC3), has(NC4("beta"))]).toEqual([false, false]);
  });

  test("the folder is escaped", async () => {
    await open9({
      chats: [o9Info("c1", { folder: `C:\\work\\${HS_NAME}` })],
    });
    expect(has(NC4(HS_NAME_SHOWN))).toBe(true);
    const p = must(
      Array.from(chatPane().querySelectorAll("p")).find((e) =>
        text(e).startsWith("It works in its own copy of"),
      ),
    );
    expect(p.querySelectorAll("a, b, strong")).toHaveLength(0);
  });
});

describe("U1-45 the setup card (NC3)", () => {
  const buttons = () =>
    Array.from(must(setupCard()).querySelectorAll("button")).map((b) => [
      text(b),
      b.className,
    ]);

  test("its heading, line, then Set up and Skip", async () => {
    await open9();
    const card = must(setupCard());
    expect(text(within(card).getByRole("heading"))).toBe(COPY.C1);
    expect(text(card)).toBe(`${COPY.C1}${COPY.C2}${COPY.C3[0]}${COPY.C3[1]}`);
    expect(buttons()).toEqual([
      [COPY.C3[0], "primary"],
      [COPY.C3[1], "ghost"],
    ]);
  });

  test("with a waiting draft, Review the draft is primary", async () => {
    await open9({
      chats: [o9Info("c1"), o1Info()],
      stored: { o1: drafted() },
    });
    expect(buttons()[0]).toEqual([COPY.C5[1], "primary"]);
    expect(buttons().filter(([, c]) => c === "primary")).toHaveLength(1);
  });
});
