// What the window knows of the MCP servers and what it asks of them (V2.6 MCP5 5b); no secret passes through its state.
import type { NewToolServer } from "../generated/NewToolServer";
import type { ToolServerProblem } from "../generated/ToolServerProblem";
import type { ToolServersAddResult } from "../generated/ToolServersAddResult";
import type { ToolServersListRead } from "../generated/ToolServersListRead";
import type { ToolServersListResult } from "../generated/ToolServersListResult";
import type { ToolServersStatus } from "../generated/ToolServersStatus";
import type { ToolServersToolsResult } from "../generated/ToolServersToolsResult";
import type { ToolServerTool } from "../generated/ToolServerTool";
import type { ToolServerView } from "../generated/ToolServerView";
import { type AllowedMethod, reasonOf } from "../relay/types";
import { settingsErrorCopy } from "./copy";
import { SERVER_COPY, type ServerKey, serverText } from "./serverCopy";
import type { ServerRefusal } from "./serverForm";
import { hasPlaceholder } from "./toolServerBlock";

export type RowWork = "switch" | "delete" | "read";

export interface ServerRowState {
  work: RowWork | null;
  error: string | null;
}

export interface ServersState {
  // The list file, one for all projects.
  status: ToolServersStatus | null;
  // By project.
  lists: Readonly<Record<string, readonly ToolServerView[]>>;
  loadError: string | null;
  // By server; `null` while nothing was ever read of it.
  tools: Readonly<Record<string, readonly ToolServerTool[] | null>>;
  rows: Readonly<Record<string, ServerRowState>>;
  // The held change while it is on the page: whether it became another one, and the user's decision.
  isChangedAgain: boolean;
  decision: { isBusy: boolean; error: string | null };
}

export const NO_SERVERS: ServersState = {
  status: null,
  lists: {},
  loadError: null,
  tools: {},
  rows: {},
  isChangedAgain: false,
  decision: { isBusy: false, error: null },
};

export const IDLE_ROW: ServerRowState = { work: null, error: null };

// What a Save came to: `line` stands above the button, `field` at its field.
export type SaveResult =
  | { kind: "saved" }
  | { kind: "field"; refusal: ServerRefusal }
  | { kind: "held" }
  | { kind: "moved" }
  | { kind: "gone" }
  | { kind: "line"; text: string };

export interface ServersHost {
  req: <T>(method: AllowedMethod, params: object) => Promise<T>;
  connected: () => boolean;
  servers: () => ServersState;
  set: (servers: ServersState) => void;
  // The project whose servers are on screen.
  shown: () => string | null;
  // That of the open MCP servers page.
  page: () => string | null;
  // That of the open chat.
  chat: () => string | null;
}

const SAVE_LINE: Partial<Record<string, ServerKey>> = {
  toolServersUnreadable: "save.unreadable",
  keyNotStored: "save.keyNotStored",
  keyUnavailable: "save.keyUnavailable",
};

// A refusal of the whole list or of one server's values has no field in the form.
const WHOLE: Partial<Record<string, ServerKey>> = {
  servers: "save.servers",
  values: "save.values",
  file: "save.full",
  // One server with all it holds.
  record: "save.tooMuch",
};

function saveFault(e: unknown): SaveResult {
  const reason = reasonOf(e);
  switch (reason) {
    case "toolServersHeld":
      return { kind: "held" };
    case "outOfDate":
      return { kind: "moved" };
    case "unknownServer":
      return { kind: "gone" };
    case "invalidServer":
    case "enterKeyAgain": {
      const { data } = e as {
        data: {
          field?: string | null;
          problem?: ToolServerProblem | null;
          message?: string | null;
        };
      };
      const field = data.field ?? "";
      const whole = WHOLE[field];
      return whole === undefined
        ? {
            kind: "field",
            refusal: {
              field,
              problem: data.problem ?? null,
              letters: data.message ?? null,
            },
          }
        : { kind: "line", text: serverText(whole) };
    }
    default: {
      const line = SAVE_LINE[reason ?? ""];
      return {
        kind: "line",
        text: line === undefined ? settingsErrorCopy(e) : serverText(line),
      };
    }
  }
}

function pressError(e: unknown): string {
  switch (reasonOf(e)) {
    case "toolServersHeld":
      return serverText("held.wait");
    case "toolServersUnreadable":
      return serverText("bad.line");
    case "unknownServer":
      return serverText("save.gone");
    default:
      return settingsErrorCopy(e);
  }
}

// What the page shows of a held change. The user's own switch and what a server answers in the meantime don't make it another one.
function shownChange({ changes }: ToolServersStatus): string {
  const what = (server: ToolServerView | null | undefined, isAfter: boolean) =>
    server == null
      ? null
      : [
          server.name,
          server.setup,
          server.allProjects,
          server.projectId,
          isAfter && server.on,
        ];
  return JSON.stringify(
    (changes ?? []).map(({ serverId, change, before, after }) => [
      serverId,
      change,
      what(before, false),
      what(after, true),
    ]),
  );
}

export class ServersBook {
  private loadNo = 0;
  private lastLoad: Promise<void> = Promise.resolve();
  // The held change as it was last on the page, also over a lost connection.
  private lastHeld: string | null = null;
  private readonly toolLoads = new Map<string, number>();

  constructor(private readonly host: ServersHost) {}

  private patch(patch: Partial<ServersState>): void {
    this.host.set({ ...this.host.servers(), ...patch });
  }

  private setRow(id: string, row: ServerRowState): void {
    this.patch({ rows: { ...this.host.servers().rows, [id]: row } });
  }

  row(id: string): ServerRowState {
    return this.host.servers().rows[id] ?? IDLE_ROW;
  }

  // A chat only needs to know whether a change waits and whether a service is on.
  need(project: string): void {
    const { lists, status } = this.host.servers();
    if (status === null || lists[project] === undefined) {
      void this.load(project);
    }
  }

  // A page that opens starts without what an earlier visit said.
  open(project: string): void {
    this.lastHeld = null;
    this.patch({
      loadError: null,
      rows: {},
      isChangedAgain: false,
      decision: NO_SERVERS.decision,
    });
    void this.load(project);
  }

  private noteStatus(status: ToolServersStatus): void {
    const { status: was, isChangedAgain, decision } = this.host.servers();
    const held = status.state === "changedOutside" ? shownChange(status) : null;
    const isAnother =
      held !== null && this.lastHeld !== null && held !== this.lastHeld;
    this.lastHeld = held;
    const isSame = was?.state === status.state && was.hash === status.hash;
    this.patch({
      status,
      isChangedAgain: held !== null && (isChangedAgain || isAnother),
      decision: isSame ? decision : { ...decision, error: null },
    });
  }

  load(project: string): Promise<void> {
    this.lastLoad = this.read(project);
    return this.lastLoad;
  }

  // As `load`, and also for a reading that began meanwhile, whose answer counts then.
  private async loadFully(project: string): Promise<void> {
    let mine: Promise<void> | null = this.load(project);
    while (mine !== null) {
      await mine;
      mine = mine === this.lastLoad ? null : this.lastLoad;
    }
  }

  // Only the newest answer counts.
  private async read(project: string): Promise<void> {
    if (!this.host.connected()) {
      return;
    }
    this.loadNo += 1;
    const no = this.loadNo;
    try {
      const { status, servers } = await this.host.req<ToolServersListResult>(
        "toolServers.list",
        { projectId: project },
      );
      if (no !== this.loadNo) {
        return;
      }
      this.noteStatus(status);
      this.patch({
        loadError: null,
        lists: { ...this.host.servers().lists, [project]: servers },
      });
    } catch (e) {
      if (no === this.loadNo) {
        this.patch({ loadError: settingsErrorCopy(e) });
      }
    }
  }

  private reload(): void {
    const project = this.host.shown() ?? this.host.chat();
    if (project !== null) {
      void this.load(project);
    }
  }

  onChanged(status: ToolServersStatus): void {
    this.noteStatus(status);
    // What was read for other projects may be out of date now; it is read again when they are opened.
    const project = this.host.shown() ?? this.host.chat() ?? "";
    const { [project]: own } = this.host.servers().lists;
    this.patch({ lists: own === undefined ? {} : { [project]: own } });
    void this.reloadWithTools();
  }

  // A changed entry starts without tools, so the ones on the page are asked for again (B10).
  private async reloadWithTools(): Promise<void> {
    const project = this.host.page();
    if (project === null) {
      this.reload();
      return;
    }
    await this.loadFully(project);
    if (this.host.page() !== project) {
      return;
    }
    const { lists, tools } = this.host.servers();
    for (const { serverId } of lists[project] ?? []) {
      if (serverId in tools) {
        void this.loadTools(project, serverId);
      }
    }
  }

  onListRead({ serverId }: ToolServersListRead): void {
    const project = this.host.shown();
    if (project === null) {
      return;
    }
    void this.load(project);
    if (serverId in this.host.servers().tools) {
      void this.loadTools(project, serverId);
    }
  }

  // A daemon that is back may hold another list, and nothing that was asked of the last one is answered any more.
  onConnected(): void {
    const { tools } = this.host.servers();
    this.patch({
      status: null,
      rows: {},
      decision: NO_SERVERS.decision,
    });
    this.reload();
    const project = this.host.shown();
    if (project !== null) {
      for (const id of Object.keys(tools)) {
        void this.loadTools(project, id);
      }
    }
  }

  async loadTools(project: string, id: string): Promise<void> {
    if (!this.host.connected()) {
      return;
    }
    const no = (this.toolLoads.get(id) ?? 0) + 1;
    this.toolLoads.set(id, no);
    try {
      const { tools } = await this.host.req<ToolServersToolsResult>(
        "toolServers.tools",
        { projectId: project, serverId: id },
      );
      if (this.toolLoads.get(id) === no) {
        this.patch({
          tools: { ...this.host.servers().tools, [id]: tools ?? null },
        });
      }
    } catch (e) {
      if (this.toolLoads.get(id) === no) {
        this.setRow(id, { ...this.row(id), error: pressError(e) });
      }
    }
  }

  private async press(
    id: string,
    work: RowWork,
    method: AllowedMethod,
    params: object,
  ): Promise<boolean> {
    if (!this.host.connected() || this.row(id).work !== null) {
      return false;
    }
    this.setRow(id, { work, error: null });
    try {
      await this.host.req(method, { serverId: id, ...params });
      this.setRow(id, IDLE_ROW);
      return true;
    } catch (e) {
      this.setRow(id, { work: null, error: pressError(e) });
      return false;
    } finally {
      this.reload();
    }
  }

  async setOn(id: string, on: boolean): Promise<void> {
    await this.press(id, "switch", "toolServers.setOn", { on });
  }

  async remove(id: string): Promise<void> {
    await this.press(id, "delete", "toolServers.remove", {});
  }

  // Asks a service for its tools now; what came of it is in the list.
  async refresh(project: string, id: string): Promise<void> {
    const isRead = await this.press(id, "read", "toolServers.refresh", {
      projectId: project,
    });
    if (isRead && id in this.host.servers().tools) {
      await this.loadTools(project, id);
    }
  }

  async add(project: string, server: NewToolServer): Promise<SaveResult> {
    return this.save(project, async () => {
      const { serverId } = await this.host.req<ToolServersAddResult>(
        "toolServers.add",
        { projectId: project, server },
      );
      return serverId;
    });
  }

  async edit(
    project: string,
    { serverId, hash }: ToolServerView,
    server: NewToolServer,
  ): Promise<SaveResult> {
    return this.save(project, async () => {
      await this.host.req("toolServers.edit", { serverId, base: hash, server });
      return serverId;
    });
  }

  private async save(
    project: string,
    send: () => Promise<string>,
  ): Promise<SaveResult> {
    try {
      const id = await send();
      await this.loadFully(project);
      const own = this.host.servers().lists[project] ?? [];
      const saved = own.find((server) => server.serverId === id);
      if (saved?.on === true && saved.setup.kind === "service") {
        void this.refresh(project, id);
      }
      return { kind: "saved" };
    } catch (e) {
      const result = saveFault(e);
      if (result.kind !== "field") {
        void this.load(project);
      }
      return result;
    }
  }

  // Accept or "Put it back", for the change the user saw.
  async decide(accepts: boolean): Promise<void> {
    const { status, decision } = this.host.servers();
    const hash = status?.hash;
    if (!this.host.connected() || decision.isBusy || hash == null) {
      return;
    }
    this.patch({ decision: { isBusy: true, error: null } });
    try {
      await this.host.req(
        accepts ? "toolServers.acceptChange" : "toolServers.putBack",
        { hash },
      );
      this.patch({ decision: NO_SERVERS.decision, isChangedAgain: false });
    } catch (e) {
      const isAnother = reasonOf(e) === "hashMismatch";
      this.patch({
        decision: { isBusy: false, error: isAnother ? null : pressError(e) },
        isChangedAgain: isAnother || this.host.servers().isChangedAgain,
      });
    }
    this.reload();
  }
}

// Whether a server is part of the change that waits; then only the decision can change it.
export function isInChange(
  status: ToolServersStatus | null,
  id: string,
): boolean {
  return (
    status?.state === "changedOutside" &&
    (status.changes ?? []).some((change) => change.serverId === id)
  );
}

export const hasProblem = (server: ToolServerView): boolean =>
  server.on &&
  (server.connection?.failure != null ||
    needsKey(server) ||
    unfilled(server) !== null);

// A saved value of it can't be used any more.
export function needsKey({ setup, connection }: ToolServerView): boolean {
  if (connection?.failure?.kind === "enterKeyAgain") {
    return true;
  }
  const isLost = (kept: { state?: string | null } | null | undefined) =>
    kept?.state === "enterAgain";
  const values =
    setup.kind === "service"
      ? setup.headers.map(({ value }) => value)
      : [...setup.args, ...setup.env.map(({ value }) => value)];
  return (
    values.some((value) => "kept" in value && isLost(value.kept)) ||
    (setup.kind === "service" &&
      (isLost(setup.key) || isLost(setup.addressRest)))
  );
}

// The first field that still holds a placeholder from a server's docs.
export function unfilled({ setup }: ToolServerView): string | null {
  const named = (
    values: readonly { name: string; value: { text: string } | object }[],
  ) =>
    values.find(({ value }) => "text" in value && hasPlaceholder(value.text))
      ?.name ?? null;
  if (setup.kind === "service") {
    return hasPlaceholder(setup.address)
      ? SERVER_COPY["more.address"]
      : named(setup.headers);
  }
  if (hasPlaceholder(setup.command)) {
    return SERVER_COPY["more.command"];
  }
  const arg = setup.args.findIndex(
    (value) => "text" in value && hasPlaceholder(value.text),
  );
  return arg === -1 ? named(setup.env) : serverText("form.arg", { n: arg + 1 });
}
