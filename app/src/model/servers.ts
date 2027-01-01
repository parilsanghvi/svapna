// What the window knows of the MCP servers and what it asks of them (V2.6 MCP5 5b); no secret passes through its state.
import type { NewToolServer } from "../generated/NewToolServer";
import type { ToolServerProblem } from "../generated/ToolServerProblem";
import type { ToolServersAddResult } from "../generated/ToolServersAddResult";
import type { ToolServerFailure } from "../generated/ToolServerFailure";
import type { ToolServerSignInState } from "../generated/ToolServerSignInState";
import type { ToolServersListRead } from "../generated/ToolServersListRead";
import type { ToolServersListResult } from "../generated/ToolServersListResult";
import type { ToolServersSignInResult } from "../generated/ToolServersSignInResult";
import type { ToolServersStatus } from "../generated/ToolServersStatus";
import type { ToolServersToolsResult } from "../generated/ToolServersToolsResult";
import type { ToolServerTool } from "../generated/ToolServerTool";
import type { ToolServerView } from "../generated/ToolServerView";
import { type AllowedMethod, reasonOf } from "../relay/types";
import { settingsErrorCopy } from "./copy";
import { SERVER_COPY, type ServerKey, serverText } from "./serverCopy";
import { type ServerRefusal, isOnThisPc } from "./serverForm";
import { hasPlaceholder } from "./toolServerBlock";

export type RowWork = "switch" | "delete" | "read" | "signIn" | "signOut";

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
  // In the user's browser.
  openUrl: (url: string) => Promise<void>;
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
  // By server, the number of its newest press; only that one may open the browser.
  private readonly signIns = new Map<string, number>();
  private readonly cancels = new Set<string>();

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
    if (!this.host.connected() || isBusy(this.row(id).work)) {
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

  private nextSignIn(id: string): number {
    const no = (this.signIns.get(id) ?? 0) + 1;
    this.signIns.set(id, no);
    return no;
  }

  // Ends with the row as the list has it, so nothing of the last state shows in between.
  private async endSignIn(
    project: string,
    id: string,
    no: number,
    error: string | null,
  ): Promise<void> {
    await this.loadFully(project);
    const { work } = this.row(id);
    if (this.signIns.get(id) === no) {
      this.setRow(id, { work: work === "signIn" ? null : work, error });
    }
  }

  // The window that pressed opens the link, once; every other one only shows it (V2.6 MCP6 S6).
  async signIn(project: string, id: string): Promise<void> {
    if (!this.host.connected() || this.row(id).work !== null) {
      return;
    }
    const no = this.nextSignIn(id);
    this.setRow(id, { work: "signIn", error: null });
    let error: string | null = null;
    try {
      const { link } = await this.host.req<ToolServersSignInResult>(
        "toolServers.signIn",
        { projectId: project, serverId: id },
      );
      if (link != null && canOpen(link) && this.signIns.get(id) === no) {
        await this.host.openUrl(link).catch(() => {
          error = serverText("del.failed");
        });
      }
    } catch (e) {
      error = pressError(e);
    }
    await this.endSignIn(project, id, no, error);
  }

  // "Open again".
  async openLink(id: string, link: string): Promise<void> {
    this.setRow(id, { ...this.row(id), error: null });
    await this.host.openUrl(link).catch(() => {
      this.setRow(id, { ...this.row(id), error: serverText("del.failed") });
    });
  }

  async cancelSignIn(project: string, id: string): Promise<void> {
    if (!this.host.connected() || this.cancels.has(id)) {
      return;
    }
    this.cancels.add(id);
    const no = this.nextSignIn(id);
    let error: string | null = null;
    try {
      await this.host.req("toolServers.cancelSignIn", {
        projectId: project,
        serverId: id,
      });
    } catch (e) {
      error = pressError(e);
    }
    await this.endSignIn(project, id, no, error);
    this.cancels.delete(id);
  }

  // Whether it is signed out now, by this press or by another window.
  async signOut(project: string, id: string): Promise<boolean> {
    if (!this.host.connected() || isBusy(this.row(id).work)) {
      return false;
    }
    this.setRow(id, { work: "signOut", error: null });
    let error: string | null = null;
    try {
      await this.host.req("toolServers.signOut", {
        projectId: project,
        serverId: id,
      });
    } catch (e) {
      error = pressError(e);
    }
    await this.loadFully(project);
    const server = this.host
      .servers()
      .lists[project]?.find(({ serverId }) => serverId === id);
    if (server === undefined || !hasSignIn(server)) {
      error = null;
    }
    this.setRow(id, { work: null, error });
    return error === null;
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

// A sign-in that looks for its page doesn't hold up the switch or Delete, which end it.
export const isBusy = (work: RowWork | null): boolean =>
  work !== null && work !== "signIn";

// The daemon checked the link; the window opens nothing else than a web page all the same.
export function canOpen(link: string): boolean {
  const url = URL.canParse(link) ? new URL(link) : null;
  return (
    url?.protocol === "https:" ||
    (url?.protocol === "http:" && isOnThisPc(link))
  );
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

const SIGNING: ReadonlySet<ToolServerSignInState> = new Set([
  "finding",
  "waiting",
  "finishing",
]);

// What a server's row says of its sign-in: its state, or `failed` after an attempt and `more` when a call needed more than it covers.
export type SignStage = ToolServerSignInState | "failed" | "more";

export function signStage(
  server: ToolServerView,
  work: RowWork | null = null,
): SignStage | null {
  const { signIn, on } = server;
  const state = signIn?.state;
  if (!on) {
    return null;
  }
  if (state !== undefined && SIGNING.has(state)) {
    return state;
  }
  if (work === "signIn") {
    return "finding";
  }
  if (signIn == null || needsKey(server) || unfilled(server) !== null) {
    return null;
  }
  if (signIn.fault != null) {
    return "failed";
  }
  return signIn.state === "done" && asksMore(server) ? "more" : signIn.state;
}

const asksMore = ({ signIn, connection }: ToolServerView): boolean =>
  (signIn?.needsMore ?? []).length > 0 ||
  connection?.failure?.kind === "needsMoreRights";

// The page counts these apart from the ones with a problem.
export function needsSignIn(server: ToolServerView): boolean {
  const stage = signStage(server);
  return stage === "failed"
    ? server.signIn?.state !== "done" || asksMore(server)
    : stage !== null && stage !== "done" && stage !== "unavailable";
}

// Whether a sign-in counts at this stage, so the row also says how the last reading went.
export const showsReading = (
  { signIn }: ToolServerView,
  stage: SignStage | null,
): boolean =>
  stage === null ||
  stage === "done" ||
  stage === "more" ||
  (stage === "failed" && signIn?.state === "done");

// What a new sign-in repairs is said by the sign-in's own line.
export const shownFailure = (
  server: ToolServerView,
  stage: SignStage | null,
): ToolServerFailure | null => {
  const failure = server.connection?.failure ?? null;
  return showsReading(server, stage) &&
    !(stage !== null && failure?.kind === "needsMoreRights")
    ? failure
    : null;
};

export function hasProblem(server: ToolServerView): boolean {
  const stage = signStage(server);
  return (
    server.on &&
    (needsKey(server) ||
      unfilled(server) !== null ||
      stage === "unavailable" ||
      shownFailure(server, stage) !== null)
  );
}

// Whether svapna keeps a sign-in for it, also one that has run out or can't be read now.
export const hasSignIn = ({ signIn }: ToolServerView): boolean =>
  signIn != null &&
  (signIn.signedInAt != null ||
    signIn.state === "done" ||
    signIn.state === "again" ||
    signIn.state === "unavailable");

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
