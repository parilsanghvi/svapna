// The MCP servers page's own fixtures (docs/specs/mcp5-screens-tests.md, part 5b): a made-up daemon with a server list, and the page as the user finds it.
import { act, fireEvent, within } from "@testing-library/react";
import { expect, vi } from "vitest";
import type { NewToolServer } from "../generated/NewToolServer";
import type { NewToolServerArg } from "../generated/NewToolServerArg";
import type { ToolServerArg } from "../generated/ToolServerArg";
import type { ToolServerChange } from "../generated/ToolServerChange";
import type { ToolServerConnection } from "../generated/ToolServerConnection";
import type { ToolServerFaultKind } from "../generated/ToolServerFaultKind";
import type { ToolServerSetup } from "../generated/ToolServerSetup";
import type { ToolServersStatus } from "../generated/ToolServersStatus";
import type { ToolServerTool } from "../generated/ToolServerTool";
import type { ToolServerView } from "../generated/ToolServerView";
import { type Filling, type ServerKey, serverText } from "../model/serverCopy";
import type { AllowedMethod } from "../relay/types";
import { must } from "./a4-fixtures";
import {
  type FakeRelay,
  type RelayFailure,
  n3Sweep,
  note,
  push,
  rpcError,
  settle,
} from "./harness";
import {
  type Opts,
  type Setup9,
  button,
  buttons,
  click,
  gear,
  open9,
} from "./o9-fixtures";

// Split so no source line holds a key-shaped literal.
export const KEY = "TESTONLY-" + "key-7f3a9c2e1b0d4f68";
export const HASH = "a".repeat(64);
export const HASH_2 = "b".repeat(64);
export const FILE = "C:\\tmp\\home\\tool-servers.toml";
export const SITE = "https://tools.example.test/mcp";
const AT = "2026-12-01T10:00:00Z";

export const t = (key: ServerKey, filling: Filling = {}): string =>
  serverText(key, filling);

export const text = (value: string): ToolServerArg => ({ text: value });
export const kept = (
  valueId: string,
  state: "saved" | "enterAgain" | "unavailable" | null = "saved",
): ToolServerArg => ({ kept: { valueId, state } });

type Service = Extract<ToolServerSetup, { kind: "service" }>;
type Program = Extract<ToolServerSetup, { kind: "program" }>;

const viewOf = (
  serverId: string,
  setup: ToolServerSetup,
  patch: Partial<ToolServerView>,
): ToolServerView => ({
  serverId,
  hash: `hash-of-${serverId}`,
  name: serverId,
  projectId: "p1",
  projectFolder: "C:\\work\\alpha",
  allProjects: false,
  on: true,
  createdAt: AT,
  setup,
  connection: null,
  ...patch,
});

export const service = (
  serverId: string,
  setup: Partial<Service> = {},
  patch: Partial<ToolServerView> = {},
): ToolServerView =>
  viewOf(
    serverId,
    {
      kind: "service",
      address: SITE,
      addressSecret: false,
      addressRest: null,
      header: "Authorization",
      key: null,
      headers: [],
      ...setup,
    },
    patch,
  );

export const program = (
  serverId: string,
  setup: Partial<Program> = {},
  patch: Partial<ToolServerView> = {},
): ToolServerView =>
  viewOf(
    serverId,
    { kind: "program", command: "npx", args: [], env: [], ...setup },
    patch,
  );

export const read = (
  tools: number,
  patch: Partial<ToolServerConnection> = {},
): ToolServerConnection => ({ readAt: AT, tools, leftOut: 0, ...patch });

export const failed = (
  kind: ToolServerFaultKind,
  words = `Made-up sentence for ${kind.length.toString()}.`,
  patch: Partial<ToolServerConnection> = {},
): ToolServerConnection => ({
  readAt: null,
  tools: 0,
  leftOut: 0,
  failure: { kind, text: words },
  ...patch,
});

export const okStatus = (
  patch: Partial<ToolServersStatus> = {},
): ToolServersStatus => ({
  state: "ok",
  hash: HASH,
  file: FILE,
  changes: null,
  canPutBack: false,
  keysLeft: 0,
  ...patch,
});

export const heldStatus = (
  changes: ToolServerChange[],
  patch: Partial<ToolServersStatus> = {},
): ToolServersStatus =>
  okStatus({ state: "changedOutside", changes, canPutBack: true, ...patch });

export const changeOf = (
  before: ToolServerView | null,
  after: ToolServerView | null,
  patch: Partial<ToolServerChange> = {},
): ToolServerChange => ({
  change: before === null ? "added" : after === null ? "removed" : "changed",
  serverId: must(before ?? after).serverId,
  before,
  after,
  projectFolder: "C:\\work\\alpha",
  deletesKeys: false,
  ...patch,
});

export const refusal = (reason: string, extra: object = {}): RelayFailure =>
  rpcError(-32602, reason, extra);

type MadeTool = Omit<ToolServerTool, "isCut"> & { isCut?: boolean };

// What the made-up daemon holds; a case edits it as it goes.
export interface Daemon {
  status: ToolServersStatus;
  servers: ToolServerView[];
  // `isCut` is false where a case leaves it out.
  tools: Record<string, MadeTool[] | null>;
  refuse: Partial<Record<AllowedMethod, RelayFailure>>;
}

export type Setup5 = Setup9 & { d: Daemon };

const shownArg = (value: NewToolServerArg, id: string): ToolServerArg =>
  "text" in value
    ? value
    : kept("keep" in value.secret ? value.secret.keep : `new-${id}`);

function taken(id: string, { name, allProjects, setup }: NewToolServer) {
  const named = (list: { name: string; value: NewToolServerArg }[]) =>
    list.map((one) => ({ ...one, value: shownArg(one.value, one.name) }));
  return viewOf(
    id,
    setup.kind === "program"
      ? {
          ...setup,
          args: setup.args.map((arg, i) => shownArg(arg, i.toString())),
          env: named(setup.env),
        }
      : {
          kind: "service",
          address: setup.address,
          addressSecret: setup.addressSecret,
          header: setup.header,
          key: setup.key == null ? null : { valueId: "new-key" },
          headers: named(setup.headers),
        },
    { name, allProjects, hash: `saved-${id}` },
  );
}

function daemonOf(fr: FakeRelay, d: Daemon): void {
  const on = (
    method: AllowedMethod,
    answer: (p: Record<string, unknown>) => unknown,
  ) => {
    fr.on(method, (p) => {
      const no = d.refuse[method];
      if (no !== undefined) {
        throw no;
      }
      return answer(p);
    });
  };
  const change = (id: unknown, to: (s: ToolServerView) => ToolServerView) => {
    d.servers = d.servers.map((s) => (s.serverId === id ? to(s) : s));
    return {};
  };
  on("toolServers.list", (p) => ({
    status: d.status,
    servers: d.servers.filter(
      (one) => one.allProjects || one.projectId === p.projectId,
    ),
  }));
  on("toolServers.tools", (p) => ({
    tools: d.tools[p.serverId as string]?.map((one) => ({
      ...one,
      isCut: one.isCut ?? false,
    })),
  }));
  on("toolServers.refresh", () => ({ connection: null }));
  on("toolServers.add", (p) => {
    d.servers = [...d.servers, taken("added", p.server as NewToolServer)];
    return { serverId: "added" };
  });
  on("toolServers.edit", (p) =>
    change(p.serverId, (s) => ({
      ...taken(s.serverId, p.server as NewToolServer),
      on: s.on,
    })),
  );
  on("toolServers.setOn", (p) =>
    change(p.serverId, (s) => ({ ...s, on: p.on as boolean })),
  );
  on("toolServers.remove", (p) => {
    d.servers = d.servers.filter((s) => s.serverId !== p.serverId);
    return {};
  });
  for (const method of [
    "toolServers.acceptChange",
    "toolServers.putBack",
  ] as const) {
    on(method, () => {
      d.status = okStatus({ hash: HASH_2 });
      return {};
    });
  }
}

// A window over the made-up daemon.
export async function openWindow(
  o: Partial<Daemon> = {},
  { configure, ...opts }: Opts = {},
): Promise<Setup5> {
  const d: Daemon = {
    status: o.status ?? okStatus(),
    servers: o.servers ?? [],
    tools: o.tools ?? {},
    refuse: o.refuse ?? {},
  };
  const s = await open9({
    ...opts,
    configure: (fr, srv) => {
      daemonOf(fr, d);
      configure?.(fr, srv);
    },
  });
  return { ...s, d };
}

// Opens the page as the user does: the gear, then the button in the settings.
export async function openServers({
  stays,
  ...o
}: Partial<Daemon> & { stays?: "settings" } = {}): Promise<Setup5> {
  const s = await openWindow(o);
  await click(gear("alpha"));
  if (stays !== "settings") {
    await click(press(t("in.open")));
  }
  return s;
}

// The page in view; a form under a held change is there but hidden.
export function view(): HTMLElement {
  const all = Array.from(
    document.querySelectorAll<HTMLElement>("section.settings:not([hidden])"),
  );
  expect(all).toHaveLength(1);
  return must(all[0]);
}

export const words = (el: Element | null = view()): string =>
  must(el).textContent.replace(/\s+/g, " ").trim();

export const press = (
  name: string,
  at = 0,
  root: ParentNode = view(),
): HTMLButtonElement => button(root, name, at);

export const has = (name: string, root: ParentNode = view()): boolean =>
  buttons(root, name).length > 0;

export const title = (): string => words(view().querySelector("h1"));

export const row = (id: string): HTMLElement =>
  must(view().querySelector<HTMLElement>(`[data-server="${id}"]`));

export const stateOf = (id: string): string =>
  words(row(id).querySelector(".ts-state"));

export const onSwitch = (id: string): HTMLInputElement =>
  must(row(id).querySelector<HTMLInputElement>('input[type="checkbox"]'));

export const editButton = (id: string): HTMLButtonElement =>
  must(row(id).querySelector<HTMLButtonElement>(`[data-focus="edit-${id}"]`));

export const unfold = (id: string): Promise<void> =>
  click(must(row(id).querySelector(".fold")));

export async function openForm(id: string | null = null): Promise<void> {
  await click(id === null ? press(t("page.add")) : editButton(id));
}

export async function openAdd(
  kind: "program" | "service",
  o: Partial<Daemon> = {},
): Promise<Setup5> {
  const s = await openServers(o);
  await openForm();
  await pickKind(kind);
  return s;
}

export async function openEdit(
  server: ToolServerView,
  o: Partial<Daemon> = {},
): Promise<Setup5> {
  const s = await openServers({ servers: [server], ...o });
  await openForm(server.serverId);
  return s;
}

type Box = HTMLInputElement | HTMLTextAreaElement;

export const box = (
  key: ServerKey,
  at = 0,
  filling: Filling = {},
  root: HTMLElement = view(),
): Box =>
  must(
    within(root).getAllByLabelText(t(key, filling), { exact: true })[at],
  ) as Box;

export async function put(el: Element, value: string): Promise<void> {
  act(() => {
    fireEvent.change(el, { target: { value } });
  });
  await settle();
}

export const enter = (key: ServerKey, value: string, at = 0): Promise<void> =>
  put(box(key, at), value);

export const pickKind = (kind: "program" | "service"): Promise<void> =>
  click(box(kind === "program" ? "form.program" : "form.service"));

// The rows of one list: its boxes in the order they stand.
export function rowsOf(list: "args" | "env" | "headers"): {
  el: HTMLElement;
  name: Box | null;
  value: Box | null;
  secret: HTMLInputElement;
}[] {
  const group = within(view()).getByRole("group", { name: t(`form.${list}`) });
  return Array.from(group.querySelectorAll<HTMLElement>(".ts-val")).map(
    (el) => ({
      el,
      name: el.querySelector<Box>('[data-focus^="name-"]'),
      value: el.querySelector<Box>('[data-focus^="value-"]'),
      secret: must(
        el.querySelector<HTMLInputElement>('input[type="checkbox"]'),
      ),
    }),
  );
}

const ADD = {
  args: "form.addArg",
  env: "form.addEnv",
  headers: "form.addHeader",
} as const;

// "More options" holds the headers and is closed at first.
export async function showOptions(): Promise<void> {
  const fold = press(t("form.more"));
  if (fold.getAttribute("aria-expanded") !== "true") {
    await click(fold);
  }
}

export async function addRow(
  list: "args" | "env" | "headers",
  value: string,
  { name, secret }: { name?: string; secret?: boolean } = {},
): Promise<void> {
  if (list === "headers") {
    await showOptions();
  }
  await click(press(t(ADD[list])));
  const last = () => must(rowsOf(list).at(-1));
  if (secret !== undefined && last().secret.checked !== secret) {
    await click(last().secret);
  }
  if (name !== undefined) {
    await put(must(last().name), name);
  }
  await put(must(last().value), value);
}

export const saveButton = (): HTMLButtonElement => press(t("save.save"));
export const save = (): Promise<void> => click(saveButton());

// A paste into the JSON box, as the browser tells it.
export async function pasteJson(value: string): Promise<void> {
  const el = box("form.paste");
  act(() => {
    Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      "value",
    )?.set?.call(el, value);
    el.dispatchEvent(
      new InputEvent("input", { inputType: "insertFromPaste", bubbles: true }),
    );
  });
  await settle();
}

export const sentTo = (
  s: Setup5,
  method: AllowedMethod,
): Record<string, unknown>[] => s.fr.requests(method);

export function lastServer(s: Setup5): NewToolServer {
  const all = [
    ...sentTo(s, "toolServers.add"),
    ...sentTo(s, "toolServers.edit"),
  ];
  expect(all).toHaveLength(1);
  return must(all[0]).server as NewToolServer;
}

export const nothingSaved = (s: Setup5): void => {
  expect(sentTo(s, "toolServers.add")).toEqual([]);
  expect(sentTo(s, "toolServers.edit")).toEqual([]);
};

// The fields marked wrong, each with the words tied to it for a screen reader.
export function marked(): string[] {
  return Array.from(view().querySelectorAll('[aria-invalid="true"]'), (el) => {
    const ids = must(el.getAttribute("aria-describedby")).split(" ");
    const id = must(ids.find((one) => one.endsWith("-error")));
    return words(document.getElementById(id));
  });
}

// The question before something is lost, only where the user can see it.
export const question = (): HTMLElement | null =>
  within(view()).queryByRole("alertdialog", { name: t("leave.leave") });

export const changed = (s: Setup5, status = s.d.status): Promise<number> =>
  push(s, [note("toolServers.changed", status)]);

const CONSOLE = ["log", "info", "warn", "error", "debug"] as const;

export function watchConsole(): () => string {
  const spies = CONSOLE.map((name) =>
    vi.spyOn(console, name).mockImplementation(() => undefined),
  );
  return () =>
    spies
      .flatMap((spy) => spy.mock.calls.flat() as unknown[])
      .map((one) => (one instanceof Error ? (one.stack ?? "") : String(one)))
      .join("\n");
}

// Nothing entered is in the store, in web storage or in any call to the daemon.
export function notOutside(s: Setup5, marks: readonly string[]): void {
  const outside = JSON.stringify([
    s.store.getSnapshot(),
    s.fr.calls,
    Object.entries(window.localStorage),
    Object.entries(window.sessionStorage),
  ]);
  for (const mark of marks) {
    expect(outside).not.toContain(mark);
  }
}

// Once the form is gone, nothing of it is left in the window either.
export function nowhere(s: Setup5, marks: readonly string[]): void {
  for (const mark of marks) {
    n3Sweep(s.store, mark);
  }
}
