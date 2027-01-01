// @vitest-environment jsdom
// V2.6 MCP6: the lines of a chat that lacked a sign-in (docs/specs/mcp6-sign-in-tests.md, T-MCP6-51).
import { beforeAll, describe, expect, test } from "vitest";
import type { ChatEvent } from "../generated/ChatEvent";
import type { OutsideLine } from "../generated/OutsideLine";
import type { ToolServerFaultKind } from "../generated/ToolServerFaultKind";
import { must } from "./a4-fixtures";
import {
  type ChatOpts,
  TASK,
  detail,
  knows,
  line,
  linesNow,
  openChat5,
  openLine,
  result,
  toolLines,
  useCardEnv,
  used,
} from "./mcp5-chat-fixtures";
import {
  type Setup5,
  press,
  row,
  sentTo,
  service,
  t,
  title,
  view,
  words,
} from "./mcp5-fixtures";
import {
  WIKI,
  approvedWords,
  filledIn,
  needed,
  opened,
  tracker,
  useSignInEnv,
  wiki,
} from "./mcp6-fixtures";
import { buttons, click, useO9Env } from "./o9-fixtures";

useO9Env(["notify_waiting", "open_url"]);
useCardEnv();
useSignInEnv();

let approved: Map<string, string>;
beforeAll(async () => {
  approved = await approvedWords();
});

const ON = { tool: "search_pages", server: WIKI };
const TEAM = { serverId: "wiki", server: WIKI };
const TRACKER = { serverId: "tracker", server: "Acme Tracker" };
const QUERY = "release steps";
const LOOKED = t("line.lookup", { query: `“${QUERY}”` });

interface Row {
  name: string;
  line: Partial<OutsideLine>;
  shown: string;
  isLinked: boolean;
  // `null` where the colour is as today and no case speaks of it.
  isRed: boolean | null;
  // The daemon's sentence for the opened line, by its key.
  says: string;
}

const rows: Row[] = [
  {
    name: "needsSignIn",
    line: { how: "notSent", sent: false, fault: "needsSignIn", signIn: [TEAM] },
    shown: t("line.needsSignIn", ON),
    isLinked: true,
    isRed: true,
    says: "daemon.needsSignIn",
  },
  {
    name: "signInAgain",
    line: { how: "notSent", sent: false, fault: "signInAgain", signIn: [TEAM] },
    shown: t("line.signInAgain", ON),
    isLinked: true,
    isRed: true,
    says: "daemon.signInAgain",
  },
  {
    name: "needsMoreRights",
    line: { how: "failed", fault: "needsMoreRights", signIn: [TEAM] },
    shown: t("line.needsMore", ON),
    isLinked: true,
    isRed: true,
    says: "daemon.needsMoreRights",
  },
  {
    name: "notPermitted",
    line: { how: "failed", fault: "notPermitted" },
    shown: t("line.notPermitted", ON),
    isLinked: false,
    isRed: true,
    says: "daemon.notPermitted",
  },
  {
    name: "failed without a kind",
    line: { how: "failed" },
    shown: "Failed: search_pages on Team wiki",
    isLinked: false,
    isRed: true,
    says: "daemon.signInNotReached",
  },
  {
    name: "notSent without a kind",
    line: { how: "notSent", sent: false },
    shown: t("line.notSent", ON),
    isLinked: false,
    isRed: null,
    says: "Made-up: something changed.",
  },
  {
    name: "a lookup with a query that met one",
    line: { how: "lookup", sent: false, query: QUERY, signIn: [TEAM] },
    shown: `${LOOKED} · ${t("line.lookupSignIn", { server: WIKI })}`,
    isLinked: true,
    isRed: false,
    says: "daemon.needsSignIn",
  },
  {
    name: "a lookup without a query that met two",
    line: { how: "lookup", sent: false, signIn: [TEAM, TRACKER] },
    shown: `${t("line.lookupAll")} · ${t("line.lookupSignIns", { n: 2 })}`,
    isLinked: true,
    isRed: false,
    says: "daemon.needsSignIn",
  },
  {
    name: "a kind the window doesn't know",
    line: { how: "failed", fault: "brandNewKind" as ToolServerFaultKind },
    shown: "Failed: search_pages on Team wiki",
    isLinked: false,
    isRed: true,
    says: "daemon.notPermitted",
  },
];

const isLookup = ({ how }: Partial<OutsideLine>) => how === "lookup";

const use = (patch: Partial<OutsideLine>, id = "k1"): ChatEvent[] => {
  const tool = isLookup(patch) ? "find_tool" : "call_tool";
  const names = isLookup(patch) ? { server: null, tool: null } : ON;
  return [used(id, tool), result(line({ ...names, ...patch }), id, tool)];
};

const openUse = (
  patch: Partial<OutsideLine>,
  o: ChatOpts = {},
): Promise<Setup5> =>
  openChat5([...TASK, ...use(patch)], { state: "idle", ...o });

const links = (at = 0) => buttons(must(toolLines()[at]), t("in.open"));

describe("T-MCP6-51 the lines in a chat", () => {
  test.each(rows)(
    "$name: its words, its colour, its link and what it opens to",
    async ({ line: patch, shown, isLinked, isRed, says }) => {
      const s = await openUse(patch);
      expect(linesNow()).toEqual([shown]);
      const el = must(toolLines()[0]);
      expect(links()).toHaveLength(isLinked ? 1 : 0);
      if (isRed !== null) {
        expect(el.classList.contains("error")).toBe(isRed);
      }
      expect(
        Array.from(el.querySelectorAll(".out-line code"), (one) => words(one)),
      ).toEqual(isLookup(patch) ? [] : ["search_pages"]);
      const sentence = filledIn(approved.get(says) ?? says, { server: WIKI });
      if (isLookup(patch)) {
        knows(s, {}, sentence);
      } else {
        knows(s, { fault: sentence, input: {} });
      }
      await openLine();
      expect(detail()).toContain(sentence);
      expect(el.querySelector(".theirs")).toBeNull();
      expect(detail()).not.toContain(t("line.wrote", { server: WIKI }));
      expect(el.outerHTML).not.toContain("brandNewKind");
    },
  );

  test.each(["needsSignIn", "a lookup with a query that met one"])(
    "two lines of %s stay two lines and never become a group",
    async (name) => {
      const one = must(rows.find((each) => each.name === name));
      await openChat5([...TASK, ...use(one.line), ...use(one.line, "k2")], {
        state: "idle",
        keepsGroups: true,
      });
      expect(linesNow()).toEqual([one.shown, one.shown]);
      expect(links(1)).toHaveLength(1);
      expect(document.querySelector(".tool-group")).toBeNull();
    },
  );

  // The chat belongs to beta, so the page of another project would show.
  const inBeta = (servers = [wiki(needed, { projectId: "p2" })]): ChatOpts => ({
    info: {
      projectId: "p2",
      folder: "C:\\work\\beta",
      projectPath: "C:\\work\\beta",
    },
    daemon: {
      servers: [
        ...Array.from({ length: 30 }, (_, i) =>
          service(`s${String(i)}`, {}, { projectId: "p2" }),
        ),
        { ...tracker, projectId: "p2" },
        ...servers,
      ],
    },
  });
  const scrolled: Element[] = [];
  const watchScroll = () => {
    scrolled.length = 0;
    Element.prototype.scrollIntoView = function (this: Element) {
      scrolled.push(this);
    };
  };
  const nothingElse = (s: Setup5) => {
    expect(opened(s)).toEqual([]);
    expect(sentTo(s, "toolServers.signIn")).toEqual([]);
  };

  test.each([
    ["a call", { how: "notSent", fault: "needsSignIn", signIn: [TEAM] }],
    ["a lookup that met two", { how: "lookup", signIn: [TEAM, TRACKER] }],
  ] satisfies [string, Partial<OutsideLine>][])(
    "the link of %s opens its project's page at the first server, and Back leads to the chat",
    async (_, patch) => {
      const s = await openUse({ sent: false, ...patch }, inBeta());
      watchScroll();
      await click(must(links()[0]));
      expect(title()).toBe("MCP servers for beta");
      const at = row("wiki");
      expect(scrolled.at(-1)).toBe(at);
      expect(at.contains(document.activeElement)).toBe(true);
      nothingElse(s);
      await click(press("Back"));
      expect(s.store.getSnapshot().mainView.kind).toBe("chat");
      expect(s.store.getSnapshot().openChatId).toBe("c2");
      expect(linesNow()).toHaveLength(1);
      nothingElse(s);
    },
  );

  test("when the server is gone, the page opens at its top", async () => {
    const s = await openUse(must(rows[0]).line, inBeta([]));
    watchScroll();
    await click(must(links()[0]));
    expect(title()).toBe("MCP servers for beta");
    expect(scrolled.filter((el) => el.closest(".ts-row") !== null)).toEqual([]);
    expect(document.activeElement).toBe(view().querySelector("h1"));
    nothingElse(s);
  });
});
