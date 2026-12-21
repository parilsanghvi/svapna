// @vitest-environment jsdom
// O9a: the install and the ignored copy in the chat's workspace line (o9-app-tests.md T-O9-120 to 123, 129).
import { describe, expect, test } from "vitest";
import type { CopySkip } from "../generated/CopySkip";
import type { IgnoredCopyReport } from "../generated/IgnoredCopyReport";
import type { InstallOutcome } from "../generated/InstallOutcome";
import type { InstallResult } from "../generated/InstallResult";
import { must } from "./a4-fixtures";
import { HELLO, conn, push, settle } from "./harness";
import {
  COPY,
  HS,
  HS_SHOWN,
  type Setup9,
  button,
  buttons,
  chatPane,
  click,
  install,
  key,
  o9Info,
  open9,
  plainText,
  sent,
  text,
  useO9Env,
  wsNote,
} from "./o9-fixtures";

useO9Env();

const PREPARING = {
  chats: [o9Info("c1", { workspaceState: "preparing" }), o9Info("c3")],
};

function header(): HTMLElement {
  return must(chatPane().querySelector<HTMLElement>("header"));
}

function outcome(): string {
  return text(header().querySelector(".ws-install"));
}

function files(n: number) {
  return Array.from({ length: n }, (_, i) => ({
    path: `f${String(i)}.txt`,
    status: "modified" as const,
  }));
}

async function details(
  s: Setup9,
  o: Parameters<typeof wsNote>[1],
): Promise<HTMLElement> {
  await push(s, [wsNote("c1", o)]);
  const closed = buttons(header(), "Details")[0];
  if (closed !== undefined) {
    await click(closed);
  }
  return must(header().querySelector<HTMLElement>(".ws-details"));
}

function ignored(o: Partial<IgnoredCopyReport>): IgnoredCopyReport {
  return {
    copied: 0,
    bytes: 0,
    held: false,
    timedOut: false,
    listFailed: false,
    skipped: [],
    capSkipped: 0,
    more: 0,
    ...o,
  };
}

function report(o: Partial<IgnoredCopyReport>) {
  return {
    report: {
      copied: 0,
      deleted: 0,
      bytes: 0,
      skipped: [],
      ignored: ignored(o),
    },
  };
}

const MB = 1024 * 1024;

describe("I1: installing", () => {
  test("T-O9-120 the header says so, and Stop and Esc each send one chat.cancel", async () => {
    const s = await open9(PREPARING);
    await push(s, [wsNote("c1", { state: "preparing", stage: "installing" })]);
    expect(text(header())).toContain(COPY.I1);
    const stop = () => button(header(), COPY.I2);
    const d = s.fr.hold("chat.cancel");
    await click(stop());
    expect(stop().disabled).toBe(true);
    await click(stop());
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toEqual([{ chatId: "c1" }]);
    d.resolve({});
    await settle();
    expect(stop().disabled).toBe(false);
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toEqual([
      { chatId: "c1" },
      { chatId: "c1" },
    ]);
    await push(s, [conn("reconnecting")]);
    expect(stop().disabled).toBe(true);
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toHaveLength(2);
    await push(s, [conn("connected", { daemon: HELLO, notice: null })]);
    await push(s, [wsNote("c1", { state: "ready", install: install() })]);
    expect(text(header())).not.toContain(COPY.I1);
    expect(buttons(header(), COPY.I2)).toEqual([]);
  });

  test("T-O9-120 before the install stage there is no Stop install", async () => {
    const s = await open9(PREPARING);
    await push(s, [wsNote("c1", { state: "preparing" })]);
    expect(text(header())).not.toContain(COPY.I1);
    expect(buttons(header(), COPY.I2)).toEqual([]);
    await key("Escape", document.body);
    expect(sent(s, "chat.cancel")).toEqual([]);
  });
});

describe("I2: how it ended", () => {
  const goesOn = (line: string) => `${line} ${COPY.I4}`;
  const cannot = goesOn(COPY.I3.couldNotStart);
  const rows: [string, Partial<InstallResult>, string][] = [
    ["3 files", { changed: files(3) }, COPY.I3.changed("3")],
    [
      "2 files and 5 not listed",
      { changed: files(2), changedMore: 5 },
      COPY.I3.changed("7"),
    ],
    ["1 file", { changed: files(1) }, COPY.I3.changedOne],
    ["no files", {}, COPY.I3.ran],
    ["failed", { outcome: "failed", exitCode: 1 }, goesOn(COPY.I3.failed("1"))],
    ["timed out", { outcome: "timedOut" }, goesOn(COPY.I3.timedOut)],
    ...(
      ["keysUnreadable", "commandTooLong", "noShell", "launchFailed"] as const
    ).map((reason): [string, Partial<InstallResult>, string] => [
      reason,
      { outcome: "couldNotStart", reason },
      cannot,
    ]),
    ["stopped", { outcome: "stopped" }, goesOn(COPY.I3.stopped)],
    ["cut off", { outcome: "cutOff" }, goesOn(COPY.I3.cutOff)],
    [
      "jobNotEmpty",
      { outcome: "failed", reason: "jobNotEmpty", exitCode: 0 },
      goesOn(COPY.I3.jobNotEmpty),
    ],
    [
      "held settings",
      { outcome: "notRun", reason: "configHeld" },
      goesOn(COPY.I3.configHeld),
    ],
    [
      "Auto",
      { outcome: "notRun", reason: "autoPending" },
      goesOn(COPY.I3.autoPending),
    ],
  ];

  test.each(rows)("T-O9-121 %s", async (_what, r, line) => {
    const s = await open9();
    await push(s, [
      wsNote("c1", {
        install: { ...install(r), output: "ZQ-CANARY" } as InstallResult,
      }),
    ]);
    expect(outcome()).toBe(line);
    await click(button(header(), "Details"));
    expect(document.body.textContent).not.toContain("ZQ-CANARY");
  });

  test("T-O9-121 an unknown outcome gets a general line, then I-4", async () => {
    const s = await open9();
    await push(s, [
      wsNote("c1", {
        install: install({ outcome: "weird" as InstallOutcome }),
      }),
    ]);
    expect(outcome()).not.toContain("weird");
    expect(outcome().endsWith(COPY.I4)).toBe(true);
    expect(outcome().replace(COPY.I4, "")).toMatch(/\w/);
  });

  test("T-O9-121 in a failed workspace I-4 is left out and the workspace's own line stays", async () => {
    const s = await open9();
    for (const [r, line] of [
      [
        install({ outcome: "failed", reason: "jobNotEmpty", exitCode: 0 }),
        COPY.I3.jobNotEmpty,
      ],
      [install(), COPY.I3.ran],
    ] as const) {
      await push(s, [
        wsNote("c1", {
          state: "failed",
          message: `svapna couldn't finish ${HS}`,
          install: r,
        }),
      ]);
      expect(outcome()).toBe(line);
      expect(text(header())).not.toContain(COPY.I4);
      expect(text(header())).toContain(`svapna couldn't finish ${HS_SHOWN}`);
    }
  });
});

describe("I3, I4: the details", () => {
  test("T-O9-122 what the install changed, what svapna put back, and the flags", async () => {
    const s = await open9();
    const passed = await details(s, {
      install: install({
        changed: [...files(2), { path: HS, status: "added" }],
        changedMore: 12,
        flags: ["nestedRepoSkipped", "copiedPathLeftOut"],
      }),
    });
    expect(text(passed)).toContain(
      `${COPY.I7[0]}f0.txtf1.txt${HS_SHOWN}${COPY.I5.more("12")}`,
    );
    expect(text(passed)).not.toContain(COPY.I7[1]);
    expect(text(passed)).toContain(
      `svapna left out a nested repository; ${COPY.I11}`,
    );
    plainText(passed);
    const failed = await details(s, {
      install: install({
        outcome: "failed",
        exitCode: 2,
        reset: files(2),
        resetMore: 1,
      }),
    });
    expect(text(failed)).toContain(
      `${COPY.I7[1]}f0.txtf1.txt${COPY.I5.more("1")}`,
    );
    expect(text(failed)).not.toContain(COPY.I7[0]);
  });

  test("T-O9-123 the ignored files copied, each skip with its reason, and the counts", async () => {
    const s = await open9();
    const skipped: CopySkip[] = [
      { path: "big.bin", reason: "sizeCap" },
      { path: "many/", reason: "countCap", files: 25000 },
      { path: "x", reason: "notIgnored" },
      { path: "y", reason: "copyStopped" },
      { path: "locked.db", reason: "ioError" },
      { path: HS, reason: "link" },
    ];
    const d = await details(
      s,
      report({
        copied: 2,
        bytes: 3.5 * MB,
        timedOut: true,
        skipped,
        capSkipped: 4,
        more: 6,
      }),
    );
    expect(text(d)).toContain(COPY.I5.copied("2", "3.5 MB"));
    expect(text(d)).toContain(COPY.I9);
    expect(Array.from(d.querySelectorAll("li")).map((l) => text(l))).toEqual([
      `big.bin (${COPY.I6.sizeCap})`,
      `many/ (${COPY.I6.countCap})`,
      `x (${COPY.I6.notIgnored})`,
      `y (${COPY.I6.copyStopped})`,
      `locked.db (${COPY.I6.ioError})`,
      `${HS_SHOWN} (a link)`,
    ]);
    expect(text(d)).toContain(COPY.I8("4"));
    expect(text(d)).toContain(COPY.I5.more("6"));
    plainText(d);
  });

  test("T-O9-123 a skip with an unknown reason gets a general line", async () => {
    const s = await open9();
    const d = await details(
      s,
      report({
        skipped: [{ path: "z", reason: "weird" as CopySkip["reason"] }],
      }),
    );
    const line = text(d.querySelector("li"));
    expect(line).not.toContain("weird");
    expect(line.replace(/^z/, "")).toMatch(/\w/);
  });

  test("T-O9-123 held shows only its line, and a failed listing replaces the count", async () => {
    const s = await open9();
    const heldNow = await details(s, report({ held: true }));
    expect(text(heldNow)).toContain(COPY.I5.held);
    expect(heldNow.querySelectorAll("li")).toHaveLength(0);
    expect(text(heldNow)).not.toMatch(/ignored files? copied/);
    const failed = await details(s, report({ listFailed: true }));
    expect(text(failed)).toContain(COPY.I10);
    expect(text(failed)).not.toMatch(/ignored files? copied/);
  });

  test("T-O9-129 the counted lines have a singular form at exactly 1", async () => {
    const s = await open9();
    const one = await details(
      s,
      report({ copied: 1, bytes: 2048, capSkipped: 1, more: 1 }),
    );
    expect(text(one)).toContain(COPY.I5.copiedOne("2.0 KB"));
    expect(text(one)).toContain(COPY.I8one);
    expect(text(one)).toContain(COPY.I5.more("1"));
    const two = await details(
      s,
      report({ copied: 2, bytes: 2048, capSkipped: 2, more: 2 }),
    );
    expect(text(two)).toContain(COPY.I5.copied("2", "2.0 KB"));
    expect(text(two)).toContain(COPY.I8("2"));
    expect(text(two)).toContain(COPY.I5.more("2"));
  });
});
