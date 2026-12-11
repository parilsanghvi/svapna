// @vitest-environment jsdom
// A4 a bumped notice version: a project that acknowledged the old one sees the notice again, and a chat in Auto stays there (a4-auto-app-tests.md T-A4-05's vi.mock row, A4-A2).
import { describe, expect, test, vi } from "vitest";
import {
  a4Info,
  clear,
  indText,
  modes,
  notice,
  nothingSent,
  stab,
  useA4Env,
  win,
} from "./a4-fixtures";

vi.mock("../generated/AutoConstants", () => ({
  AUTO_NOTICE_VERSION: 2,
  AUTO_RELEASED: false,
}));

useA4Env();

describe("M3: a bumped AUTO_NOTICE_VERSION", () => {
  test("T-A4-05 (bumped) a project that stored the old version sees the notice again; a chat in Auto stays in Auto", async () => {
    const s = await win({
      chats: [a4Info("c4", { mode: "acceptEdits", autoNoticeVersion: 1 })],
    });
    await stab();
    expect(notice()).not.toBeNull();
    nothingSent(s.fr);
    clear();

    const a = await win({ chats: [a4Info("c3", { autoNoticeVersion: 1 })] });
    expect(indText()).toBe("Auto");
    nothingSent(a.fr);
    await stab();
    expect(modes(a.fr)).toEqual(["ask"]);
  });
});
