// @vitest-environment jsdom
/// <reference types="vite/client" />
// P2.8 app tests (T-P2.8-34, 35), written by the test agent from p2.8-bring-back-tests.md: the task divider's bring-back line, "Bring back now" and the relay allow-list.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { BringBackHeldReason } from "../generated/BringBackHeldReason";
import type { ChatEvent } from "../generated/ChatEvent";
import type { ChatInfo } from "../generated/ChatInfo";
import { ALLOWED_METHODS } from "../relay/types";
import {
  type Setup,
  chatInfo,
  ev,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const COMMIT = `9f8e7d6c${"0".repeat(32)}`;
const FOLDER = "C:\\work\\c1-folder";

function info(chatId: string, patch: Partial<ChatInfo> = {}): ChatInfo {
  return { ...chatInfo(chatId, "idle", 0), ...patch };
}

function finished(taskId: string, closedAs: "done" | "abandoned"): ChatEvent {
  return {
    type: "taskFinished",
    taskId,
    by: "user",
    closedAs,
    commit: COMMIT,
    filesChanged: 1,
    checks: "noneRan",
    flags: [],
  };
}

async function chat(events: ChatEvent[]): Promise<Setup> {
  const s = await setup((fr) => {
    fr.chats = [info("c1", { lastSeq: events.length })];
  });
  await openChat(s, "c1");
  await push(
    s,
    events.map((e, i) => ev("c1", i + 1, e)),
  );
  return s;
}

function text(sel: string, root: ParentNode = document): string {
  return (root.querySelector(sel)?.textContent ?? "")
    .replace(/\s+/g, " ")
    .trim();
}

function dividers(): Element[] {
  return Array.from(document.querySelectorAll(".task-divider"));
}

function buttons(text: string): HTMLButtonElement[] {
  return Array.from(
    document.querySelectorAll<HTMLButtonElement>("button"),
  ).filter((b) => b.textContent.trim() === text);
}

function bringBackButton(): HTMLButtonElement {
  const b = buttons("Bring back now")[0];
  if (b === undefined) {
    throw new Error("no Bring back now button");
  }
  return b;
}

async function click(b: HTMLElement): Promise<void> {
  act(() => {
    b.click();
  });
  await settle();
}

const REASONS: BringBackHeldReason[] = [
  "changedSince",
  "addedExists",
  "link",
  "unsupportedChange",
  "riskyPath",
  "checkoutNotReady",
  "applyFailed",
  "interrupted",
  "earlierNotBroughtBack",
];

describe("P2.8 task divider", () => {
  test("T-P2.8-34 a, c: brought back names the folder and branch; detached names no branch; abandoned shows Not brought back with the button", async () => {
    await chat([
      finished("t1", "done"),
      {
        type: "taskBroughtBack",
        taskIds: ["t1"],
        paths: ["a.txt"],
        branch: "main",
      },
      finished("t2", "done"),
      { type: "taskBroughtBack", taskIds: ["t2"], paths: ["b.txt"] },
      finished("t3", "abandoned"),
    ]);
    const [d1, d2, d3] = dividers();
    expect(text(".task-bring-back", d1)).toBe(
      `In ${FOLDER} as uncommitted changes on main`,
    );
    expect(text(".task-bring-back", d2)).toBe(
      `In ${FOLDER} as uncommitted changes (no branch checked out)`,
    );
    expect(text(".task-bring-back p", d3)).toBe("Not brought back");
    expect(buttons("Bring back now")).toHaveLength(1);
    document.body.innerHTML = "";
  });

  test("T-P2.8-34 b, d: each held reason shows the H2 line, the paths, the button and the manual route; savedTo is named", async () => {
    const lines = new Set<string>();
    for (const reason of REASONS) {
      await chat([
        finished("t1", "done"),
        {
          type: "taskBringBackHeld",
          taskIds: ["t1"],
          reason,
          paths: ["src/a.txt", "<b>x</b>.txt"],
          savedTo: "C:\\h\\backups\\x\\current",
        },
      ]);
      const line = text(".task-bring-back.held p");
      expect(line, reason).toMatch(
        new RegExp(
          `^Couldn't bring this task's changes into ${FOLDER.replace(/\\/g, "\\\\")}: .+\\. They're safe in the private copy\\.$`,
        ),
      );
      if (/[A-Z]/.test(reason)) {
        expect(line).not.toContain(reason);
      }
      lines.add(line);
      const codes = Array.from(
        document.querySelectorAll(".task-bring-back li code"),
      ).map((c) => c.textContent);
      expect(codes).toEqual(["src/a.txt", "<b>x</b>.txt"]);
      expect(document.querySelector(".task-bring-back b")).toBeNull();
      expect(document.body.textContent).toContain("C:\\h\\backups\\x\\current");
      expect(document.body.textContent).toContain("workspace details");
      expect(buttons("Bring back now")).toHaveLength(1);
      expect(document.body.textContent).not.toMatch(/lost/i);
      document.body.innerHTML = "";
    }
    expect(lines.size).toBe(REASONS.length);
  });

  test("T-P2.8-34 e, f: the button sends task.bringBack once and waits; errors show readable copy; a later event replaces the line", async () => {
    const s = await chat([
      finished("t1", "done"),
      {
        type: "taskBringBackHeld",
        taskIds: ["t1"],
        reason: "riskyPath",
        paths: [".husky/pre-commit"],
      },
    ]);
    const d = s.fr.hold("task.bringBack");
    await click(bringBackButton());
    await click(bringBackButton());
    expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c1" }]);
    expect(bringBackButton().disabled).toBe(true);
    d.resolve({ taskIds: ["t1"], broughtBack: true });
    await settle();
    await push(s, [
      ev("c1", 3, {
        type: "taskBroughtBack",
        taskIds: ["t1"],
        paths: [".husky/pre-commit"],
        branch: "main",
      }),
    ]);
    expect(text(".task-bring-back")).toBe(
      `In ${FOLDER} as uncommitted changes on main`,
    );
    expect(buttons("Bring back now")).toHaveLength(0);
    document.body.innerHTML = "";
    const seen = new Set<string>();
    for (const r of ["chatBusy", "noTaskToBringBack", "readOnly"]) {
      const s2 = await chat([finished("t1", "abandoned")]);
      s2.fr.on("task.bringBack", () => {
        throw rpcError(-32602, r);
      });
      await click(bringBackButton());
      const line = text(".task-error");
      expect(line, r).not.toBe("");
      expect(line).not.toMatch(/-326|chatBusy|noTaskToBringBack|readOnly/);
      seen.add(line);
      expect(bringBackButton().disabled).toBe(false);
      document.body.innerHTML = "";
    }
    expect(seen.size).toBe(3);
  });

  test("T-P2.8-34 d: one held event naming two tasks marks both dividers", async () => {
    await chat([
      finished("t1", "done"),
      finished("t2", "done"),
      {
        type: "taskBroughtBack",
        taskIds: ["t1", "t2"],
        paths: ["a.txt"],
        branch: "dev",
      },
    ]);
    for (const d of dividers()) {
      expect(text(".task-bring-back", d)).toBe(
        `In ${FOLDER} as uncommitted changes on dev`,
      );
    }
    document.body.innerHTML = "";
  });
});

describe("P2.8 relay", () => {
  test("T-P2.8-35 the window's allow-list gains task.bringBack and nothing else", () => {
    expect(ALLOWED_METHODS as readonly string[]).toContain("task.bringBack");
    expect(ALLOWED_METHODS).toHaveLength(22);
    expect(ALLOWED_METHODS as readonly string[]).not.toContain(
      "daemon.shutdown",
    );
    expect(ALLOWED_METHODS as readonly string[]).not.toContain(
      "provider.setKey",
    );
  });
});
