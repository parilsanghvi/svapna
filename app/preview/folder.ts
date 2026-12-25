// The chats of the `folder-` states: what svapna picked up from the user's folder, a folder on another branch, and a chat that moved.
import type { BranchAt } from "../src/generated/BranchAt";
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatWorkspaceParams } from "../src/generated/ChatWorkspaceParams";

export const FOLDER_PATH = "E:\\shop";
export const FOLDER_PATH_LONG =
  `E:\\work\\${"shop-with-a-long-folder-name-".repeat(8)}`.slice(0, 200);

const MAIN: BranchAt = { branch: "main", headCommit: "e0b0976c1f" };
const FEATURE: BranchAt = { branch: "feature-x", headCommit: "77aa01b2c3" };
const LONG: BranchAt = {
  branch: `feature/${"checkout-discounts-and-rounding-".repeat(7)}`.slice(
    0,
    200,
  ),
  headCommit: "77aa01b2c3",
};
// T-CU-66: a name with no place to break.
const UNBROKEN: BranchAt = {
  branch: "b".repeat(200),
  headCommit: "77aa01b2c3",
};
const AT = "2026-12-06T17:40:00";

function turn(n: number, ask: string, answer: string): ChatEvent[] {
  const id = String(n);
  const [task, user, model] = [`t${id}`, `u${id}`, `m${id}`] as const;
  return [
    {
      type: "userMessage",
      messageId: user,
      spans: [{ text: ask, origin: "typed" }],
    },
    { type: "taskState", taskId: task, state: "running" },
    { type: "messageStarted", messageId: model, role: "model" },
    {
      type: "textDelta",
      messageId: model,
      partIndex: 0,
      text: answer,
    },
    { type: "messageEnded", messageId: model, finishReason: "STOP" },
  ];
}

function finished(n: number, files = 2): ChatEvent {
  return {
    type: "taskFinished",
    taskId: `t${String(n)}`,
    by: "agent",
    closedAs: "done",
    commit: files === 0 ? null : "9f3c2a1b7e",
    filesChanged: files,
    checks: "noneRan",
    flags: [],
  };
}

function brought(n: number, branch: string): ChatEvent {
  return {
    type: "taskBroughtBack",
    taskIds: [`t${String(n)}`],
    paths: ["src/cart/total.ts", "src/cart/total.test.ts"],
    branch,
  };
}

function held(folder: BranchAt): ChatEvent {
  return {
    type: "taskBringBackHeld",
    taskIds: ["t1"],
    reason: "otherBranch",
    paths: [],
    folderBranch: folder,
    chatBranch: MAIN,
  };
}

const MANY = Array.from(
  { length: 500 },
  (_, i) => `src/pages/page-${String(i).padStart(3, "0")}.tsx`,
);

function pickedUp(many: boolean): ChatEvent {
  const changed = many ? MANY : ["src/cart/total.ts"];
  return {
    type: "caughtUp",
    ...MAIN,
    at: AT,
    added: ["src/cart/discount.ts"],
    changed,
    deleted: ["src/cart/old-total.ts"],
    totals: {
      added: 1,
      changed: many ? 712 : 1,
      deleted: 1,
      leftOut: many ? 7 : 1,
    },
    leftOut: [
      { path: ".env", reason: "secret" },
      ...(many
        ? [{ path: "assets/photos", reason: "nestedRepo" as const }]
        : []),
    ],
  };
}

const longPath = (n: number) =>
  `src/${String(n).padStart(2, "0")}-${"deeply-nested-component-folder/".repeat(7)}`
    .slice(0, 195)
    .concat(".tsx");

// T-CU-66: 24 paths of about 200 letters listed of 236, and 5 left out.
const LONG_LIST: ChatEvent = {
  type: "caughtUp",
  ...MAIN,
  at: AT,
  added: [0, 1, 2].map(longPath),
  changed: Array.from({ length: 19 }, (_, i) => longPath(i + 3)),
  deleted: [22, 23].map(longPath),
  totals: { added: 3, changed: 231, deleted: 2, leftOut: 5 },
  leftOut: (
    ["secret", "link", "nestedRepo", "sizeCap", "copiedItem"] as const
  ).map((reason, i) => ({ path: longPath(i + 30), reason })),
};

const LONG_ANSWER =
  "I put the rounding in one place, so the cart, the invoice and the receipt all show the same total. ".repeat(
    12,
  );

const TOTAL = "Round the total to two decimals.";
const ROUNDED = "The total is rounded in one place now.";
const TESTS = "Add a test for the discount rules.";
const TESTED = "The test covers three discounts and an empty cart.";

export function folderEvents(scenario: string): ChatEvent[] {
  switch (scenario) {
    case "folder-picked":
      return [
        pickedUp(false),
        ...turn(1, TESTS, TESTED),
        finished(1),
        brought(1, "main"),
        pickedUp(true),
        ...turn(2, TOTAL, ROUNDED),
      ];
    case "folder-away":
      return [
        {
          type: "folderBranch",
          ...FEATURE,
          at: AT,
          chatBranch: MAIN,
          chatBranchGone: false,
        },
        ...turn(1, "What does the cart do with an empty list?", "It is zero."),
      ];
    case "folder-ready":
      return [
        {
          type: "folderBranch",
          ...FEATURE,
          at: AT,
          chatBranch: MAIN,
          chatBranchGone: false,
        },
        ...turn(1, "What does the cart do with an empty list?", "It is zero."),
        finished(1, 0),
      ];
    case "folder-moved":
      return [
        ...turn(1, TOTAL, ROUNDED),
        finished(1),
        held(FEATURE),
        { type: "chatMoved", ...FEATURE, at: AT },
        brought(1, "feature-x"),
      ];
    case "folder-cannot":
      return [
        ...turn(1, TOTAL, ROUNDED),
        finished(1),
        {
          type: "taskBringBackHeld",
          taskIds: ["t1"],
          reason: "changedSince",
          paths: ["src/cart/total.ts"],
        },
        {
          type: "catchUpSkipped",
          reason: "waiting",
          since: "2026-12-06T10:42:00",
          at: AT,
        },
        ...turn(2, TESTS, TESTED),
        finished(2),
        {
          type: "catchUpSkipped",
          reason: "checkoutNotReady",
          detail: "a merge, rebase, cherry-pick or revert is in progress there",
          since: "2026-12-05T10:42:00",
          at: AT,
        },
        ...turn(3, "Add a short comment above it.", "Added."),
      ];
    case "folder-long":
      return [...turn(1, TOTAL, ROUNDED), finished(1), held(LONG)];
    case "folder-list":
    case "folder-list-all":
      return [LONG_LIST, ...turn(1, TOTAL, ROUNDED)];
    case "folder-branch":
      return [
        {
          type: "folderBranch",
          ...UNBROKEN,
          at: AT,
          chatBranch: MAIN,
          chatBranchGone: false,
        },
        ...turn(1, TOTAL, ROUNDED),
        { ...finished(1), commit: null, filesChanged: 0 } as ChatEvent,
      ];
    case "folder-held-long":
      return [...turn(1, TOTAL, LONG_ANSWER), finished(1), held(UNBROKEN)];
    case "folder-in-the-way":
      return [
        {
          type: "catchUpSkipped",
          reason: "inTheWay",
          paths: [longPath(1)],
          since: "2026-12-06T10:42:00",
          at: AT,
        },
        ...turn(1, TOTAL, ROUNDED),
      ];
    default:
      return [
        ...turn(1, TOTAL, ROUNDED),
        finished(1),
        scenario === "folder-checking" ? brought(1, "main") : held(FEATURE),
      ];
  }
}

export function folderWorkspace(
  scenario: string,
): Partial<ChatWorkspaceParams> {
  switch (scenario) {
    case "folder-away":
    case "folder-ready":
    case "folder-held":
      return { chatBranch: MAIN, folderBranch: FEATURE };
    case "folder-long":
      return { chatBranch: MAIN, folderBranch: LONG };
    case "folder-branch":
    case "folder-held-long":
      return { chatBranch: MAIN, folderBranch: UNBROKEN };
    case "folder-moved":
      return { chatBranch: FEATURE, folderBranch: FEATURE };
    case "folder-checking":
      return { chatBranch: MAIN, folderBranch: MAIN, catchingUp: true };
    default:
      return { chatBranch: MAIN, folderBranch: MAIN };
  }
}
