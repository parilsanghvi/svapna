// @vitest-environment jsdom
// UI-1's layout rules in the window (ui1-app-fixes-tests.md U1-02); U1-01 runs in the browser, in scripts/tests/ui-shots.mjs.
import { describe, expect, test } from "vitest";
import {
  chatInfo,
  expectOnlyKnownCommands,
  openChat,
  setup,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const RLO = "\u202E";
const ZWSP = "\u200B";
const FOLDER = `C:\\work\\${RLO}a${ZWSP}${"b".repeat(200)}`.slice(0, 200);
const SHOWN = FOLDER.replace(RLO, "<U+202E>").replace(ZWSP, "<U+200B>");

async function openLongPath(): Promise<HTMLElement> {
  const s = await setup((fr) => {
    fr.chats = [{ ...chatInfo("c1"), folder: FOLDER }];
  });
  await openChat(s, "c1");
  expectOnlyKnownCommands(s.fr);
  const path = document.querySelector<HTMLElement>(".chat-header .chat-path");
  if (path === null) {
    throw new Error("the header shows no path");
  }
  return path;
}

describe("U1-02 the header's path in full, escaped (LY1, N3)", () => {
  test("the tooltip is the whole path with visible escapes", async () => {
    expect(FOLDER).toHaveLength(200);
    expect((await openLongPath()).title).toBe(SHOWN);
  });

  test("the path itself shows no raw hidden character", async () => {
    expect((await openLongPath()).textContent).toBe(SHOWN);
  });
});
