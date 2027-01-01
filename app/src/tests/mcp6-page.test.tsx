// @vitest-environment jsdom
// V2.6 MCP6: the sign-in on the MCP servers page (docs/specs/mcp6-sign-in-tests.md, T-MCP6-45, 46 and 49, and the approved words).
import { beforeAll, describe, expect, test } from "vitest";
import type { ToolServerSignIn } from "../generated/ToolServerSignIn";
import type { ToolServerSignInFaultKind } from "../generated/ToolServerSignInFaultKind";
import type { ToolServerView } from "../generated/ToolServerView";
import { SERVER_COPY, type ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { settle } from "./harness";
import {
  editButton,
  failed,
  onSwitch,
  openServers,
  press,
  read,
  refusal,
  row,
  sentTo,
  service,
  t,
  unfold,
  view,
  words,
} from "./mcp5-fixtures";
import {
  HOST,
  SIGNED_AT,
  TIME,
  WIKI,
  again,
  approvedWords,
  at1740,
  become,
  done,
  face,
  faces,
  files,
  filledIn,
  finding,
  finishing,
  focusOn,
  holdSignIn,
  more,
  needed,
  openWiki,
  saidIn,
  signButton,
  signButtons,
  topLine,
  tracker,
  useSignInEnv,
  waiting,
  wiki,
} from "./mcp6-fixtures";
import { click, key, readRepo, useO9Env } from "./o9-fixtures";

useO9Env(["open_url"]);
useSignInEnv();

let approved: Map<string, string>;
beforeAll(async () => {
  approved = await approvedWords();
});

const SERVER = { server: WIKI };
const PARAMS = { projectId: "p1", serverId: "wiki" };
const TOOLS = `18 tools, read today at ${TIME}.`;
const ONE = t("page.signInOne");
const red = (id = "wiki") =>
  Array.from(row(id).querySelectorAll(".bad, .field-error"), (el) => words(el));
const sign = (...keys: ServerKey[]) =>
  keys.map((one) => t(one, { ...SERVER, host: HOST })).join(" ");

describe("the approved words", () => {
  test("every sentence of the window is the approved one, letter for letter, and none is missing", () => {
    expect(approved.size).toBeGreaterThan(50);
    const isDaemons = (one: string) => /^(daemon|why|web)\./.test(one);
    for (const [one, text] of approved) {
      expect(SERVER_COPY[one as ServerKey], one).toBe(
        isDaemons(one) ? undefined : text,
      );
    }
  });
});

describe("T-MCP6-45 the page in every state", () => {
  const off = { on: false };
  const states: [
    string,
    ToolServerSignIn | null,
    Partial<ToolServerView>,
    string,
    ServerKey[],
    string,
  ][] = [
    ["needed", needed, {}, sign("sign.needed", "sign.orKey"), ["sign.in"], ONE],
    ["finding", finding, {}, sign("sign.finding"), ["sign.cancel"], ONE],
    [
      "waiting",
      waiting(),
      {},
      sign("sign.waiting"),
      ["sign.openAgain", "sign.copyLink", "sign.cancel"],
      ONE,
    ],
    ["finishing", finishing, {}, sign("sign.finishing"), ["sign.cancel"], ONE],
    ["done", done(), {}, TOOLS, [], ""],
    [
      "done with needsMore",
      more,
      {},
      `${TOOLS} ${t("sign.more", { rights: "pages:write, pages:delete" })} ${t("sign.againAsks")}`,
      ["sign.inAgain"],
      ONE,
    ],
    [
      "done with needsMore after the call that lacked it",
      more,
      {
        connection: failed(
          "needsMoreRights",
          "Made-up: it isn't covered.",
          read(18, { readAt: at1740() }),
        ),
      },
      `${TOOLS} ${t("sign.more", { rights: "pages:write, pages:delete" })} ${t("sign.againAsks")}`,
      ["sign.inAgain"],
      ONE,
    ],
    [
      "again",
      again,
      {},
      sign("sign.again", "sign.againAsks"),
      ["sign.inAgain"],
      ONE,
    ],
    [
      "unavailable",
      done({ state: "unavailable" }),
      {},
      sign("sign.unavailable"),
      [],
      t("page.badOne"),
    ],
    ["done, off", done(), off, sign("sign.off"), [], ""],
    ["needed, off", needed, off, t("state.offNoKey"), [], ""],
    ["absent", null, {}, TOOLS, [], ""],
    ["absent, off", null, off, t("state.offNoKey"), [], ""],
  ];

  test.each(states)("%s", async (name, signIn, patch, said, buttons, top) => {
    await openWiki(signIn, patch);
    expect(words(row("wiki").querySelector(".ts-name"))).toBe(WIKI);
    expect(words(row("wiki").querySelector(".ts-facts"))).toBe(
      "Service · wiki.example.com",
    );
    expect(saidIn()).toBe(said);
    expect(faces()).toEqual(buttons.map((one) => t(one)));
    expect(topLine()).toBe(`3 MCP servers. ${top}`.trim());
    expect(red()).toEqual(name === "unavailable" ? [said] : []);
    expect(onSwitch("wiki").disabled).toBe(false);
    expect(onSwitch("wiki").checked).toBe(patch.on ?? true);
    expect(editButton("wiki").disabled).toBe(false);
  });

  test("the host stands in bold, and what a call needed in the code font", async () => {
    const s = await openWiki(waiting());
    expect(words(row("wiki").querySelector(".ts-state strong"))).toBe(HOST);
    await become(s, more);
    expect(
      Array.from(row("wiki").querySelectorAll(".ts-state code"), (el) =>
        words(el),
      ),
    ).toEqual(["pages:write", "pages:delete"]);
  });

  test("three that need one are counted together, whatever their states", async () => {
    await openServers({
      servers: [
        wiki(needed),
        wiki(waiting(), { serverId: "b", name: "b" }),
        wiki(more, { serverId: "c", name: "c" }),
        tracker,
      ],
    });
    expect(topLine()).toBe("4 MCP servers. 3 need a sign-in.");
  });

  test("one that needs a sign-in and one with a fault are both said, each once", async () => {
    await openServers({
      servers: [
        wiki(needed),
        service("bad", {}, { connection: failed("tooOld") }),
        files,
      ],
    });
    const top = topLine();
    expect(top).toMatch(/^3 MCP servers\. /);
    expect(top.match(/\d+ (has|have|needs?) a [\w-]+\./g)?.sort()).toEqual([
      "1 has a problem.",
      "1 needs a sign-in.",
    ]);
  });

  test.each([
    ["finding", finding],
    ["waiting", waiting()],
    ["finishing", finishing],
  ])(
    "Cancel while %s sends one request and stays until the state changes",
    async (_, signIn) => {
      const s = await openWiki(signIn);
      const answer = s.fr.hold("toolServers.cancelSignIn");
      await click(signButton("sign.cancel"));
      await click(signButton("sign.cancel"));
      expect(sentTo(s, "toolServers.cancelSignIn")).toEqual([PARAMS]);
      answer.resolve({});
      await settle();
      expect(faces()).toContain(t("sign.cancel"));
      await become(s, needed);
      expect(faces()).toEqual([t("sign.in")]);
    },
  );

  test.each([
    ["needed", needed, "sign.in"],
    ["again", again, "sign.inAgain"],
    ["done with needsMore", more, "sign.inAgain"],
  ] as const)("the button of %s sends one signIn", async (_, signIn, name) => {
    const s = await openWiki(signIn);
    await click(signButton(name));
    expect(sentTo(s, "toolServers.signIn")).toEqual([PARAMS]);
    expect(sentTo(s, "toolServers.cancelSignIn")).toEqual([]);
  });
});

describe("T-MCP6-46 a sign-in that failed", () => {
  interface Failed {
    name: string;
    kind: ToolServerSignInFaultKind;
    // The sentence's key, or the sentence where the words have none.
    words: string;
    theirs: string | null;
    why: string;
  }
  const THEIRS = "invalid_client: ask **us** at https://help.example.com";
  const failedBy = (kind: string, rest: Partial<Failed> = {}): Failed => ({
    name: kind,
    kind: kind as ToolServerSignInFaultKind,
    words: `daemon.${kind}`,
    theirs: null,
    why: "",
    ...rest,
  });
  const rows: Failed[] = [
    failedBy("noSignIn"),
    failedBy("noRegistration", { theirs: THEIRS }),
    ...["http", "pkce", "resource", "issuer", "private"].map((why) =>
      failedBy("unsafeSignIn", { name: `unsafeSignIn, ${why}`, why }),
    ),
    failedBy("signInServerNotReached"),
    failedBy("asksTooMuch"),
    failedBy("signInDenied", {
      name: "signInDenied, with the service's words",
      theirs: THEIRS,
    }),
    failedBy("signInDenied"),
    failedBy("signInTimedOut"),
    failedBy("signInFailed", { theirs: THEIRS }),
    failedBy("signInFailed", {
      name: "signInFailed, no free port",
      words: "Made-up: no port was free.",
    }),
    failedBy("signInNotStored"),
    failedBy("signInChanged"),
    failedBy("brandNewKind", {
      name: "a kind the window doesn't know",
      words: "Made-up: new.",
    }),
  ];

  const check = (sentence: string, rest: string, theirs: string | null) => {
    const state = must(row("wiki").querySelector(".ts-state"));
    const marked = state.querySelector(".theirs");
    expect(red()).toEqual([sentence]);
    expect(marked === null ? null : words(marked)).toBe(
      theirs === null ? null : `${t("more.theirs", { server: HOST })}${theirs}`,
    );
    expect(saidIn()).toBe(`${sentence} ${rest}`.trim());
    if (marked !== null) {
      const sent = must(state.querySelector(".bad"));
      expect(
        sent.compareDocumentPosition(marked) & Node.DOCUMENT_POSITION_FOLLOWING,
      ).not.toBe(0);
      expect(words(marked.querySelector(".mono, code, pre"))).toBe(theirs);
      expect(marked.querySelector("a, strong")).toBeNull();
    }
    expect(topLine()).toBe(`3 MCP servers. ${ONE}`);
  };

  test.each(rows)("$name", async ({ kind, words: sentence, theirs, why }) => {
    const text = filledIn(approved.get(sentence) ?? sentence, {
      server: WIKI,
      host: HOST,
      why: approved.get(`why.${why}`) ?? "",
    });
    const s = await openWiki({
      ...needed,
      fault: { kind, text, serverText: theirs },
    });
    const isForKey = kind === "noSignIn" || kind === "noRegistration";
    check(text, isForKey ? "" : t("sign.orKey"), theirs);
    expect(row("wiki").outerHTML).not.toContain(kind);
    expect(words(row("wiki"))).not.toContain(t("sign.needed", SERVER));
    expect(faces()).toEqual([t(isForKey ? "state.tryAgain" : "sign.in")]);
    const retry = must(signButtons()[0]);
    expect(retry.classList.contains("link")).toBe(isForKey);
    holdSignIn(s);
    await click(retry);
    expect(sentTo(s, "toolServers.signIn")).toEqual([PARAMS]);
    expect(words(row("wiki"))).not.toContain(text);
    expect(row("wiki").querySelector(".theirs")).toBeNull();
  });

  test.each([
    ["again", again, ""],
    ["done with needsMore", more, `${TOOLS} `],
  ])(
    "beside %s the sentence is followed by what a new sign-in does",
    async (_, signIn, before) => {
      const text = filledIn(approved.get("daemon.signInDenied"), {
        host: HOST,
      });
      const s = await openWiki({
        ...signIn,
        fault: { kind: "signInDenied", text },
      });
      expect(red()).toEqual([text]);
      expect(saidIn()).toBe(`${before}${text} ${t("sign.againAsks")}`);
      expect(faces()).toEqual([t("sign.inAgain")]);
      expect(topLine()).toBe(`3 MCP servers. ${ONE}`);
      holdSignIn(s);
      await click(signButton("sign.inAgain"));
      expect(sentTo(s, "toolServers.signIn")).toEqual([PARAMS]);
      expect(words(row("wiki"))).not.toContain(text);
    },
  );

  test("the service's words have a line at their side and the code font", async () => {
    const css = await readRepo("app/src/styles.css");
    expect(css).toMatch(/\n\.theirs \{[^}]*border-left: \d+px solid/);
    expect(css).toMatch(/\n\.mono \{[^}]*font-family: var\(--font-mono\)/);
  });
});

describe("T-MCP6-49 the details, and signing out", () => {
  const facts = () =>
    Array.from(
      row("wiki").querySelectorAll<HTMLElement>(".memory-facts dt"),
      (dt) => ({
        name: words(dt),
        el: must(dt.nextElementSibling as HTMLElement | null),
      }),
    );
  const part = () => facts().find(({ name }) => name === t("sign.title"))?.el;
  const question = () =>
    row("wiki").querySelector<HTMLElement>('[role="alertdialog"]');
  const firstButton = () => must(signButtons(must(part()))[0]);
  const askOut = async () => {
    await unfold("wiki");
    await click(firstButton());
    return must(question());
  };
  const day = new Date(SIGNED_AT).toLocaleDateString(undefined, {
    dateStyle: "medium",
  });

  test.each([
    ["renewed", true, "sign.renews", "sign.runsOut"],
    ["that runs out", false, "sign.runsOut", "sign.renews"],
  ] as const)(
    "a sign-in %s: who, when, where it is kept and what it covers",
    async (_, renews, shown, hidden) => {
      await openWiki(done({ renews, rights: ["pages:read", "offline"] }));
      await unfold("wiki");
      const names = facts().map(({ name }) => name);
      const at = names.indexOf(t("sign.title"));
      expect(at).toBeGreaterThan(names.indexOf(t("more.address")));
      expect(at).toBeLessThan(names.indexOf(t("more.where")));
      const all = words(must(part()));
      const places = [
        t("sign.done", { host: HOST, date: day }),
        t("sign.kept"),
        t(shown),
        t("sign.rights", SERVER),
        "pages:read",
        "offline",
        t("sign.out"),
      ].map((text) => all.indexOf(text));
      expect(places).not.toContain(-1);
      expect(places).toEqual([...places].sort((a, b) => a - b));
      expect(all).not.toContain(t(hidden));
      expect(
        Array.from(must(part()).querySelectorAll("code"), (el) => words(el)),
      ).toEqual(["pages:read", "offline"]);
      expect(faces(part())).toEqual([t("sign.out")]);
    },
  );

  test("no rights, no line on them; of 100 all can be reached", async () => {
    const s = await openWiki(done());
    await unfold("wiki");
    expect(words(must(part()))).not.toContain(t("sign.rights", SERVER));
    const rights = Array.from({ length: 100 }, (_, i) => `right-${String(i)}.`);
    await become(s, done({ rights }));
    for (const right of rights) {
      expect(words(must(part()))).toContain(right);
    }
  });

  test.each([
    ["again", again, {}],
    ["unavailable", done({ state: "unavailable" }), {}],
    ["off", done(), { on: false }],
    ["a new one under way", waiting(undefined, { signedInAt: SIGNED_AT }), {}],
  ])("Sign out is there for %s", async (_, signIn, patch) => {
    const s = await openWiki(signIn, patch);
    const ask = await askOut();
    await click(press(t("sign.out"), 0, ask));
    expect(sentTo(s, "toolServers.signOut")).toEqual([PARAMS]);
  });

  test.each([
    ["needed", needed],
    ["absent", null],
  ])("without a sign-in (%s) the part isn't there", async (_, signIn) => {
    await openWiki(signIn);
    await unfold("wiki");
    expect(part()).toBeUndefined();
    expect(words(row("wiki"))).not.toContain(t("sign.out"));
  });

  test("Sign out asks below itself with Cancel focused; Cancel and Esc send nothing and give the focus back", async () => {
    const s = await openWiki(done());
    await unfold("wiki");
    for (const leave of [
      () => click(press(t("sign.cancel"), 0, must(question()))),
      () => key("Escape"),
    ]) {
      const first = firstButton();
      focusOn(first);
      await click(first);
      const ask = must(question());
      expect(words(ask)).toContain(t("sign.outAsk", SERVER));
      expect(faces(ask)).toEqual([t("sign.out"), t("sign.cancel")]);
      expect(document.activeElement).toBe(press(t("sign.cancel"), 0, ask));
      expect(first.disabled).toBe(true);
      expect(
        first.compareDocumentPosition(ask) & Node.DOCUMENT_POSITION_FOLLOWING,
      ).not.toBe(0);
      await leave();
      expect(question()).toBeNull();
      expect(face(must(document.activeElement))).toBe(t("sign.out"));
      expect(document.activeElement).toBe(firstButton());
    }
    expect(sentTo(s, "toolServers.signOut")).toEqual([]);
  });

  test("the yes sends one request, pressed twice too, and then the part is gone", async () => {
    const s = await openWiki(done());
    const ask = await askOut();
    const answer = s.fr.hold("toolServers.signOut");
    const yes = press(t("sign.out"), 0, ask);
    await click(yes);
    await click(yes);
    expect(sentTo(s, "toolServers.signOut")).toEqual([PARAMS]);
    s.d.servers = [wiki(needed), tracker, files];
    answer.resolve({});
    await settle();
    expect(question()).toBeNull();
    expect(part()).toBeUndefined();
  });

  test("a refusal is said in words, and the question stays", async () => {
    const s = await openWiki(done());
    s.fr.on("toolServers.signOut", () => {
      throw refusal("toolServersUnreadable");
    });
    await click(press(t("sign.out"), 0, await askOut()));
    expect(question()).not.toBeNull();
    expect(red()).toHaveLength(1);
    expect(red()[0]).toMatch(/^[A-Za-z].* .*\.$/);
    expect(words(row("wiki"))).not.toContain("toolServersUnreadable");
  });

  const elsewhere: [string, () => ToolServerView[], string][] = [
    ["signed out", () => [wiki(needed), tracker, files], "badSignIn"],
    ["deleted", () => [tracker, files], "unknownServer"],
  ];

  test.each(elsewhere)(
    "%s by another window: the question goes without an error",
    async (_, servers) => {
      const s = await openWiki(done());
      await askOut();
      s.d.servers = servers();
      await become(s, needed);
      expect(view().querySelector('[role="alertdialog"]')).toBeNull();
      expect(view().querySelector(".field-error")).toBeNull();
      expect(sentTo(s, "toolServers.signOut")).toEqual([]);
    },
  );

  test.each(elsewhere)(
    "%s by another window just before the yes: no error either",
    async (_, servers, reason) => {
      const s = await openWiki(done());
      const ask = await askOut();
      s.d.servers = servers();
      s.fr.on("toolServers.signOut", () => {
        throw refusal(reason);
      });
      await click(press(t("sign.out"), 0, ask));
      expect(view().querySelector('[role="alertdialog"]')).toBeNull();
      expect(view().querySelector(".field-error")).toBeNull();
    },
  );

  test("the Delete question names the sign-in too", async () => {
    await openWiki(done());
    await unfold("wiki");
    await click(press(t("more.delete")));
    expect(words(question())).toContain(
      filledIn(approved.get("del.text"), SERVER),
    );
  });
});
