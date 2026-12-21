// @vitest-environment jsdom
// O9a: the held-config card and its line under the status line (o9-app-tests.md T-O9-33 to 41).
import { describe, expect, test } from "vitest";
import type { ConfigProblemKind } from "../generated/ConfigProblemKind";
import type { ProjectConfigStatusParams } from "../generated/ProjectConfigStatusParams";
import { before, must, rulesStatus } from "./a4-fixtures";
import { conn, ev, note, push, rpcError, settle } from "./harness";
import {
  CFG_A,
  COPY,
  F2,
  HB,
  HC,
  HS,
  HS_SHOWN,
  type Setup9,
  button,
  buttons,
  cfgStatus,
  change,
  chatPane,
  click,
  held,
  heldLines,
  key,
  next,
  nothingWritten,
  open9,
  openPage,
  page,
  plainText,
  sent,
  status,
  text,
  useO9Env,
} from "./o9-fixtures";

useO9Env();

// The daemon now holds p2: its next `get` says the same as the push.
async function hold(
  s: Setup9,
  state: ProjectConfigStatusParams["state"],
  o: Partial<ProjectConfigStatusParams> = {},
): Promise<void> {
  const now = status("p2", state, { hash: HB, ...o });
  s.srv.configs.p2 = {
    status: now,
    config: state === "unreadable" ? null : CFG_A,
  };
  await push(s, [note("projectConfig.status", now)]);
}

function ack(root: ParentNode = page()): HTMLButtonElement {
  return button(must(held(root)), COPY.H5);
}

function lines(root: ParentNode = page()): string[] {
  return Array.from(
    must(held(root)).querySelectorAll(".held-changes > li"),
  ).map((l) => text(l));
}

function composerBox(): Element {
  return must(document.querySelector(".composer textarea"));
}

function wholeCheck(
  check: string,
  kind: "added" | "removed",
  values: [string, string, string],
) {
  return ["command", "folder", "timeoutMinutes"].map((attribute, i) =>
    change({
      check,
      change: kind,
      attribute,
      [kind === "added" ? "after" : "before"]: values[i],
    }),
  );
}

describe("H1, H2: where it shows", () => {
  test("T-O9-33 the card comes from a status or a get, and an ok status clears it everywhere", async () => {
    const s = await open9({ open: "c3" });
    await hold(s, "changedOutside");
    expect(held(chatPane())).not.toBeNull();
    expect(heldLines()).toHaveLength(1);
    await openPage("beta");
    expect(held()).not.toBeNull();
    await hold(s, "ok");
    expect(document.querySelector(".held-config")).toBeNull();
    next();
    await open9({
      configure: (_fr, srv) => {
        srv.configs.p2 = {
          status: status("p2", "changedOutside", { hash: HB }),
          config: CFG_A,
        };
      },
    });
    await openPage("beta");
    expect(text(held())).toContain(COPY.H1("beta"));
  });

  test("T-O9-34 the card is on the page and above the composer; under the status line each held project has one line", async () => {
    const s = await open9({ open: "c3" });
    await push(s, [rulesStatus("p1", "unreadable", [])]);
    await hold(s, "changedOutside", {
      changes: [
        change({ field: "defaultMode", before: "ask", after: "acceptEdits" }),
      ],
    });
    expect(before(must(held(chatPane())), composerBox())).toBe(true);
    expect(lines(chatPane())).toEqual(["Default mode: Ask → Accept edits"]);
    const line = () => must(heldLines()[0]);
    expect(heldLines()).toHaveLength(1);
    expect(text(line())).toBe(`${COPY.H9[0]("beta")} ${COPY.H10}`);
    expect(line().querySelectorAll("button")).toHaveLength(1);
    expect(line().querySelectorAll("li")).toHaveLength(0);
    const bar = must(document.querySelector("footer.statusbar"));
    expect(before(must(bar.querySelector(".notice.rules")), line())).toBe(true);

    await click(must(document.querySelector('[data-chat="c1"] .chat-row')));
    expect(held(chatPane())).toBeNull();
    expect(heldLines()).toHaveLength(1);
    await push(s, [
      cfgStatus("p1", "unreadable", { problem: { kind: "syntax" } }),
    ]);
    expect(heldLines().map((l) => text(l))).toEqual([
      `${COPY.H9[0]("beta")} ${COPY.H10}`,
      `${COPY.H9[1]("alpha")} ${COPY.H10}`,
    ]);

    await click(button(line(), COPY.H10));
    expect(text(page().querySelector("h1"))).toBe(COPY.S1("beta"));
    expect(before(must(held()), must(page().querySelector("h2")))).toBe(true);
    expect(heldLines()).toHaveLength(2);
    nothingWritten(s);
  });

  test("T-O9-34 a gate that stopped on the settings leaves the card above that chat's composer", async () => {
    const s = await open9({ open: "c3" });
    await hold(s, "changedOutside");
    await push(s, [
      ev("c3", 17, {
        type: "toolCall",
        messageId: "m3",
        partIndex: 0,
        callId: "k9",
        name: "finish_task",
        args: { summary: "done" },
      }),
      ev("c3", 18, {
        type: "toolResult",
        callId: "k9",
        name: "finish_task",
        outcome: "error",
        display: "the project's settings wait for the user",
      }),
      ev("c3", 19, { type: "taskState", taskId: "t1", state: "waiting" }),
    ]);
    expect(before(must(held(chatPane())), composerBox())).toBe(true);
  });
});

describe("H3: changed outside", () => {
  test("T-O9-35 each change is one line by label, and an added or removed check is shown whole", async () => {
    const s = await open9();
    await hold(s, "changedOutside", {
      changes: [
        change({
          check: "unit",
          attribute: "command",
          before: "pnpm test",
          after: "pnpm test --watch=false",
        }),
        ...wholeCheck("lint", "added", ["pnpm lint", "tools", "15"]),
        ...wholeCheck("e2e", "removed", ["pnpm e2e", "web", "20"]),
        change({ attribute: "order", before: "unit\na", after: "a\nunit" }),
        change({
          field: "constraint",
          check: "types",
          attribute: "timeoutMinutes",
          before: "10",
          after: "30",
        }),
        change({ field: "criteria", before: "a", after: "b" }),
        change({ field: "testFiles", change: "added", after: "tests/**" }),
        change({
          field: "criticalPaths",
          change: "removed",
          before: "auth/**",
        }),
        change({ field: "install", before: "", after: "npm ci" }),
        change({ field: "defaultMode", before: "ask", after: "auto" }),
        change({ field: "gateRetries", before: "2", after: "0" }),
        change({ field: "escalation", before: "ask", after: "showPlan" }),
        change({ field: "reviewMinimum", before: "inspect", after: "auto" }),
      ],
    });
    await openPage("beta");
    expect(text(held())).toContain(COPY.H1("beta"));
    expect(lines()).toEqual([
      "unit: Command pnpm test → pnpm test --watch=false",
      "Added Test: lintCommand: pnpm lintFolder: toolsTime limit (minutes): 15",
      "Removed Test: e2eCommand: pnpm e2eFolder: webTime limit (minutes): 20",
      COPY.H2order,
      "types: Time limit (minutes) 10 → 30",
      "Completion criteria: a → b",
      "Added Test files: tests/**",
      "Removed Critical paths: auth/**",
      "Install command: → npm ci",
      "Default mode: Ask → Auto",
      "Gate retries: 2 → 0",
      `When checks keep failing: ${COPY.S26[0]} → ${COPY.S26[1]}`,
      `Review minimum: ${COPY.S19[2]} → ${COPY.S19[0]}`,
    ]);
  });

  test("T-O9-35 two checks added one after the other stay two", async () => {
    const s = await open9();
    await hold(s, "changedOutside", {
      changes: ["a", "b"].flatMap((n) =>
        wholeCheck(n, "added", ["x", ".", "1"]),
      ),
    });
    await openPage("beta");
    expect(lines()).toEqual([
      "Added Test: aCommand: xFolder: .Time limit (minutes): 1",
      "Added Test: bCommand: xFolder: .Time limit (minutes): 1",
    ]);
  });

  test("T-O9-35 a hostile name, command or value shows escaped", async () => {
    const s = await open9();
    await hold(s, "changedOutside", {
      changes: [
        change({ check: HS, change: "added", attribute: "command", after: HS }),
        change({ check: HS, attribute: "folder", before: HS, after: HS }),
        change({ field: "criteria", before: HS, after: HS }),
        change({ field: "testFiles", change: "added", after: HS }),
        change({ field: "install", before: HS, after: HS }),
      ],
    });
    await openPage("beta");
    expect(lines()).toEqual([
      `Added Test: ${HS_SHOWN}Command: ${HS_SHOWN}`,
      `${HS_SHOWN}: Folder ${HS_SHOWN} → ${HS_SHOWN}`,
      `Completion criteria: ${HS_SHOWN} → ${HS_SHOWN}`,
      `Added Test files: ${HS_SHOWN}`,
      `Install command: ${HS_SHOWN} → ${HS_SHOWN}`,
    ]);
    plainText(must(held()));
  });

  test("T-O9-36 with no changes the card says only comments or formatting changed", async () => {
    const s = await open9();
    await hold(s, "changedOutside");
    await openPage("beta");
    expect(text(held())).toBe(`${COPY.H1("beta")}${COPY.H4}${COPY.H5}`);
    expect(ack().disabled).toBe(false);
  });

  test("T-O9-37 Acknowledge sends the hash shown, once, from the click", async () => {
    const s = await open9({ open: "c3" });
    await hold(s, "changedOutside");
    nothingWritten(s);
    const d = s.fr.hold("projectConfig.acknowledge");
    await click(ack(chatPane()));
    expect(ack(chatPane()).disabled).toBe(true);
    await click(ack(chatPane()));
    expect(sent(s, "projectConfig.acknowledge")).toEqual([
      { projectId: "p2", hash: HB },
    ]);
    d.resolve({});
    await settle();
    await hold(s, "ok");
    expect(document.querySelector(".held-config")).toBeNull();
    await hold(s, "changedOutside", { hash: HC });
    await push(s, [conn("reconnecting")]);
    expect(ack(chatPane()).disabled).toBe(true);
  });

  test("T-O9-38 a stale acknowledgement waits for the newer changes", async () => {
    const s = await open9();
    await hold(s, "changedOutside");
    await openPage("beta");
    s.fr.on("projectConfig.acknowledge", () => {
      throw rpcError(-32602, "hashMismatch");
    });
    await click(ack());
    expect(ack().disabled).toBe(true);
    expect(text(held())).toContain(COPY.H6);
    await hold(s, "changedOutside", {
      hash: HC,
      changes: [change({ field: "gateRetries", before: "2", after: "3" })],
    });
    expect(lines()).toEqual(["Gate retries: 2 → 3"]);
    expect(ack().disabled).toBe(false);
    expect(text(held())).not.toContain(COPY.H6);
    await click(ack());
    expect(sent(s, "projectConfig.acknowledge").map((p) => p.hash)).toEqual([
      HB,
      HC,
    ]);
  });

  test("T-O9-38 a newer status that beat the refusal leaves Acknowledge enabled", async () => {
    const s = await open9();
    await hold(s, "changedOutside");
    await openPage("beta");
    const d = s.fr.hold("projectConfig.acknowledge");
    await click(ack());
    await hold(s, "changedOutside", { hash: HC });
    d.reject(rpcError(-32602, "hashMismatch"));
    await settle();
    expect(ack().disabled).toBe(false);
    expect(text(held())).not.toContain(COPY.H6);
  });

  test("T-O9-39 configUnreadable fetches the config again and shows the unreadable card", async () => {
    const s = await open9({ open: "c3" });
    await hold(s, "changedOutside");
    s.srv.configs.p2 = {
      status: status("p2", "unreadable", { problem: { kind: "locked" } }),
      config: null,
    };
    s.fr.on("projectConfig.acknowledge", () => {
      throw rpcError(-32602, "configUnreadable");
    });
    await click(ack(chatPane()));
    expect(sent(s, "projectConfig.get")).toEqual([{ projectId: "p2" }]);
    expect(text(held(chatPane()))).toContain(
      COPY.H7("beta", F2, COPY.H8.locked),
    );
    expect(buttons(must(held(chatPane())), COPY.H5)).toEqual([]);
  });
});

describe("H4, H5", () => {
  test("T-O9-40 the unreadable card names the problem and the file, with a copy button and no Acknowledge", async () => {
    const s = await open9();
    await openPage("beta");
    const show = async (
      kind: ConfigProblemKind,
      name: string | null = null,
    ): Promise<string> => {
      await hold(s, "unreadable", {
        hash: null,
        problem: { kind, field: name },
      });
      const c = must(held());
      expect(buttons(c, COPY.H5)).toEqual([]);
      expect(buttons(c, "Copy")).toHaveLength(1);
      plainText(c);
      return text(c);
    };
    for (const kind of [
      "syntax",
      "notUtf8",
      "empty",
      "version",
      "tooLarge",
      "locked",
      "io",
    ] as const) {
      expect(await show(kind)).toContain(COPY.H7("beta", F2, COPY.H8[kind]));
    }
    for (const [kind, name, shown] of [
      ["wrongType", "gateRetries", "gateRetries"],
      ["invalidValue", "test[1].command", "test[1].command"],
      ["invalidValue", HS, HS_SHOWN],
    ] as const) {
      expect(await show(kind, name)).toContain(
        COPY.H7("beta", F2, `${shown} ${COPY.H8[kind]}`),
      );
    }
  });

  test("T-O9-40 an unknown problem gets a general line", async () => {
    const s = await open9();
    await openPage("beta");
    await hold(s, "unreadable", {
      problem: { kind: "weird" as ConfigProblemKind },
    });
    expect(text(held())).not.toContain("weird");
    expect(text(held())).toMatch(
      /p2\.config\.toml: \w[^.]*\. Until it's fixed/,
    );
  });

  test("T-O9-41 the card answers to its buttons only and carries no accent", async () => {
    const s = await open9({ open: "c3" });
    await hold(s, "changedOutside");
    for (const k of ["y", "a", "n", "t", "Enter"]) {
      await key(k, document.body);
    }
    nothingWritten(s);
    const c = must(held(chatPane()));
    expect(c.className).toBe("notice held-config");
    expect(c.closest("[data-ask-live]")).toBeNull();
    expect(c.querySelector(".primary")).toBeNull();
  });
});
