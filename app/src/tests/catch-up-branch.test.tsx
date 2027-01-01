// @vitest-environment jsdom
// The folder on another branch: its line, the button that moves the chat, finished work held for it and the header (T-CU-61, 62, 64), written by the test agent from catch-up-tests.md.
import { act } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { BranchAt } from "../generated/BranchAt";
import type { ChatEvent } from "../generated/ChatEvent";
import {
  AT,
  FOLDER,
  MAIN,
  MOVE_X,
  NOW,
  NO_BRANCH,
  X,
  Y,
  away,
  brought,
  button,
  buttons,
  caughtUp,
  count,
  events,
  finished,
  held,
  heldAway,
  listen,
  moved,
  must,
  noWireWords,
  openStored,
  page,
  press,
  runs,
  slotWith,
  slots,
  user,
  words,
  workspace,
} from "./catch-up-fixtures";
import {
  type Setup,
  push,
  rpcError,
  settle,
  stateChanged,
  useComponentEnv,
} from "./harness";

useComponentEnv();

const STILL = "This chat still works with the files from main.";
const ON_X = `${FOLDER} is on feature-x now. ${STILL}`;
const WHY = "You can move the chat once this task is finished or closed.";
const MOVED_X =
  "This chat moved to feature-x. Your next task starts with its files.";
const HELD_X = `Not brought back yet: ${FOLDER} is on feature-x, and this work was made for main. It's safe in the private copy. Move the chat, or switch the folder back to main and send a message.`;
const HELD_X_CLOSED = `Not brought back yet: ${FOLDER} is on feature-x, and this work was made for main. It's safe in the private copy. Move the chat, or switch the folder back to main, send a message, and then press Bring back now.`;
const HELD_GONE =
  "Not brought back yet: this work was made for main, which is gone. It's safe in the private copy. Move the chat to bring it back.";
const BACK = `${FOLDER} is back on main, so this chat stays on main.`;
const LONG_BRANCH = "b".repeat(200);

// A task that changed nothing, after the folder was found elsewhere.
const answeredOn = (line: ChatEvent, n = 1): ChatEvent[] => [
  line,
  user(`u${String(n)}`),
  runs(`t${String(n)}`),
  finished(`t${String(n)}`, "done", 0),
];

const task = (
  n: number,
  closedAs: "done" | "abandoned" = "done",
): ChatEvent[] => [
  user(`u${String(n)}`),
  runs(`t${String(n)}`),
  finished(`t${String(n)}`, closedAs),
];

const moveButtons = (): HTMLButtonElement[] =>
  Array.from(document.querySelectorAll("button")).filter((b) =>
    words(b).startsWith("Move this chat"),
  );

const statuses = (): string[] =>
  Array.from(document.querySelectorAll('.rows [role="status"]'), words).filter(
    (t) => t !== "",
  );

const at = (own: BranchAt, folder: BranchAt | null = null) =>
  workspace({
    chatBranch: own,
    ...(folder !== null && { folderBranch: folder }),
  });

async function awayChat(line: ChatEvent = away()): Promise<Setup> {
  const s = await openStored(answeredOn(line));
  await push(s, [at(MAIN, X)]);
  return s;
}

describe("T-CU-61 the folder is on another branch", () => {
  test.each<[string, ChatEvent, string, string]>([
    ["on another branch", away(), ON_X, MOVE_X],
    [
      "the chat's branch is gone",
      away(X, MAIN, true),
      `main is gone, and ${FOLDER} is on feature-x now. ${STILL}`,
      MOVE_X,
    ],
    [
      "on no branch",
      away(NO_BRANCH),
      `${FOLDER} is on commit 1a2b3c4 now, not on a branch.`,
      "Move this chat to commit 1a2b3c4",
    ],
  ])("%s", async (_, event, line, name) => {
    await openStored(answeredOn(event));
    const [first, second] = slots();
    expect(words(first)).toBe(`${line}${name}`);
    expect(words(second)).toContain("ask u1");
    expect(button(name).disabled).toBe(false);
    expect(page()).not.toContain(WHY);
  });

  test("only the newest line has the button, and the old lines keep their words", async () => {
    await openStored([
      ...answeredOn(away()),
      ...answeredOn(away(Y), 2),
      moved(Y),
      ...answeredOn(away(X, Y), 3),
    ]);
    expect(page()).toContain(ON_X);
    expect(page()).toContain(`${FOLDER} is on feature-y now. ${STILL}`);
    expect(page()).toContain(
      `${FOLDER} is on feature-x now. This chat still works with the files from feature-y.`,
    );
    expect(moveButtons()).toHaveLength(1);
    expect(
      slotWith("files from feature-y").contains(must(moveButtons()[0])),
    ).toBe(true);
  });

  test("the newest of the lines and the cards has the only button", async () => {
    const s = await openStored([...task(1), heldAway(["t1"])]);
    expect(slotWith("Not brought back yet").contains(button(MOVE_X))).toBe(
      true,
    );
    await push(s, events(answeredOn(away(Y), 2), 5));
    expect(moveButtons().map(words)).toEqual(["Move this chat to feature-y"]);
    expect(
      slotWith("is on feature-y now").contains(must(moveButtons()[0])),
    ).toBe(true);
    await push(s, events([...task(3), heldAway(["t1", "t3"], Y)], 9));
    expect(moveButtons()).toHaveLength(1);
    expect(must(slots().at(-1)).contains(must(moveButtons()[0]))).toBe(true);
  });

  test.each<[string, ChatEvent]>([
    ["a move", moved()],
    ["a catch-up", caughtUp({ changed: ["src/a.txt"] })],
  ])("after %s no line has the button", async (_, event) => {
    const s = await awayChat();
    expect(moveButtons()).toHaveLength(1);
    await push(s, events([event], 5));
    expect(moveButtons()).toHaveLength(0);
    expect(page()).toContain(ON_X);
    expect(page()).not.toContain(WHY);
  });

  test.each<[string, ChatEvent, BranchAt]>([
    ["a branch", away(), X],
    ["no branch", away(NO_BRANCH), NO_BRANCH],
  ])(
    "a press on %s sends one chat.moveBranch with what the button named",
    async (_, event, place) => {
      const s = await openStored(answeredOn(event));
      const d = s.fr.hold("chat.moveBranch");
      const b = must(moveButtons()[0]);
      act(() => {
        b.click();
        b.click();
      });
      await settle();
      const running = must(moveButtons()[0]);
      expect(running.getAttribute("aria-disabled")).toBe("true");
      expect(running.disabled).toBe(false);
      expect(page()).not.toContain(WHY);
      await press(running);
      expect(document.activeElement).toBe(running);
      expect(s.fr.requests("chat.moveBranch")).toEqual([
        {
          chatId: "c1",
          branch: place.branch,
          headCommit: place.headCommit,
        },
      ]);
      d.resolve({ moved: true });
      await settle();
    },
  );

  test("nothing but a press sends it", async () => {
    const s = await awayChat();
    await push(s, [at(MAIN, X)]);
    await push(s, events([...task(2), heldAway(["t2"]), moved()], 5));
    expect(s.fr.requests("chat.moveBranch")).toEqual([]);
  });

  test.each(["before", "after"])(
    "the line of the move, %s the answer, has the focus",
    async (when) => {
      const s = await awayChat();
      const d = s.fr.hold("chat.moveBranch");
      await press(button(MOVE_X));
      if (when === "after") {
        d.resolve({ moved: true });
        await settle();
      }
      await push(s, [...events([moved()], 5), at(X, X)]);
      if (when === "before") {
        d.resolve({ moved: true });
        await settle();
      }
      expect(count(MOVED_X)).toBe(1);
      expect(words(document.activeElement)).toBe(MOVED_X);
      expect(moveButtons()).toHaveLength(0);
      expect(statuses()).toEqual([]);
    },
  );

  test("a move to no branch names the commit; an old move takes no focus", async () => {
    await openStored([...answeredOn(away(NO_BRANCH)), moved(NO_BRANCH)]);
    const line =
      "This chat moved to commit 1a2b3c4. Your next task starts with its files.";
    expect(count(line)).toBe(1);
    expect(words(document.activeElement)).not.toBe(line);
  });

  test("while a task is open the button is off, with the reason beside it and tied to it", async () => {
    const s = await openStored([away(), user("u1"), runs("t1")], {
      state: "running",
      openTask: true,
    });
    const tied = () => {
      const b = button(MOVE_X);
      const why = b.getAttribute("aria-describedby");
      return [b.disabled, words(document.getElementById(why ?? ""))];
    };
    expect(tied()).toEqual([true, WHY]);
    expect(count(WHY)).toBe(1);
    await press(button(MOVE_X));
    expect(s.fr.requests("chat.moveBranch")).toEqual([]);
    await push(s, [stateChanged("c1", "idle", 3)]);
    expect(tied()).toEqual([true, WHY]);
    await push(s, events([finished("t1", "done", 0)], 4));
    expect(tied()).toEqual([false, ""]);
    expect(page()).not.toContain(WHY);
    await push(s, [stateChanged("c1", "running", 4)]);
    expect(tied()).toEqual([true, WHY]);
  });
});

describe("T-CU-61 a move that is refused", () => {
  test.each<[string, object, string]>([
    ["taskOpen", {}, "Finish or close the open task first."],
    [
      "chatBusy",
      {},
      "svapna is busy with this chat. Stop the answer first, then try again.",
    ],
    ["readOnly", {}, "This chat can only read, so it can't be moved."],
    [
      "checkoutNotReady",
      {
        message: "a merge, rebase, cherry-pick or revert is in progress there",
      },
      `Couldn't move this chat: finish or abort the merge in ${FOLDER}.`,
    ],
  ])("%s", async (reason, data, line) => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => {
      throw rpcError(-32602, reason, data);
    });
    await press(button(MOVE_X));
    expect(statuses()).toEqual([line]);
    const status = must(document.querySelector('.rows [role="status"]'));
    expect(slotWith(ON_X).contains(status)).toBe(true);
    expect(
      button(MOVE_X).compareDocumentPosition(status) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
    expect(button(MOVE_X).disabled).toBe(false);
    expect(button(MOVE_X).hasAttribute("aria-disabled")).toBe(false);
    expect(document.activeElement).toBe(button(MOVE_X));
    expect(noWireWords()).toBe(true);
    s.fr.hold("chat.moveBranch");
    await press(button(MOVE_X));
    expect(statuses()).toEqual([]);
  });

  test("checkoutNotReady with another reason of the folder", async () => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => {
      throw rpcError(-32602, "checkoutNotReady", {
        message: "a bisect is in progress there",
      });
    });
    await press(button(MOVE_X));
    const [line] = statuses();
    expect(line).toMatch(/^Couldn't move this chat: .+\.$/);
    expect(line).toContain(FOLDER);
    expect(line).toContain("a bisect is in progress there");
  });

  test("branchChanged: the button names the third branch, and its press sends that one", async () => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => {
      throw rpcError(-32602, "branchChanged", { folderBranch: Y });
    });
    await press(button(MOVE_X));
    expect(statuses()).toEqual([`${FOLDER} is on feature-y now.`]);
    expect(moveButtons().map(words)).toEqual(["Move this chat to feature-y"]);
    expect(document.activeElement).toBe(moveButtons()[0]);
    s.fr.on("chat.moveBranch", () => ({ moved: true }));
    await press(button("Move this chat to feature-y"));
    expect(s.fr.requests("chat.moveBranch").at(-1)).toEqual({
      chatId: "c1",
      ...Y,
    });
  });

  test("the folder is back on the chat's branch", async () => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => ({ moved: false }));
    await press(button(MOVE_X));
    await push(s, [at(MAIN, MAIN)]);
    expect(
      count(`${FOLDER} is back on main, so this chat stays on main.`),
    ).toBe(1);
    expect(statuses()).toEqual([
      `${FOLDER} is back on main, so this chat stays on main.`,
    ]);
    expect(page()).not.toContain("This chat moved");
  });

  test("back on the chat's branch with finished work: the press brings it in and still says the chat stays", async () => {
    const s = await openStored([...task(1), heldAway(["t1"])]);
    await push(s, [at(MAIN, X)]);
    const d = s.fr.hold("chat.moveBranch");
    await press(button(MOVE_X));
    await push(s, [...events([brought(["t1"])], 5), at(MAIN, MAIN)]);
    d.resolve({
      moved: false,
      bringBack: { taskIds: ["t1"], broughtBack: true },
    });
    await settle();
    expect(page()).toContain(`In ${FOLDER} as uncommitted changes on main`);
    expect(count(BACK)).toBe(1);
    const focused = must(document.activeElement);
    expect(focused).not.toBe(document.body);
    expect(slotWith(BACK).contains(focused)).toBe(true);
  });

  test("the button goes away without a move: its line has the focus and keeps the words until the next task", async () => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => ({ moved: false }));
    await press(button(MOVE_X));
    await push(s, [at(MAIN, MAIN)]);
    expect(moveButtons()).toHaveLength(0);
    expect(words(document.activeElement)).toBe(`${ON_X}${BACK}`);
    await push(s, [stateChanged("c1", "idle", 4), at(MAIN, MAIN)]);
    expect(count(BACK)).toBe(1);
    await push(s, events([user("u2"), runs("t2")], 5));
    expect(count(BACK)).toBe(0);
  });

  test("a refusal stays until the next task", async () => {
    const s = await awayChat();
    s.fr.on("chat.moveBranch", () => {
      throw rpcError(-32602, "taskOpen");
    });
    await press(button(MOVE_X));
    await push(s, [at(MAIN, X)]);
    expect(statuses()).toEqual(["Finish or close the open task first."]);
    await push(s, events([user("u2"), runs("t2")], 5));
    expect(statuses()).toEqual([]);
  });
});

describe("T-CU-61 the folder comes home and goes away again", () => {
  test.each<[string, ChatEvent]>([
    [
      "a skip that only happens on the chat's branch",
      {
        type: "catchUpSkipped",
        reason: "locked",
        paths: ["a.db"],
        since: AT,
        at: AT,
      },
    ],
    ["another task held there", held(["t2"], "changedSince")],
  ])("after %s", async (_, seen) => {
    const s = await openStored([...answeredOn(away()), ...task(2), seen]);
    expect(moveButtons()).toHaveLength(0);
    await push(s, [at(MAIN, MAIN)]);
    expect(moveButtons()).toHaveLength(0);
    await push(s, [at(MAIN, X)]);
    expect(moveButtons().map(words)).toEqual([MOVE_X]);
    expect(slotWith(ON_X).contains(button(MOVE_X))).toBe(true);
    await push(s, [at(MAIN, MAIN)]);
    expect(moveButtons()).toHaveLength(0);
    expect(page()).toContain(ON_X);
  });

  test("a skip that says nothing of the branch leaves the button", async () => {
    const s = await openStored([
      ...answeredOn(away()),
      { type: "catchUpSkipped", reason: "checkoutNotReady", since: AT, at: AT },
      ...answeredOn(user("u3"), 2),
    ]);
    expect(moveButtons()).toHaveLength(1);
    await push(s, [at(MAIN, X)]);
    expect(moveButtons()).toHaveLength(1);
  });

  test("a held card follows the same rule", async () => {
    const s = await openStored([
      ...task(1, "abandoned"),
      heldAway(["t1"]),
      { type: "catchUpSkipped", reason: "waiting", since: AT, at: AT },
      ...answeredOn(user("u3"), 2),
    ]);
    await push(s, [at(MAIN, MAIN)]);
    expect(count(HELD_X_CLOSED)).toBe(0);
    expect(buttons(NOW)).toHaveLength(1);
    expect(moveButtons()).toHaveLength(0);
    await push(s, [at(MAIN, X)]);
    expect(count(HELD_X_CLOSED)).toBe(1);
    expect(buttons(NOW)).toHaveLength(0);
    expect(moveButtons().map(words)).toEqual([MOVE_X]);
  });
});

describe("T-CU-62 finished work held for the branch", () => {
  test.each<[string, ChatEvent[], string]>([
    ["a done task", [...task(1), heldAway(["t1"])], HELD_X],
    [
      "closed with Close task",
      [...task(1, "abandoned"), heldAway(["t1"])],
      HELD_X_CLOSED,
    ],
    [
      "the chat's branch is gone",
      [...task(1), heldAway(["t1"], X, true)],
      HELD_GONE,
    ],
    [
      "closed, and the branch is gone",
      [...task(1, "abandoned"), heldAway(["t1"], X, true)],
      HELD_GONE,
    ],
    [
      "on no branch",
      [...task(1), heldAway(["t1"], NO_BRANCH)],
      HELD_X.replace("feature-x", "commit 1a2b3c4"),
    ],
  ])("%s", async (_, list, line) => {
    const s = await openStored(list);
    await push(s, [at(MAIN, X)]);
    expect(count(line)).toBe(1);
    expect(moveButtons()).toHaveLength(1);
    expect(moveButtons()[0]?.disabled).toBe(false);
    expect(buttons(NOW)).toHaveLength(0);
    expect(document.querySelectorAll(".task-bring-back li")).toHaveLength(0);
    expect(page()).not.toContain("Still can't");
    expect(page()).not.toContain("You can also bring them back yourself");
    expect(noWireWords()).toBe(true);
  });

  test("several tasks: the button once, under the last", async () => {
    await openStored([...task(1), ...task(2), heldAway(["t1", "t2"])]);
    expect(count(HELD_X)).toBe(2);
    expect(moveButtons()).toHaveLength(1);
    expect(must(slots().at(-1)).contains(button(MOVE_X))).toBe(true);
    expect(buttons(NOW)).toHaveLength(0);
  });

  test("a later task held behind the first keeps its own words and the button stays on the card", async () => {
    await openStored([
      ...task(1),
      heldAway(["t1"]),
      ...task(2),
      held(["t2"], "earlierNotBroughtBack"),
    ]);
    expect(count(HELD_X)).toBe(1);
    expect(page()).toContain("an earlier task's changes aren't brought back");
    expect(moveButtons()).toHaveLength(1);
  });

  test.each<[string, (s: Setup) => Promise<unknown>]>([
    [
      "svapna read the folder on the chat's branch",
      (s) => push(s, [at(MAIN, MAIN)]),
    ],
    ["the chat moved", (s) => push(s, [...events([moved()], 5), at(X, X)])],
  ])("Bring back now is back once %s", async (_, then) => {
    const s = await openStored([...task(1, "abandoned"), heldAway(["t1"])]);
    await push(s, [at(MAIN, X)]);
    expect(buttons(NOW)).toHaveLength(0);
    await then(s);
    const card = slotWith("Not brought back yet");
    expect(count(HELD_X_CLOSED)).toBe(0);
    expect(buttons(NOW, card)).toHaveLength(1);
    expect(moveButtons()).toHaveLength(0);
    await press(button(NOW));
    expect(s.fr.requests("task.bringBack")).toEqual([{ chatId: "c1" }]);
  });

  test("the chat moved, then the folder went to a third branch: the card keeps Bring back now", async () => {
    const s = await openStored([
      ...task(1, "abandoned"),
      heldAway(["t1"]),
      moved(),
    ]);
    await push(s, [at(X, X)]);
    expect(buttons(NOW)).toHaveLength(1);
    await push(s, [...events(answeredOn(away(Y, X), 2), 6), at(X, Y)]);
    expect(count(HELD_X_CLOSED)).toBe(0);
    expect(buttons(NOW)).toHaveLength(1);
    expect(moveButtons().map(words)).toEqual(["Move this chat to feature-y"]);
  });

  test.each(["before", "after"])(
    "Bring back now finds the folder away again, with no new event: the workspace %s the answer",
    async (when) => {
      const s = await openStored([
        ...task(1, "abandoned"),
        heldAway(["t1"]),
        { type: "catchUpSkipped", reason: "waiting", since: AT, at: AT },
        ...answeredOn(user("u3"), 2),
      ]);
      await push(s, [at(MAIN, MAIN)]);
      const said = listen();
      const d = s.fr.hold("task.bringBack");
      await press(button(NOW));
      if (when === "before") {
        await push(s, [at(MAIN, X)]);
      }
      d.resolve({ taskIds: ["t1"], broughtBack: false, reason: "otherBranch" });
      await settle();
      if (when === "after") {
        await push(s, [at(MAIN, X)]);
      }
      expect(count(HELD_X_CLOSED)).toBe(1);
      expect(buttons(NOW)).toHaveLength(0);
      const card = slotWith("Not brought back yet");
      expect(buttons(MOVE_X, card)).toHaveLength(1);
      const focused = must(document.activeElement);
      expect(card.contains(focused)).toBe(true);
      expect(words(focused)).toContain(HELD_X_CLOSED);
      expect(said.polite.filter((t) => t.includes(HELD_X_CLOSED))).toHaveLength(
        1,
      );
      expect(noWireWords()).toBe(true);
      await push(s, [at(MAIN, X)]);
      expect(said.polite.filter((t) => t.includes(HELD_X_CLOSED))).toHaveLength(
        1,
      );
    },
  );

  test("brought back: the usual line, no button", async () => {
    const s = await openStored([...task(1), heldAway(["t1"])]);
    await push(s, events([brought(["t1"])], 5));
    expect(page()).toContain(`In ${FOLDER} as uncommitted changes on main`);
    expect(moveButtons()).toHaveLength(0);
    expect(buttons(NOW)).toHaveLength(0);
  });

  test("another held reason looks as it did", async () => {
    await openStored([...task(1), held(["t1"], "changedSince")]);
    expect(page()).toContain(
      `Couldn't bring this task's changes into ${FOLDER}: `,
    );
    expect(buttons(NOW)).toHaveLength(1);
    expect(moveButtons()).toHaveLength(0);
  });
});

describe("T-CU-64 the header", () => {
  const header = () => words(document.querySelector(".ws-line > span"));
  const COPIED = "3 changed files of yours copied in, 1.1 MB";
  const TODAY = `Working on a private copy from main at aaaa111 · ${COPIED}`;

  test("it follows chat.workspace, from the chat's branch to the folder's and back", async () => {
    const s = await openStored([]);
    await push(s, [workspace()]);
    expect(header()).toBe(TODAY);
    await push(s, [at(MAIN)]);
    expect(header()).toBe(TODAY);
    await push(s, [at(MAIN, MAIN)]);
    expect(header()).toBe(TODAY);
    await push(s, [at(MAIN, X)]);
    expect(header()).toBe(
      "Working on a private copy from main (your folder is on feature-x)",
    );
    await push(s, [at(MAIN, NO_BRANCH)]);
    expect(header()).toBe(
      "Working on a private copy from main (your folder is on commit 1a2b3c4)",
    );
    await push(s, [at(MAIN, MAIN)]);
    expect(header()).toBe(TODAY);
  });

  test("a commit, a pull or a rebase on the chat's branch is no other branch", async () => {
    const s = await openStored([]);
    await push(s, [at(MAIN, { ...MAIN, headCommit: "d".repeat(40) })]);
    expect(header()).not.toContain("your folder is on");
  });

  test("after a move until the next task, then the new branch", async () => {
    const s = await openStored([...answeredOn(away()), moved()]);
    await push(s, [at(X, X)]);
    expect(header()).toBe("This chat is on feature-x");
    await push(
      s,
      events(
        [
          caughtUp({ changed: ["a.txt"] }, { movedTo: X }),
          user("u2"),
          runs("t2"),
        ],
        6,
      ),
    );
    expect(header()).toBe("Working on a private copy from feature-x");
  });

  test("after a move with nothing picked up, the next task's header names no copied files", async () => {
    const s = await openStored([...answeredOn(away()), moved()]);
    await push(s, [at(X, X), ...events([user("u2"), runs("t2")], 6)]);
    expect(header()).toBe("Working on a private copy from feature-x");
  });

  test("after a move, the folder elsewhere again: the header says so", async () => {
    const s = await openStored([...answeredOn(away()), moved()]);
    await push(s, [at(X, Y)]);
    expect(header()).toBe(
      "Working on a private copy from feature-x (your folder is on feature-y)",
    );
  });

  test("once something was picked up, neither the first commit nor the copied files", async () => {
    const s = await openStored([caughtUp({ changed: ["a.txt"] }), user("u1")]);
    await push(s, [at(MAIN, MAIN)]);
    expect(header()).toBe("Working on a private copy from main");
  });

  test.each<[string, ChatEvent[], BranchAt, BranchAt | null]>([
    ["on the branch", [], MAIN, MAIN],
    ["elsewhere", [], MAIN, X],
    ["picked up", [caughtUp({ changed: ["a.txt"] })], MAIN, MAIN],
    ["moved", [moved()], X, X],
  ])(
    "Details shows the first commit and the copied files: %s",
    async (_, list, own, folder) => {
      const s = await openStored(list);
      await push(s, [at(own, folder)]);
      await press(must(document.querySelector<HTMLElement>(".ws-toggle")));
      const details = words(document.querySelector(".ws-details"));
      expect(details).toContain("aaaa111");
      expect(details).toContain("Copied at the start: 3 changed files, 1.1 MB");
      expect(details).not.toContain("copied in");
    },
  );

  test("a branch name of 200 letters is whole, and an odd one shows as text", async () => {
    const s = await openStored([]);
    const long = { ...X, branch: LONG_BRANCH };
    await push(s, [at(MAIN, long)]);
    expect(header()).toBe(
      `Working on a private copy from main (your folder is on ${LONG_BRANCH})`,
    );
    await push(s, [at(MAIN, { ...X, branch: "a\u202eb<b>c</b>" })]);
    expect(header()).toContain("your folder is on a<U+202E>b<b>c</b>)");
    expect(document.querySelector(".ws-line b")).toBeNull();
  });
});

describe("T-CU-65 the button and an old chat", () => {
  test("the button's name has the branch, whole and as text", async () => {
    await openStored(
      answeredOn(away({ ...X, branch: `${LONG_BRANCH}\u202e<b>` })),
    );
    expect(words(moveButtons()[0])).toBe(
      `Move this chat to ${LONG_BRANCH}<U+202E><b>`,
    );
    expect(moveButtons()[0]?.hasAttribute("aria-label")).toBe(false);
  });

  test("a chat with none of the new fields: today's header, no new line, no button, nothing said", async () => {
    const s = await openStored([]);
    await push(s, [workspace()]);
    const said = listen();
    await push(
      s,
      events([
        ...task(1),
        brought(["t1"]),
        ...task(2),
        held(["t2"], "changedSince"),
      ]),
    );
    expect(words(document.querySelector(".ws-line > span"))).toBe(
      "Working on a private copy from main at aaaa111 · 3 changed files of yours copied in, 1.1 MB",
    );
    expect(moveButtons()).toHaveLength(0);
    expect(document.querySelector(".catch-up, .picked-up")).toBeNull();
    expect(page()).not.toMatch(/Picked up|pick up|Checking|This chat/);
    expect(said.polite).toEqual([]);
    expect(buttons(NOW)).toHaveLength(1);
  });
});
