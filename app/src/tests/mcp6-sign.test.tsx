// @vitest-environment jsdom
// V2.6 MCP6: the link, the focus, what is read out, and outside text in a sign-in (docs/specs/mcp6-sign-in-tests.md, T-MCP6-47, 48 and 52).
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import type { ToolServerSignIn } from "../generated/ToolServerSignIn";
import type { ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { conn, disconnected, push, settle } from "./harness";
import {
  type Setup5,
  editButton,
  openForm,
  press,
  row,
  sentTo,
  t,
  unfold,
  view,
  watchConsole,
  words,
} from "./mcp5-fixtures";
import {
  HOST,
  LINK,
  SIGNED_AT,
  WIKI,
  become,
  clipboard,
  done,
  faces,
  faulty,
  finding,
  finishing,
  focusOn,
  holdSignIn,
  listRead,
  more,
  needed,
  openWiki,
  opened,
  signButton,
  signButtons,
  turnTo,
  useSignInEnv,
  waiting,
} from "./mcp6-fixtures";
import { UP, click, next, useO9Env } from "./o9-fixtures";
import { hear } from "./pol2-fixtures";

useO9Env(["open_url"]);
useSignInEnv();

// The press, and the daemon's answer with the link once the page waits for the browser.
async function signInTo(
  s: Setup5,
  link = LINK,
  key: ServerKey = "sign.in",
): Promise<void> {
  const answer = holdSignIn(s);
  await click(signButton(key));
  await become(s, waiting(link));
  answer.resolve({ link, host: HOST });
  await settle();
}

describe("T-MCP6-47 the link is opened once, by the window that pressed", () => {
  const other = "https://login.example.com/authorize?state=OTHERMARK";

  test("the answer's link is opened once, and not again when the same state is read twice more", async () => {
    const s = await openWiki(needed);
    await signInTo(s);
    expect(opened(s)).toEqual([LINK]);
    await listRead(s);
    await listRead(s);
    expect(opened(s)).toEqual([LINK]);
  });

  const none: [string, () => Promise<Setup5>][] = [
    [
      "the answer has no link",
      async () => {
        const s = await openWiki(needed);
        s.fr.on("toolServers.signIn", () => ({}));
        await click(signButton("sign.in"));
        return s;
      },
    ],
    [
      "another window pressed, and this one sees the link",
      async () => {
        const s = await openWiki(needed);
        await become(s, waiting());
        return s;
      },
    ],
    ["the window is opened while it waits", () => openWiki(waiting())],
    [
      "another window pressed after this one, whose answer comes without a link",
      async () => {
        const s = await openWiki(needed);
        const answer = holdSignIn(s);
        await click(signButton("sign.in"));
        await become(s, waiting(other));
        answer.resolve({});
        await settle();
        return s;
      },
    ],
    [
      "the answer was lost with the connection, and the state has the link afterwards",
      async () => {
        const s = await openWiki(needed);
        const answer = holdSignIn(s);
        await click(signButton("sign.in"));
        await push(s, [conn("connecting")]);
        answer.reject(disconnected());
        await settle();
        await become(s, waiting());
        await push(s, [UP]);
        return s;
      },
    ],
  ];

  test.each(none)("nothing is opened when %s", async (_, go) => {
    expect(opened(await go())).toEqual([]);
  });

  test("a lost connection while it waits opens nothing more", async () => {
    const s = await openWiki(needed);
    await signInTo(s);
    await push(s, [conn("connecting")]);
    await push(s, [UP]);
    expect(faces()).toContain(t("sign.openAgain"));
    expect(opened(s)).toEqual([LINK]);
  });

  test("it is opened also when the user left the page before the answer", async () => {
    const s = await openWiki(needed);
    const answer = holdSignIn(s);
    await click(signButton("sign.in"));
    await click(press("Back"));
    await click(press("Back"));
    expect(s.store.getSnapshot().mainView.kind).toBe("chat");
    answer.resolve({ link: LINK, host: HOST });
    await settle();
    expect(opened(s)).toEqual([LINK]);
  });

  test("two quick presses are one signIn and one opening, also when the second lands on the new button", async () => {
    for (const second of [
      () => {
        const at = signButton("sign.in");
        act(() => {
          at.click();
          at.click();
        });
      },
      () => {
        act(() => {
          signButton("sign.in").click();
        });
        act(() => {
          fireEvent.click(signButton("sign.cancel"), { detail: 2 });
        });
      },
    ]) {
      const s = await openWiki(needed);
      const answer = holdSignIn(s);
      second();
      await settle();
      answer.resolve({ link: LINK, host: HOST });
      await settle();
      expect(sentTo(s, "toolServers.signIn")).toHaveLength(1);
      expect(sentTo(s, "toolServers.cancelSignIn")).toEqual([]);
      expect(opened(s)).toEqual([LINK]);
      next();
    }
  });

  test.each([
    ["javascript:alert(1)", 0],
    ["file:///C:/Windows/System32/calc.exe", 0],
    ["http://login.example.com/authorize", 0],
    ["http://localhost.example.com/authorize", 0],
    ["http://127.0.0.1:4455/authorize", 1],
  ])(
    "%s is opened %i times by itself, and a refused one by no button either",
    async (link, n) => {
      const s = await openWiki(needed);
      await signInTo(s, link);
      expect(opened(s)).toHaveLength(n);
      if (n === 0) {
        for (const one of signButtons()) {
          await click(one);
        }
        expect(opened(s)).toEqual([]);
      }
    },
  );

  test("Open again opens the newest state's link, once for each press", async () => {
    const s = await openWiki(waiting());
    await become(s, waiting(other));
    await click(signButton("sign.openAgain"));
    expect(opened(s)).toEqual([other]);
    await click(signButton("sign.openAgain"));
    expect(opened(s)).toEqual([other, other]);
    expect(sentTo(s, "toolServers.signIn")).toEqual([]);
  });

  test("Copy link puts all 8,192 characters on the clipboard and says so", async () => {
    const long = LINK.padEnd(8_192, "x");
    await openWiki(waiting(long));
    const heard = hear();
    await click(signButton("sign.copyLink"));
    expect(clipboard.mock.calls).toEqual([[long]]);
    expect(faces()).toContain("Copied");
    expect(heard.polite()).toEqual(["Copied"]);
  });

  test("when opening or copying fails, the page says so and both buttons stay", async () => {
    const s = await openWiki(waiting());
    s.fr.openUrl = () => Promise.reject(new Error("no browser"));
    await click(signButton("sign.openAgain"));
    expect(words(row("wiki").querySelector(".field-error"))).toMatch(/\.$/);
    expect(faces()).toEqual([
      t("sign.openAgain"),
      t("sign.copyLink"),
      t("sign.cancel"),
    ]);
    clipboard.mockRejectedValue(new Error("no clipboard"));
    await click(signButton("sign.copyLink"));
    expect(faces()).toEqual([
      t("sign.openAgain"),
      "Couldn't copy",
      t("sign.cancel"),
    ]);
    await click(must(signButtons()[1]));
    expect(clipboard).toHaveBeenCalledTimes(2);
  });

  test("a first opening that fails is said too, with both buttons there", async () => {
    const s = await openWiki(needed);
    s.fr.openUrl = () => Promise.reject(new Error("no browser"));
    await signInTo(s);
    expect(words(row("wiki").querySelector(".field-error"))).toMatch(/\.$/);
    expect(faces()).toContain(t("sign.openAgain"));
    expect(faces()).toContain(t("sign.copyLink"));
  });

  test("the link stands nowhere in the page, in no storage and in no log", async () => {
    const said = watchConsole();
    const s = await openWiki(needed);
    await signInTo(s);
    await unfold("wiki");
    await click(signButton("sign.openAgain"));
    await click(signButton("sign.copyLink"));
    for (const place of [
      document.documentElement.outerHTML,
      JSON.stringify(Object.entries(window.localStorage)),
      JSON.stringify(Object.entries(window.sessionStorage)),
      document.cookie,
      said(),
      window.location.href,
    ]) {
      expect(place).not.toContain("LINKMARK");
    }
    expect(view().querySelector("a, iframe")).toBeNull();
  });
});

describe("T-MCP6-48 focus and reading out", () => {
  const FINDING = t("sign.finding", { server: WIKI });
  const WAITING = t("sign.waiting", { host: HOST });
  const FINISHING = t("sign.finishing");
  const NEEDED = t("sign.needed", { server: WIKI });
  const DENIED = `The sign-in was refused or cancelled at ${HOST}.`;
  const active = () => document.activeElement;
  // As Enter does: the focused button is pressed.
  const pressByKey = async (key: ServerKey) => {
    focusOn(signButton(key));
    await click(signButton(key));
  };
  const onRow = () => {
    expect([row("wiki"), row("wiki").querySelector(".fold")]).toContain(
      active(),
    );
  };
  const ends: [
    string,
    ToolServerSignIn,
    ServerKey,
    ToolServerSignIn,
    ServerKey | null,
  ][] = [
    ["a first sign-in", needed, "sign.in", done(), null],
    ["a fault", needed, "sign.in", faulty(DENIED), "sign.in"],
    ["more rights", more, "sign.inAgain", done(), null],
  ];

  test.each(ends)(
    "the focus goes from button to button, and each state is read out once: %s",
    async (_, from, key, to, last) => {
      const s = await openWiki(from);
      const heard = hear();
      const answer = holdSignIn(s);
      await pressByKey(key);
      await become(s, finding);
      expect(active()).toBe(signButton("sign.cancel"));
      await become(s, waiting());
      expect(active()).toBe(signButton("sign.openAgain"));
      answer.resolve({ link: LINK, host: HOST });
      await settle();
      expect(active()).toBe(signButton("sign.openAgain"));
      await become(s, finishing);
      expect(active()).toBe(signButton("sign.cancel"));
      expect(heard.polite()).toEqual([FINDING, WAITING, FINISHING]);
      await become(s, to);
      if (last === null) {
        onRow();
      } else {
        expect(active()).toBe(signButton(last));
      }
      expect(heard.polite()).toHaveLength(4);
      if (last !== null) {
        expect(heard.polite()[3]).toContain(DENIED);
      }
      await listRead(s);
      expect(heard.polite()).toHaveLength(4);
      expect(heard.assertive()).toEqual([]);
    },
  );

  test.each([
    ["finding", finding, FINDING],
    ["waiting", waiting(), WAITING],
    ["finishing", finishing, FINISHING],
  ])(
    "Cancel by keyboard while %s leads back to Sign in",
    async (_, signIn, was) => {
      const s = await openWiki(needed);
      const heard = hear();
      await become(s, signIn);
      s.fr.on("toolServers.cancelSignIn", () => {
        turnTo(s, needed);
        return {};
      });
      await pressByKey("sign.cancel");
      expect(active()).toBe(signButton("sign.in"));
      expect(heard.polite()).toEqual([was, NEEDED]);
    },
  );

  test("where the user moved the focus to another row, it stays there, and the states are read out all the same", async () => {
    const s = await openWiki(needed);
    const heard = hear();
    holdSignIn(s);
    await pressByKey("sign.in");
    await become(s, finding);
    focusOn(editButton("tracker"));
    for (const one of [waiting(), finishing, done()]) {
      await become(s, one);
      expect(active()).toBe(editButton("tracker"));
    }
    expect(heard.polite().slice(0, 3)).toEqual([FINDING, WAITING, FINISHING]);
    expect(heard.polite()).toHaveLength(4);
  });

  test("another window's sign-in leaves the focus alone, and its states are read out once too", async () => {
    const s = await openWiki(needed);
    const heard = hear();
    const was = active();
    for (const one of [finding, waiting(), finishing, faulty(DENIED)]) {
      await become(s, one);
      await listRead(s);
      expect(active()).toBe(was);
    }
    expect(heard.polite().slice(0, 3)).toEqual([FINDING, WAITING, FINISHING]);
    expect(heard.polite()).toHaveLength(4);
  });

  test("the same state read again keeps the very button that has the focus", async () => {
    const s = await openWiki(waiting());
    const heard = hear();
    const at = signButton("sign.openAgain");
    focusOn(at);
    await listRead(s);
    await become(s, waiting(`${LINK}2`));
    expect(active()).toBe(at);
    expect(heard.polite()).toEqual([]);
  });

  test("every button says for a screen reader which server it is for", async () => {
    const s = await openWiki(needed);
    for (const one of [
      needed,
      finding,
      waiting(),
      finishing,
      more,
      faulty("Made-up."),
      { ...needed, fault: { kind: "noSignIn" as const, text: "Made-up." } },
    ]) {
      await become(s, one);
      expect(signButtons().length).toBeGreaterThan(0);
      for (const el of signButtons()) {
        expect(words(el)).toContain(WIKI);
        expect(el.getAttribute("aria-label") ?? WIKI).toContain(WIKI);
      }
    }
    await become(s, done());
    await unfold("wiki");
    expect(press(`${t("sign.out")} ${WIKI}`).disabled).toBe(false);
  });
});

describe("T-MCP6-52 outside text stays text", () => {
  // Each with how it is shown on one line.
  const odd: [string, string, string][] = [
    ["markup", "<b>x</b>", "<b>x</b>"],
    ["a link", "[a](https://evil.example)", "[a](https://evil.example)"],
    ["a bare address", "https://evil.example/x", "https://evil.example/x"],
    ["U+202E", "ab\u202Ecd", "ab<U+202E>cd"],
    ["U+200B", "ab\u200Bcd", "ab<U+200B>cd"],
    ["a Cyrillic letter", "p\u0430ges", "p<U+0430>ges"],
    ["256 letters", "w".repeat(256), "w".repeat(256)],
    ["a line end", "one\ntwo", "one<U+000A>two"],
  ];
  const clean = (root: Element = view()) => {
    expect(root.querySelector("a, img, b, iframe, script, svg a")).toBeNull();
    expect(root.outerHTML).not.toMatch(/\u202E|\u200B|\u0430/);
  };

  test.each(odd)(
    "%s in a right, in what a call needed and in the host",
    async (_, raw, shown) => {
      const s = await openWiki(needed);
      const heard = hear();
      await become(s, waiting(LINK, { host: raw, signedInAt: SIGNED_AT }), {
        name: raw,
      });
      expect(words(row("wiki").querySelector(".ts-state strong"))).toBe(shown);
      for (const el of signButtons()) {
        expect(words(el)).toContain(shown);
      }
      await become(s, done({ host: raw, rights: [raw], needsMore: [raw] }));
      await unfold("wiki");
      expect(
        Array.from(row("wiki").querySelectorAll("code"), (el) => words(el)),
      ).toEqual(expect.arrayContaining([shown, shown]));
      expect(words(row("wiki"))).toContain(`at ${shown} on `);
      clean();
      expect(heard.polite()).toEqual([
        t("sign.waiting", { host: shown }),
        expect.stringContaining(shown),
      ]);
      await openForm("wiki");
      expect(words()).toContain(t("form.signedIn", { host: shown }));
      clean();
    },
  );

  test.each(odd)(
    "%s in the service's words, in the sentence and in the host above them",
    async (_, raw, shown) => {
      const s = await openWiki(needed);
      const heard = hear();
      await become(s, {
        ...needed,
        host: raw,
        fault: {
          kind: "signInDenied",
          text: `Refused at ${raw}.`,
          serverText: raw,
        },
      });
      const box = must(row("wiki").querySelector(".theirs"));
      expect(words(box)).toContain(t("more.theirs", { server: shown }));
      const own = must(box.querySelector(".mono")).textContent;
      expect(own).toBe(raw.includes("\n") ? raw : shown);
      clean();
      expect(heard.polite()).toHaveLength(1);
      expect(heard.polite()[0]).toContain(`Refused at ${shown}.`);
      expect(heard.polite()[0]).not.toMatch(/\u202E|\u200B|\u0430/);
    },
  );
});
