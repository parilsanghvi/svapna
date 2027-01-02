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
  RelayFailure,
  type Setup,
  chatInfo,
  ev,
  openChat,
  push,
  rpcError,
  settle,
  setup,
  useComponentEnv,
  D10B_METHODS,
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

// P2.6 T1a: opens the folded line of a settled task.
async function unfold(d: Element | undefined): Promise<void> {
  const line = d?.querySelector<HTMLButtonElement>(
    'h2 button[aria-expanded="false"]',
  );
  if (line == null) {
    throw new Error("no folded line");
  }
  await click(line);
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

// The two reasons of issue 304 have their own words, in i304-clash.test.tsx, and otherBranch in catch-up-branch.test.tsx.
type Reason = Exclude<
  BringBackHeldReason,
  "clash" | "pathConflict" | "otherBranch"
>;

const REASONS: Reason[] = [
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
    await unfold(d1);
    await unfold(d2);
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

  test("T-P2.2-128 a task held because the checkout isn't local names the reason and stays in the private copy", async () => {
    await chat([
      finished("t1", "done"),
      {
        type: "taskBringBackHeld",
        taskIds: ["t1"],
        reason: "checkoutNotReady",
        paths: [],
        detail: "this project's git data leads somewhere svapna doesn't follow",
      },
    ]);
    expect(text(".task-bring-back.held p")).toBe(
      `Couldn't bring this task's changes into ${FOLDER}: the folder isn't ready: this project's git data leads somewhere svapna doesn't follow. They're safe in the private copy.`,
    );
    expect(buttons("Bring back now")).toHaveLength(1);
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
    expect(dividers()).toHaveLength(2);
    for (const d of dividers()) {
      await unfold(d);
      expect(text(".task-bring-back", d)).toBe(
        `In ${FOLDER} as uncommitted changes on dev`,
      );
    }
    document.body.innerHTML = "";
  });
});

describe("P2.8 relay", () => {
  test("T-P2.8-35 the window's allow-list holds task.bringBack and still not daemon.shutdown or provider.setKey", () => {
    expect(ALLOWED_METHODS as readonly string[]).toContain("task.bringBack");
    expect(ALLOWED_METHODS).toHaveLength(86 + D10B_METHODS.length); // 22, then A3 M5 and S8's two, O1 P7's three, O3 P8's gate.answer, O6 P8's two, O7 P6's onboarding.start, O9 L3's two, M4 WT5's 28, catch-up M1's chat.moveBranch, V2.5 D10b's 26, V2.6 MCP1's seven and MCP5's two, pol6 RN6's chat.rename, B2 CB1's four and Claude C3 and C4's three, b4's two, b7's plan.accept, b5's chat.setThinkingLevel and V2.6 MCP6's three
    expect(ALLOWED_METHODS as readonly string[]).not.toContain(
      "daemon.shutdown",
    );
    expect(ALLOWED_METHODS as readonly string[]).not.toContain(
      "provider.setKey",
    );
  });
});

const STILL = "Still can't bring these changes back.";
const MANUAL = "You can also bring them back yourself";

const WHAT: Record<Reason, string> = {
  addedExists: `Move or rename the files listed above in ${FOLDER}, then press Bring back now again.`,
  changedSince:
    "svapna won't overwrite the files listed above, because they changed since it last saw them. Keep your version and use the commands in the workspace details, or put those files back as they were and press Bring back now again.",
  link: "Replace the link or junction with a plain folder, then press Bring back now again.",
  unsupportedChange:
    "Trying again won't help. Use the commands in the workspace details.",
  checkoutNotReady:
    "Fix what's named above (for example finish or abort the merge), then press Bring back now again.",
  applyFailed:
    "Try again. If it fails again, use the commands in the workspace details.",
  riskyPath:
    "Try again. If it fails again, use the commands in the workspace details.",
  interrupted:
    "Try again. If it fails again, use the commands in the workspace details.",
  earlierNotBroughtBack:
    "Try again. If it fails again, use the commands in the workspace details.",
};

function heldEvent(
  taskIds: string[],
  reason: BringBackHeldReason,
  paths = ["src/a.txt"],
): ChatEvent {
  return { type: "taskBringBackHeld", taskIds, reason, paths };
}

function statuses(root: ParentNode = document): string[] {
  return Array.from(
    root.querySelectorAll('.task-bring-back [role="status"]'),
  ).map((e) => e.textContent.replace(/\s+/g, " ").trim());
}

function answer(
  s: Setup,
  taskIds: string[],
  reason: BringBackHeldReason,
): void {
  s.fr.on("task.bringBack", () => ({ taskIds, broughtBack: false, reason }));
}

describe("P2.8 repeated refusal line (#147)", () => {
  test("T-P2.8-54 the line for each reason, prefixed when the divider was held before the click", async () => {
    for (const reason of REASONS) {
      const s = await chat([finished("t1", "done"), heldEvent(["t1"], reason)]);
      expect(statuses(), reason).toEqual([]);
      answer(s, ["t1"], reason);
      await click(bringBackButton());
      expect(statuses(), reason).toEqual([`${STILL} ${WHAT[reason]}`]);
      document.body.innerHTML = "";
    }
  });

  test("T-P2.8-55 a, b, d: no prefix on an abandoned task's first click; the prefix is decided per divider", async () => {
    const s = await chat([
      finished("t1", "abandoned"),
      finished("t2", "done"),
      heldEvent(["t2"], "changedSince"),
    ]);
    const d = s.fr.hold("task.bringBack");
    await click(buttons("Bring back now")[0] as HTMLElement);
    await push(s, [ev("c1", 4, heldEvent(["t1"], "changedSince"))]);
    d.resolve({
      taskIds: ["t1", "t2"],
      broughtBack: false,
      reason: "changedSince",
    });
    await settle();
    const [d1, d2] = dividers();
    expect(statuses(d1)).toEqual([WHAT.changedSince]);
    expect(statuses(d2)).toEqual([`${STILL} ${WHAT.changedSince}`]);
    document.body.innerHTML = "";
  });

  test("T-P2.8-56 the line shows only on the dividers the answer names", async () => {
    const s = await chat([
      finished("t1", "done"),
      heldEvent(["t1"], "changedSince"),
      finished("t2", "done"),
      heldEvent(["t2"], "changedSince"),
      finished("t3", "done"),
      heldEvent(["t3"], "changedSince"),
    ]);
    answer(s, ["t1", "t2"], "changedSince");
    await click(bringBackButton());
    const [d1, d2, d3] = dividers();
    expect(statuses(d1)).toHaveLength(1);
    expect(statuses(d2)).toHaveLength(1);
    expect(statuses(d3)).toEqual([]);
    document.body.innerHTML = "";
  });

  test("T-P2.8-57 role=status; cleared when the next click starts and back after its answer", async () => {
    const s = await chat([
      finished("t1", "done"),
      heldEvent(["t1"], "applyFailed"),
    ]);
    answer(s, ["t1"], "applyFailed");
    await click(bringBackButton());
    expect(
      document.querySelectorAll('.task-bring-back [role="status"]'),
    ).toHaveLength(1);
    const d = s.fr.hold("task.bringBack");
    await click(bringBackButton());
    expect(
      document.querySelectorAll('.task-bring-back [role="status"]'),
    ).toHaveLength(0);
    d.resolve({ taskIds: ["t1"], broughtBack: false, reason: "applyFailed" });
    await settle();
    expect(statuses()).toEqual([`${STILL} ${WHAT.applyFailed}`]);
    document.body.innerHTML = "";
  });

  test("T-P2.8-58 a chatBusy error on the second click shows without the old line, and the line replaces a button error", async () => {
    const s = await chat([
      finished("t1", "done"),
      heldEvent(["t1"], "applyFailed"),
    ]);
    answer(s, ["t1"], "applyFailed");
    await click(bringBackButton());
    expect(statuses()).toHaveLength(1);
    s.fr.on("task.bringBack", () => {
      throw rpcError(-32602, "chatBusy");
    });
    await click(bringBackButton());
    expect(statuses()).toEqual([]);
    expect(text(".task-error")).not.toBe("");
    answer(s, ["t1"], "applyFailed");
    await click(bringBackButton());
    expect(document.querySelector(".task-error")).toBeNull();
    expect(statuses()).toHaveLength(1);
    document.body.innerHTML = "";
  });

  test("T-P2.8-59 the manual sentence is hidden under the line for three reasons only", async () => {
    for (const reason of REASONS) {
      const s = await chat([finished("t1", "done"), heldEvent(["t1"], reason)]);
      expect(document.body.textContent, reason).toContain(MANUAL);
      answer(s, ["t1"], reason);
      await click(bringBackButton());
      const hidden = ["changedSince", "unsupportedChange", "applyFailed"];
      expect(document.body.textContent.includes(MANUAL), reason).toBe(
        !hidden.includes(reason),
      );
      document.body.innerHTML = "";
    }
  });

  test("T-P2.8-60 a: nothing is kept after an app restart", async () => {
    const events = [finished("t1", "done"), heldEvent(["t1"], "changedSince")];
    const s = await chat(events);
    answer(s, ["t1"], "changedSince");
    await click(bringBackButton());
    expect(statuses()).toHaveLength(1);
    document.body.innerHTML = "";
    await chat(events);
    expect(statuses()).toEqual([]);
    expect(document.body.textContent).toContain(MANUAL);
    document.body.innerHTML = "";
  });

  test("T-P2.8-61 the line follows the divider: brought back or another reason hides it, the same reason keeps it", async () => {
    const mk = async (): Promise<Setup> => {
      const s = await chat([
        finished("t1", "done"),
        heldEvent(["t1"], "changedSince"),
      ]);
      answer(s, ["t1"], "changedSince");
      await click(bringBackButton());
      expect(statuses()).toHaveLength(1);
      return s;
    };
    let s = await mk();
    await push(s, [ev("c1", 3, heldEvent(["t1"], "changedSince", ["b.txt"]))]);
    expect(statuses()).toHaveLength(1);
    document.body.innerHTML = "";
    s = await mk();
    await push(s, [ev("c1", 3, heldEvent(["t1"], "addedExists"))]);
    expect(statuses()).toEqual([]);
    document.body.innerHTML = "";
    s = await mk();
    await push(s, [
      ev("c1", 3, {
        type: "taskBroughtBack",
        taskIds: ["t1"],
        paths: ["a.txt"],
        branch: "main",
      }),
    ]);
    expect(statuses()).toEqual([]);
    document.body.innerHTML = "";
  });

  test("T-P2.8-62 c: three identical held events show one held block", async () => {
    await chat([
      finished("t1", "done"),
      heldEvent(["t1"], "changedSince"),
      heldEvent(["t1"], "changedSince"),
      heldEvent(["t1"], "changedSince"),
    ]);
    expect(document.querySelectorAll(".task-bring-back.held")).toHaveLength(1);
    document.body.innerHTML = "";
  });

  test("T-P2.8-63 a: the addedExists held line reads the new wording", async () => {
    await chat([finished("t1", "done"), heldEvent(["t1"], "addedExists")]);
    expect(text(".task-bring-back.held p")).toBe(
      `Couldn't bring this task's changes into ${FOLDER}: this task created these files, but files with the same names are already in the folder, and svapna won't overwrite them. They're safe in the private copy.`,
    );
    expect(document.body.textContent).toContain(MANUAL);
    document.body.innerHTML = "";
  });
});

describe("T-POL0-09 a finished task whose own bring-back failed", () => {
  const LINE = `Couldn't bring this task's changes into ${FOLDER}: the changes didn't apply cleanly, so svapna put every file back as it was. They're safe in the private copy.`;
  const FINISHED = ".task-divider h2 button[aria-expanded]";
  const PATHS = ["src/a.txt", "src/c.txt", "src/new.txt"];

  async function failed(paths: string[], live: boolean): Promise<Setup> {
    const events = [
      finished("t1", "done"),
      heldEvent(["t1"], "applyFailed", paths),
    ];
    if (!live) {
      return chat(events);
    }
    const s = await chat([]);
    for (const [i, e] of events.entries()) {
      await push(s, [ev("c1", i + 1, e)]);
    }
    return s;
  }

  test.each([
    ["live, three paths", PATHS, true],
    ["live, no paths", [], true],
    ["replayed, three paths", PATHS, false],
    ["replayed, no paths", [], false],
  ])("%s", async (_, paths, live) => {
    const s = await failed(paths, live);
    expect(document.querySelector(FINISHED)).toBeNull();
    expect(text(".task-bring-back.held p")).toBe(LINE);
    const listed = document.querySelectorAll(".task-bring-back li");
    expect(Array.from(listed, (li) => li.textContent)).toEqual(paths);
    expect(document.querySelectorAll(".task-bring-back ul")).toHaveLength(
      paths.length > 0 ? 1 : 0,
    );
    expect(buttons("Bring back now")).toHaveLength(1);
    expect(bringBackButton().disabled).toBe(false);

    await push(s, [
      ev("c1", 3, {
        type: "taskBroughtBack",
        taskIds: ["t1"],
        paths: PATHS,
        branch: "main",
      }),
    ]);
    expect(document.querySelectorAll(FINISHED)).toHaveLength(1);
    expect(text(".task-bring-back")).toBe(
      `In ${FOLDER} as uncommitted changes on main`,
    );
    expect(buttons("Bring back now")).toHaveLength(0);
  });

  test("an error as the press's answer has its line, and the button is on again", async () => {
    const s = await failed(PATHS, true);
    s.fr.on("task.bringBack", () => {
      throw new RelayFailure(-32603, "Internal error");
    });
    await click(bringBackButton());
    expect(text(".task-error")).toBe("Internal error");
    expect(text(".task-bring-back.held p")).toBe(LINE);
    expect(bringBackButton().disabled).toBe(false);
  });
});
