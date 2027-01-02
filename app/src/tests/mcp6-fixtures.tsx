// The browser sign-in's own fixtures (docs/specs/mcp6-sign-in-tests.md, part 7): "Team wiki", which signs in at login.example.com, beside two servers that don't.
import { act } from "@testing-library/react";
import { beforeEach, vi } from "vitest";
import type { ToolServerConnection } from "../generated/ToolServerConnection";
import type { ToolServerSignIn } from "../generated/ToolServerSignIn";
import type { ToolServerSignInFault } from "../generated/ToolServerSignInFault";
import type { ToolServerView } from "../generated/ToolServerView";
import type { ServerKey } from "../model/serverCopy";
import { must } from "./a4-fixtures";
import { type Deferred, note, push } from "./harness";
import {
  type Setup5,
  failed,
  openServers,
  program,
  read,
  row,
  service,
  t,
  view,
  words,
} from "./mcp5-fixtures";
import { readRepo } from "./o9-fixtures";

export const HOST = "login.example.com";
export const WIKI = "Team wiki";
export const LINK = `https://${HOST}/authorize?client_id=svapna&state=LINKMARK`;
export const SIGNED_AT = "2026-12-31T12:00:00Z";
const WIKI_SITE = "https://wiki.example.com/mcp";

export type Sign = Partial<ToolServerSignIn>;

export const needed: ToolServerSignIn = {
  state: "needed",
  renews: false,
  host: HOST,
};
export const finding: ToolServerSignIn = { state: "finding", renews: false };
export const waiting = (link = LINK, patch: Sign = {}): ToolServerSignIn => ({
  state: "waiting",
  renews: false,
  host: HOST,
  link,
  ...patch,
});
export const finishing: ToolServerSignIn = {
  state: "finishing",
  renews: false,
  host: HOST,
};
export const done = (patch: Sign = {}): ToolServerSignIn => ({
  state: "done",
  renews: true,
  host: HOST,
  signedInAt: SIGNED_AT,
  ...patch,
});
export const again = done({ state: "again", renews: false });
export const more = done({ needsMore: ["pages:write", "pages:delete"] });

export const faulty = (
  text: string,
  patch: Partial<ToolServerSignInFault> = {},
): ToolServerSignIn => ({
  ...needed,
  fault: { kind: "signInFailed", text, ...patch },
});

// Today at 17:40 by this PC's clock, and how this PC writes that time.
export function at1740(): string {
  const at = new Date();
  at.setHours(17, 40, 0, 0);
  return at.toISOString();
}
export const TIME = new Date(at1740())
  .toLocaleTimeString(undefined, {
    timeStyle: "short",
  })
  .replace(/\s/g, " ");

// What the last reading of the tools left behind in each state.
export function readingOf(
  signIn: ToolServerSignIn | null,
): ToolServerConnection {
  switch (signIn?.state) {
    case "needed":
    case "finding":
    case "waiting":
    case "finishing":
      return failed("needsSignIn", "Made-up: it needs a sign-in.");
    case "again":
      return failed("signInAgain", "Made-up: it has run out.");
    case "unavailable":
      return failed("keyUnavailable", "Made-up: no key store.");
    default:
      return read(18, { readAt: at1740() });
  }
}

export const wiki = (
  signIn: ToolServerSignIn | null,
  patch: Partial<ToolServerView> = {},
): ToolServerView =>
  service(
    "wiki",
    { address: WIKI_SITE },
    {
      name: WIKI,
      connection: readingOf(signIn),
      ...(signIn !== null && { signIn }),
      ...patch,
    },
  );

export const tracker = service(
  "tracker",
  {},
  { name: "Acme Tracker", connection: read(42) },
);
export const files = program("files", {}, { name: "Files helper" });

export const openWiki = (
  signIn: ToolServerSignIn | null,
  patch: Partial<ToolServerView> = {},
): Promise<Setup5> =>
  openServers({ servers: [wiki(signIn, patch), tracker, files] });

export const listRead = (s: Setup5): Promise<number> =>
  push(s, [note("toolServers.listRead", { serverId: "wiki" })]);

// The sign-in goes on in the daemon alone.
export function turnTo(
  s: Setup5,
  signIn: ToolServerSignIn | null,
  patch: Partial<ToolServerView> = {},
): void {
  s.d.servers = s.d.servers.map((one) =>
    one.serverId === "wiki" ? wiki(signIn, patch) : one,
  );
}

// The sign-in goes on in the daemon, which says so to every window.
export async function become(
  s: Setup5,
  signIn: ToolServerSignIn | null,
  patch: Partial<ToolServerView> = {},
): Promise<void> {
  turnTo(s, signIn, patch);
  await listRead(s);
}

const spaced = (text: string): string => text.replace(/\s+/g, " ").trim();

// The row's own words, without its buttons and what a service wrote.
export function saidIn(id = "wiki"): string {
  const copy = must(row(id).querySelector(".ts-state")).cloneNode(
    true,
  ) as Element;
  copy.querySelectorAll("button, .theirs").forEach((el) => {
    el.remove();
  });
  return spaced(copy.textContent);
}

// A button as it is seen, without what only a screen reader gets.
export function face(el: Element): string {
  const copy = el.cloneNode(true) as Element;
  copy.querySelectorAll(".sr-only").forEach((one) => {
    one.remove();
  });
  return spaced(copy.textContent);
}

export const signButtons = (
  root: ParentNode = must(row("wiki").querySelector(".ts-state")),
): HTMLButtonElement[] => Array.from(root.querySelectorAll("button"));

export const faces = (root?: ParentNode): string[] =>
  signButtons(root).map(face);

export function signButton(
  key: ServerKey,
  root?: ParentNode,
): HTMLButtonElement {
  return must(signButtons(root).find((one) => face(one) === t(key)));
}

export const topLine = (): string =>
  words(view().querySelector(".ts-top .ts-count"));

export const opened = (s: Setup5): string[] =>
  s.fr
    .commands("open_url")
    .map(({ params }) => (params as { url: string }).url);

export const focusOn = (el: HTMLElement): void => {
  act(() => {
    el.focus();
  });
};

// The next `signIn` waits for its answer, as it does until the daemon has the link.
export const holdSignIn = (s: Setup5): Deferred<unknown> =>
  s.fr.hold("toolServers.signIn");

export const clipboard = vi.fn<(text: string) => Promise<void>>();

export function useSignInEnv(): void {
  beforeEach(() => {
    Element.prototype.scrollIntoView = () => undefined;
    clipboard.mockReset().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: clipboard },
    });
  });
}

// The approved words by their keys, as they stand in docs/specs/mcp6-sign-in-words.md.
export async function approvedWords(): Promise<Map<string, string>> {
  const doc = await readRepo("docs/specs/mcp6-sign-in-words.md");
  return new Map(
    Array.from(
      doc.matchAll(/^\| `([\w.]+)` \| (.+) \|$/gm),
      ([, key, text]) => [must(key), must(text)] as const,
    ),
  );
}

export const filledIn = (
  text: string | undefined,
  filling: Record<string, string>,
): string =>
  must(text).replace(/\{(\w+)\}/g, (_, gap: string) => must(filling[gap]));
