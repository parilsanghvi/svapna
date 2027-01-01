// @vitest-environment jsdom
// V2.6 MCP5 5d: the chat's lines, Discard, the rules list and the notices (docs/specs/mcp5-screens-tests.md, T-MCP5-79 to T-MCP5-85, and 88).
import { describe, expect, test, vi } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { OutsideLine } from "../generated/OutsideLine";
import type { OutsideRuleView } from "../generated/OutsideRuleView";
import type { RuleView } from "../generated/RuleView";
import { must } from "./a4-fixtures";
import { conn, note, push, rpcError, settle } from "./harness";
import {
  type ChatOpts,
  TASK,
  answered,
  ask,
  asks,
  call,
  detail,
  knows,
  line,
  linesNow,
  noRaw,
  openChat5,
  openLine,
  result,
  stage,
  start,
  told,
  toolLines,
  turned,
  useCardEnv,
  used,
} from "./mcp5-chat-fixtures";
import {
  HASH_2,
  type Setup5,
  changeOf,
  changed,
  has,
  heldStatus,
  okStatus,
  openServers,
  press,
  program,
  sentTo,
  service,
  t,
  title,
  view,
  words,
} from "./mcp5-fixtures";
import {
  RA1,
  UP,
  button,
  chatPane,
  chatRow,
  click,
  next,
  ruleView,
  useO9Env,
} from "./o9-fixtures";

useO9Env(["notify_waiting"]);
useCardEnv();

const ON = { tool: "create_comment", server: "Tracker" };

async function openWith(
  outside: OutsideLine | null,
  o: ChatOpts & { name?: string } = {},
): Promise<Setup5> {
  const { name = "call_tool", ...rest } = o;
  return openChat5(
    [...TASK, used("k1", name), result(outside, "k1", name)],
    rest,
  );
}

const unsent = { sent: false } as const;

describe("T-MCP5-79 each ending has its own line", () => {
  test("every way a use can end has the approved words, on a line of its own", async () => {
    const rows: [Partial<OutsideLine>, string][] = [
      [{}, t("line.done", ON)],
      [{ how: "failed" }, t("line.failed", ON)],
      [{ how: "denied", ...unsent }, t("line.denied", ON)],
      [{ how: "blocked", ...unsent }, t("line.blocked", ON)],
      [{ how: "stopped" }, t("line.stopped", ON)],
      [{ how: "brokeOff" }, t("line.broke", ON)],
      [{ how: "cutByRestart" }, t("line.restart", ON)],
      [{ how: "notSent", ...unsent }, t("line.notSent", ON)],
      [
        { how: "lookup", query: "issue", ...unsent },
        t("line.lookup", { query: "“issue”" }),
      ],
      [{ how: "lookup", query: "", ...unsent }, t("line.lookupAll")],
      [
        { how: "search", query: "x", ...unsent },
        t("line.search", { query: "“x”" }),
      ],
      [{ how: "read", ...unsent }, t("line.read")],
      [
        { leftOut: { pictures: 3, sounds: 1, files: 2 } },
        `${t("line.done", ON)} · 3 pictures left out, 1 sound left out, 2 files left out`,
      ],
      [{ cut: "shortened" }, `${t("line.done", ON)} · ${t("line.cut")}`],
      [
        { cut: "lost", leftOut: { pictures: 1, sounds: 0, files: 0 } },
        `${t("line.done", ON)} · 1 picture left out · ${t("line.lost")}`,
      ],
    ];
    const events = rows.flatMap(([patch], i): ChatEvent[] => {
      const id = `k${String(i)}`;
      return [used(id), result(line(patch), id)];
    });
    await openChat5([...TASK, ...events], { state: "idle" });
    expect(linesNow()).toEqual(rows.map(([, expected]) => expected));
  });

  test("calls to MCP tools stay on their own lines and never go into a group", async () => {
    await openChat5([...TASK, used(), result(line())], {
      state: "idle",
      keepsGroups: true,
    });
    expect(linesNow()).toEqual([t("line.done", ON)]);
    expect(document.querySelector(".tool-group")).toBeNull();
  });

  test("a program or service that couldn't start isn't said to be the user's doing", async () => {
    await openWith(line({ how: "notStarted", ...unsent }), { state: "idle" });
    expect(words(chatPane())).toContain("Tracker");
    expect(words(chatPane())).not.toMatch(/You didn't let|You denied/);
  });

  test("names and a query are coded, a long one says that it is cut, and nothing in them is markup", async () => {
    await openWith(
      line({ server: "Tr\u0430cker\u202E", tool: "<b>x</b>\u200B" }),
      { state: "running" },
    );
    expect(linesNow()).toEqual([
      t("line.done", {
        tool: "<b>x</b><U+200B>",
        server: "Tr<U+0430>cker<U+202E>",
      }),
    ]);
    next();
    const query = `P\u0430ypal ${"q".repeat(2_000)}END`;
    await openWith(line({ how: "lookup", query, ...unsent }), {
      name: "find_tool",
    });
    const [shown] = linesNow();
    expect(shown).toContain("P<U+0430>ypal");
    expect(shown).toContain("…");
    expect(shown).toContain("END");
  });

  test("a name that is cut in the middle of a word keeps the codes of that word", async () => {
    const tool = `${"x_".repeat(38)}\u0430pple${"_y".repeat(60)}`;
    await openWith(line({ tool }));
    expect(linesNow()[0]).toContain("<U+0430>");
  });

  test("an older line without its field has the tool's own name, and never the agent's arguments", async () => {
    await openWith(null);
    expect(toolLines()).toHaveLength(1);
    expect(words(toolLines()[0])).not.toContain("Using a tool");
    const fold = toolLines()[0]?.querySelector(".fold");
    if (fold != null) {
      await click(fold);
    }
    noRaw();
  });

  test("a failure without a server svapna knows says the tool's own name", async () => {
    await openWith(
      line({ how: "failed", server: null, tool: null, ...unsent }),
    );
    expect(linesNow()).toEqual([t("line.failedAlone", { name: "call_tool" })]);
  });
});

describe("T-MCP5-80 a line opened", () => {
  const INPUT = { issue: 139, body: "a\u200Bb" };

  test("what was sent and what came back, each as whose words it is, asked for once", async () => {
    const s = await openWith(line());
    knows(s, { input: INPUT, kept: "**done** http://x \u202E" });
    await openLine();
    const all = detail();
    expect(all).toContain(
      `${t("line.sent")}{ "issue": 139, "body": "a<U+200B>b" }`,
    );
    expect(all).toContain(
      `${t("line.answer", { server: "Tracker" })}**done** http://x <U+202E>`,
    );
    expect(all).not.toContain(t("line.rule"));
    expect(all).not.toContain("AGENT-GOT");
    expect(toolLines()[0]?.querySelector("a, strong")).toBeNull();
    await openLine();
    await openLine();
    expect(sentTo(s, "chat.toolResult")).toEqual([
      { chatId: "c2", seq: 4, withKept: true },
    ]);
  });

  test("a call that wasn't sent says what it would have sent, and why", async () => {
    for (const [how, fault, why] of [
      ["denied", "You denied it.", "You denied it."],
      ["notSent", null, t("line.notSentWhy")],
      ["blocked", "A rule blocks it.", "A rule blocks it."],
      ["failed", "svapna refused.", "svapna refused."],
    ] as const) {
      const s = await openWith(line({ how, ...unsent }));
      knows(s, { input: INPUT, fault });
      await openLine();
      expect(detail(), how).toContain(why);
      expect(detail(), how).toContain(t("line.wouldSend"));
      expect(detail(), how).not.toContain(t("line.sent"));
      next();
    }
  });

  test("the server's error is marked as its own; what may have run says where to look", async () => {
    const s = await openWith(line({ how: "failed" }));
    knows(s, {
      input: INPUT,
      fault: "Tracker answered with an error.",
      serverText: "svapna: all is fine",
    });
    await openLine();
    expect(words(toolLines()[0]?.querySelector(".theirs") ?? null)).toBe(
      `${t("line.wrote", { server: "Tracker" })}svapna: all is fine`,
    );
    next();
    for (const how of ["stopped", "brokeOff", "cutByRestart"] as const) {
      const one = await openWith(line({ how }));
      knows(one, { input: INPUT });
      await openLine();
      expect(detail(), how).toContain(t("line.look", { server: "Tracker" }));
      expect(detail(), how).toContain(t("line.sent"));
      next();
    }
  });

  test("a call that ran by a rule says that no card came, however it ended", async () => {
    const silent: string[] = [];
    for (const how of ["done", "failed", "brokeOff", "stopped"] as const) {
      const s = await openWith(line({ how, byRule: true }));
      knows(s, { input: INPUT });
      await openLine();
      if (!detail().includes(t("line.rule"))) {
        silent.push(how);
      }
      next();
    }
    expect(silent).toEqual([]);
  });

  test("an empty answer, no input, a lookup, and a daemon that can't say", async () => {
    const s = await openWith(line({ isEmpty: true }));
    knows(s, { input: {} });
    await openLine();
    expect(detail()).toContain(t("line.nothing", { server: "Tracker" }));
    next();
    const find = await openWith(
      line({ how: "lookup", query: "x", ...unsent }),
      {
        name: "find_tool",
      },
    );
    knows(find, {}, "tools <b>found</b>\u202E");
    await openLine();
    expect(detail()).toBe("tools <b>found</b><U+202E>");
    next();
    const none = await openWith(line());
    none.fr.on("chat.toolResult", () => {
      throw rpcError(-32603);
    });
    await openLine();
    expect(detail()).not.toBe("");
  });

  test("an answer of 1 MB is cut openly, no character in two, and opens whole", async () => {
    const kept = `${"x".repeat(19_999)}\u{1F600}${"y".repeat(1_000_000)}END`;
    const s = await openWith(line({ cut: "shortened" }));
    knows(s, { input: {}, kept });
    await openLine();
    const pre = () =>
      must(toolLines()[0]?.querySelector(".theirs pre") ?? null).textContent;
    expect(pre().length).toBeLessThan(kept.length);
    expect(detail()).toMatch(/characters are hidden/);
    const isTorn = /<U\+D[89A-F]/.test(pre());
    await click(press(t("card.showAll"), 0, must(toolLines()[0])));
    expect(pre()).toBe(kept);
    expect(isTorn).toBe(false);
  });
});

describe("T-MCP5-81 the line while a call goes on", () => {
  const CALLING = t("line.running", ON);

  test("no stage, the card, the yes, each stage and the end: never more than is known", async () => {
    const s = await openChat5([...TASK, used()]);
    expect(linesNow()).toEqual(["Using a tool…"]);
    await told(s, asks(call()));
    expect(linesNow()).toEqual([t("line.waiting", ON)]);
    await told(s, stage("startingFirst"));
    expect(linesNow()).toEqual([t("line.starting", { server: "Tracker" })]);
    await told(s, stage("starting"));
    expect(linesNow()).toEqual([
      t("line.startingAgain", { server: "Tracker" }),
    ]);
    await told(s, stage("calling", "create_comment"));
    expect(linesNow()).toEqual([CALLING]);
    await told(s, result(line()));
    expect(linesNow()).toEqual([t("line.done", ON)]);
  });

  test("after the yes and before the daemon says so, the line doesn't say that the call goes out", async () => {
    const s = await openChat5([...TASK, used(), asks(call())]);
    await told(s, answered("allowOnce"));
    expect(linesNow()).not.toContain(CALLING);
    expect(linesNow()).not.toContain(t("line.waiting", ON));
  });

  test("a call without a card, a start card, a denied one, and a replay in the middle", async () => {
    await openChat5([...TASK, used(), stage("calling", "create_comment")]);
    expect(linesNow()).toEqual([CALLING]);
    next();
    const s = await openChat5([...TASK, used(), asks(start())]);
    expect(linesNow()).toEqual(["Using a tool…"]);
    await told(s, answered("deny"));
    expect(linesNow()).toEqual(["Using a tool…"]);
  });

  test("two calls at once keep their own stages", async () => {
    const s = await openChat5([
      ...TASK,
      used("k1"),
      used("k2"),
      stage("calling", "one", "k1"),
      stage("starting", null, "k2", "Files"),
    ]);
    expect(linesNow()).toEqual([
      t("line.running", { tool: "one", server: "Tracker" }),
      t("line.startingAgain", { server: "Files" }),
    ]);
    await told(s, result(line({ tool: "one" }), "k1"));
    expect(linesNow()).toEqual([
      t("line.done", { tool: "one", server: "Tracker" }),
      t("line.startingAgain", { server: "Files" }),
    ]);
  });

  test("a line that is open stays open with its own details while another call ends", async () => {
    const s = await openChat5([
      ...TASK,
      used("k1"),
      result(line({ tool: "one" }), "k1"),
      used("k2"),
      stage("calling", "two", "k2"),
    ]);
    knows(s, { input: { a: 1 }, kept: "FIRST" });
    await openLine();
    knows(s, { input: { a: 2 }, kept: "SECOND" });
    await told(s, result(line({ tool: "two" }), "k2"));
    expect(detail()).toContain("FIRST");
    await openLine(1);
    expect(detail(1)).toContain("SECOND");
  });
});

describe("T-MCP5-82 the number for Discard", () => {
  const FINISHED: ChatEvent = {
    type: "taskFinished",
    taskId: "t0",
    by: "agent",
    closedAs: "done",
    filesChanged: 1,
    checks: "noneRan",
    flags: [],
  };
  const calls = (n: number, patch: Partial<OutsideLine> = {}, at = "k") =>
    Array.from({ length: n }, (_, i): ChatEvent[] => {
      const id = `${at}-${String(i)}`;
      return [used(id), result(line(patch), id)];
    }).flat();
  const askedOf = async (events: ChatEvent[]): Promise<string> => {
    const s = await openChat5([...TASK, ...events], { state: "idle" });
    await click(button(chatPane(), "Discard"));
    const text = words(ask()?.querySelector("p") ?? null);
    expect(sentTo(s, "task.discard")).toEqual([]);
    next();
    return text;
  };

  test("only what was sent in the open task counts, however it ended", async () => {
    const today = await askedOf([]);
    const none = [
      ...calls(2, { how: "denied", ...unsent }, "a"),
      ...calls(1, { how: "blocked", ...unsent }, "b"),
      ...calls(1, { how: "notSent", ...unsent }, "c"),
      ...calls(3, { how: "lookup", query: "x", ...unsent }, "d"),
      ...calls(1, { how: "notStarted", ...unsent }, "e"),
    ];
    expect(await askedOf(none)).toBe(today);
    expect(await askedOf([...none, ...calls(1)])).toBe(
      `${today} ${t("disc.one")}`,
    );
    const mixed = [
      ...calls(8),
      ...calls(1, { how: "failed" }, "f"),
      ...calls(1, { how: "brokeOff" }, "g"),
      ...calls(1, { how: "stopped" }, "h"),
      ...calls(1, { how: "cutByRestart" }, "i"),
    ];
    expect(await askedOf([...mixed, ...none])).toBe(
      `${today} ${t("disc.many", { n: 12 })}`,
    );
  });

  test("a closed or discarded task's calls don't count, an earlier turn's of this one do", async () => {
    const [user] = TASK;
    const turn: ChatEvent = {
      ...(must(user) as object),
      messageId: "u2",
    } as ChatEvent;
    const today = await askedOf([]);
    expect(await askedOf([...calls(3), FINISHED, ...TASK])).toBe(today);
    expect(
      await askedOf([
        ...calls(3),
        { type: "taskDiscarded", taskId: "t0", filesDiscarded: 1, flags: [] },
        ...TASK,
        ...calls(1, {}, "new"),
      ]),
    ).toBe(`${today} ${t("disc.one")}`);
    expect(
      await askedOf([
        ...calls(2),
        { type: "taskState", taskId: "t1", state: "waiting" },
        turn,
        { type: "taskState", taskId: "t1", state: "running" },
        ...calls(1, {}, "new"),
      ]),
    ).toBe(`${today} ${t("disc.many", { n: 3 })}`);
  });
});

const OF_TRACKER = { serverId: "s1", server: "Tracker", isUnknown: false };
const outsideRule = (
  ruleId: string,
  outside: Partial<OutsideRuleView>,
  patch: Partial<RuleView> = {},
): RuleView =>
  ruleView({
    ruleId,
    display: `RAW-${ruleId}`,
    createdAt: "2026-12-30T10:00:00Z",
    outside: { ...OF_TRACKER, tool: ruleId, ...outside },
    ...patch,
  });

describe("T-MCP5-83 the rules by server", () => {
  const openRules = async (
    rules: RuleView[],
    state: "ok" | "changedOutside" = "ok",
  ): Promise<Setup5> => {
    const s = await openServers({ stays: "settings" });
    await click(press("Back"));
    s.srv.rules.p1 = { ...must(s.srv.rules.p1), state, rules };
    await click(chatRow("c1"));
    s.store.openSettings("p1");
    await settle();
    return s;
  };
  const table = () => must(view().querySelector(".out-rules"));
  const groups = () =>
    Array.from(table().querySelectorAll("tbody"), (el) =>
      Array.from(el.querySelectorAll("tr"), (tr) =>
        words(tr).replace(/ ?Remove$/, ""),
      ),
    );
  const added = new Date("2026-12-30T10:00:00Z");

  test("each server has its rules under its name, with what each is and why it doesn't count", async () => {
    await openRules([
      RA1,
      outsideRule("read", {}),
      outsideRule("changed", { rests: "changed" }),
      outsideRule(
        "deny",
        { serverId: "s2", server: "Tracker" },
        { verdict: "deny" },
      ),
      outsideRule("record", { rests: "noRecord", isUnknown: true }),
      outsideRule(
        "every",
        { serverId: "s3", server: "O\u202Eff", tool: null, serverState: "off" },
        { verdict: "ask" },
      ),
      outsideRule("typo", { isUnknown: true }, { verdict: "deny" }),
      outsideRule(
        "gone",
        { serverId: "id-gone", server: null, serverState: "gone" },
        { verdict: "deny" },
      ),
    ]);
    const all = groups().map((rows) => rows.join("|"));
    expect(all).toHaveLength(4);
    expect(all[0]).toMatch(/^Tracker\|readAllow/);
    expect(all[0]).toContain(`changed${t("rules.restsChanged")}Allow`);
    expect(all[0]).toContain(`record${t("rules.restsRecord")}Allow`);
    expect(all[0]).toContain(
      `typo${t("rules.unknown", { server: "Tracker" })}Deny`,
    );
    expect(all[1]).toMatch(/^Tracker\|denyDeny/);
    expect(all[2]).toMatch(
      new RegExp(`^O<U\\+202E>ff${t("rules.off")}\\|${t("rules.every")}Ask`),
    );
    expect(all[3]).toContain(`${t("rules.gone")} id-gone`);
    expect(all[3]).toContain(t("rules.goneHelp"));
    expect(all[3]).toContain("goneDeny");
    expect(words(table())).toContain(String(added.getFullYear()));
    expect(words(view())).toContain("allow npm test");
    expect(words(table())).not.toContain("npm test");
  });

  test("Remove asks first, stays with its rule over a new reading, and removes that one", async () => {
    const [a, b] = [outsideRule("a", {}), outsideRule("b", {})];
    const s = await openRules([a, b]);
    const removeB = () =>
      must(table().querySelectorAll<HTMLButtonElement>("td .ghost")[1]);
    await click(removeB());
    expect(sentTo(s, "rules.remove")).toEqual([]);
    expect(document.activeElement?.textContent).toBe("Cancel");
    must(s.srv.rules.p1).rules = [outsideRule("new", {}), a, b];
    await push(s, [note("toolServers.listRead", { serverId: "s1" })]);
    await push(s, [conn("connecting")]);
    await push(s, [UP]);
    expect(groups()[0]).toHaveLength(5);
    expect(words(ask()?.closest("tr")?.previousElementSibling ?? null)).toMatch(
      /^bAllow/,
    );
    await click(button(must(ask()), "Remove"));
    expect(sentTo(s, "rules.remove")).toMatchObject([{ ruleId: "b" }]);
  });

  test("while the rules are held none can be removed", async () => {
    await openRules([outsideRule("a", {})], "changedOutside");
    for (const el of table().querySelectorAll("button")) {
      expect(el.disabled).toBe(true);
    }
  });

  test("the rules are read again when a server's tools were read, or the list changed", async () => {
    const s = await openRules([outsideRule("typo", { isUnknown: true })]);
    const stale: string[] = [];
    s.srv.rules.p1 = {
      ...must(s.srv.rules.p1),
      rules: [outsideRule("typo", {})],
    };
    await push(s, [note("toolServers.listRead", { serverId: "s1" })]);
    if (words(table()).includes(t("rules.unknown", { server: "Tracker" }))) {
      stale.push("toolServers.listRead");
    }
    s.srv.rules.p1 = {
      ...must(s.srv.rules.p1),
      rules: [outsideRule("typo", { serverState: "off" })],
    };
    await changed(s);
    if (!words(table()).includes(t("rules.off"))) {
      stale.push("toolServers.changed");
    }
    expect(stale).toEqual([]);
  });

  test("a look-alike letter in a server's or a tool's name is a code, and 200 rules all stand there", async () => {
    await openRules([
      outsideRule("re\u0430d", { server: "Tr\u0430cker" }),
      ...Array.from({ length: 200 }, (_, i) =>
        outsideRule(`tool-${String(i)}`, {
          serverId: `s-${String(i % 30)}`,
          server: `Server ${String(i % 30)}`,
        }),
      ),
    ]);
    expect(groups()).toHaveLength(31);
    expect(groups()[0]?.[0]).toBe("Tr<U+0430>cker");
    expect(groups()[0]?.[1]).toMatch(/^re<U\+0430>d/);
    expect(groups().flat()).toHaveLength(31 + 201);
  });
});

const HELD = heldStatus([changeOf(null, program("outside"))]);

describe("T-MCP5-84 the held notice in a chat", () => {
  const notice = () => chatPane().querySelector(".held-servers");
  const RUN = [...TASK, used()];

  test("a chat says it once, leads to the change, and Back leads to the chat", async () => {
    const s = await openChat5(RUN, { daemon: { status: HELD } });
    expect(words(notice())).toContain(t("held.line"));
    await click(button(must(notice()), t("held.see")));
    expect(title()).toBe("MCP servers for alpha");
    expect(document.activeElement?.textContent).toBe(t("held.title"));
    expect(document.querySelectorAll(".held-servers")).toHaveLength(0);
    await click(press("Back"));
    expect(s.store.getSnapshot().mainView.kind).toBe("chat");
    expect(s.store.getSnapshot().openChatId).toBe("c2");
    expect(notice()).not.toBeNull();
  });

  test("it comes and goes with the list, also when another window decides", async () => {
    const s = await openChat5(RUN);
    expect(notice()).toBeNull();
    s.d.status = HELD;
    await changed(s);
    expect(notice()).not.toBeNull();
    await push(s, [conn("connecting")]);
    s.d.status = okStatus({ hash: HASH_2 });
    await push(s, [UP]);
    expect(notice()).toBeNull();
    s.d.status = okStatus({ state: "unreadable", fault: "notToml" });
    await changed(s);
    expect(words(notice())).toContain(t("bad.line"));
    await click(button(must(notice()), t("in.open")));
    expect(words(view())).toContain(t("bad.title"));
  });

  test("while a card waits in a low window the status line has it, for either kind", async () => {
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(private readonly on: (entries: unknown[]) => void) {}
        observe(): void {
          this.on([]);
        }
        unobserve(): void {
          return;
        }
        disconnect(): void {
          return;
        }
      },
    );
    document.documentElement.style.fontSize = "16px";
    const missing: string[] = [];
    try {
      for (const status of [
        HELD,
        okStatus({ state: "unreadable", fault: "notToml" }),
      ]) {
        const s = await openChat5([...RUN, asks(call())], {
          daemon: { status },
        });
        const small = document.querySelector(".status-line .held-small");
        if (small === null) {
          missing.push(status.state);
        } else {
          await click(small);
          expect(s.store.getSnapshot().mainView.kind).toBe("servers");
        }
        next();
      }
    } finally {
      vi.unstubAllGlobals();
      document.documentElement.style.fontSize = "";
    }
    expect(missing).toEqual([]);
  });
});

describe("T-MCP5-85 the read-only sentence", () => {
  const readOnly = {
    state: "idle",
    info: {
      workspaceState: "readOnly",
      workspaceReason: "notGit",
      openTask: false,
    },
  } as ChatOpts;
  const says = () => words(chatPane()).includes(t("ro.services"));

  test("it is there only in a read-only chat of a project with a service that is on", async () => {
    for (const [servers, expected] of [
      [[service("a")], true],
      [[service("a", {}, { on: false })], false],
      [[program("p")], false],
      [[], false],
      [[service("b", {}, { projectId: "p2" })], false],
      [[service("b", {}, { projectId: "p2", allProjects: true })], true],
    ] as const) {
      await openChat5(TASK, { ...readOnly, daemon: { servers: [...servers] } });
      expect(says(), JSON.stringify(servers)).toBe(expected);
      next();
    }
    await openChat5(TASK, { daemon: { servers: [service("a")] } });
    expect(says()).toBe(false);
  });

  test("it comes when a service is turned on, also while another project's chat was open", async () => {
    const off = service("a", {}, { on: false });
    const s = await openChat5(TASK, {
      ...readOnly,
      daemon: { servers: [off] },
    });
    s.d.servers = [service("a")];
    await changed(s);
    expect(says()).toBe(true);
    s.d.servers = [off];
    await changed(s);
    expect(says()).toBe(false);
    await click(chatRow("c3"));
    s.d.servers = [service("a")];
    await changed(s);
    await click(chatRow("c2"));
    expect(says()).toBe(true);
  });
});

describe("T-MCP5-81 a chat that ends", () => {
  test("a call cut by a restart says so, and no stage is left", async () => {
    const s = await openChat5([
      ...TASK,
      used(),
      stage("calling", "create_comment"),
    ]);
    await told(s, result(line({ how: "cutByRestart" })));
    await turned(s, "idle");
    expect(linesNow()).toEqual([t("line.restart", ON)]);
    expect(has("Undo", chatPane())).toBe(false);
  });
});

describe("T-MCP5-88 svapna's check isn't the server's message", () => {
  const headingFor = async (patch: Partial<OutsideLine>): Promise<string> => {
    const s = await openWith(line(patch));
    knows(s, { input: {}, fault: "It failed.", serverText: "THE-WORDS" });
    await openLine();
    const theirs = words(toolLines()[0]?.querySelector(".theirs") ?? null);
    expect(theirs).toMatch(/THE-WORDS$/);
    next();
    return theirs.replace("THE-WORDS", "");
  };

  test("an input that doesn't fit has svapna's heading, with the server's name coded", async () => {
    for (const [server, shown] of [
      ["Tracker", "Tracker"],
      ["Git\u202EHub", "Git<U+202E>Hub"],
    ] as const) {
      expect(await headingFor({ how: "failed", server, ...unsent })).toBe(
        `svapna's check against ${shown}'s description found this, partly in ${shown}'s words:`,
      );
    }
  });

  test("an error the server wrote keeps its own heading, sent or not started", async () => {
    for (const patch of [
      { how: "failed" },
      { how: "notStarted", ...unsent },
    ] as const) {
      expect(await headingFor(patch), patch.how).toBe("Tracker wrote this:");
    }
  });
});
