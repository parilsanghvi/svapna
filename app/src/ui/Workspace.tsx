// The chat header's workspace line, its details and the bring-back commands (P2.6 W1 to W4).
import { type ReactNode, useEffect, useState } from "react";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { ReadOnlyReason } from "../generated/ReadOnlyReason";
import type { WorkspaceState } from "../generated/WorkspaceState";
import type { CopySkip } from "../generated/CopySkip";
import type { IgnoredCopyReport } from "../generated/IgnoredCopyReport";
import type { InstallResult } from "../generated/InstallResult";
import {
  INSTALL_COPY,
  SKIP_COPY,
  SKIP_UNKNOWN,
  WORKSPACE_COPY,
  flagsCopy,
  installCopy,
  readOnlyCopy,
  reportCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { placeParts, samePlace } from "../model/catchUpCopy";
import { Escaped } from "./AskCard";
import { Words } from "./CatchUp";
import { announce } from "./Live";
import { SERVER_COPY } from "../model/serverCopy";
import { Button, type ButtonKind } from "./parts/Button";

// W3: what a read-only, failed or damaged chat says, in the header and on a refused edit.
export function readOnlyLine(
  state: WorkspaceState | null | undefined,
  reason: ReadOnlyReason | null | undefined,
): string | null {
  switch (state) {
    case "readOnly":
      return reason === "notLocal"
        ? readOnlyCopy(reason)
        : `${WORKSPACE_COPY.readOnly} ${readOnlyCopy(reason)}`;
    case "failed":
      return WORKSPACE_COPY.failed;
    case "damaged":
      return WORKSPACE_COPY.damaged;
    default:
      return null;
  }
}

// Q13: one Git Bash argument, single-quoted, with any embedded ' closed, escaped and reopened.
function quote(arg: string): string {
  return `'${arg.replaceAll("'", "'\\''")}'`;
}

// U4: says Copied for 1.5 s after the text reaches the clipboard.
export function CopyButton({
  text,
  kind = "link",
  label = WORKSPACE_COPY.copy,
}: {
  text: string;
  kind?: ButtonKind;
  label?: ReactNode;
}) {
  const [said, setSaid] = useState<string | null>(null);
  useEffect(() => {
    if (said === null) {
      return undefined;
    }
    const timer = window.setTimeout(() => {
      setSaid(null);
    }, 1500);
    return () => {
      window.clearTimeout(timer);
    };
  }, [said]);
  return (
    <Button
      kind={kind}
      className={kind === "link" ? "copy" : ""}
      onClick={() => {
        const say = (words: string) => {
          setSaid(words);
          announce(words);
        };
        void navigator.clipboard.writeText(text).then(
          () => {
            say(WORKSPACE_COPY.copied);
          },
          () => {
            say(WORKSPACE_COPY.notCopied);
          },
        );
      }}
    >
      {said ?? label}
    </Button>
  );
}

function Command({ text }: { text: string }) {
  return (
    <div className="ws-command">
      <code>
        <Escaped text={text} />
      </code>
      <CopyButton text={text} />
    </div>
  );
}

function Skips({ skipped }: { skipped: CopySkip[] }) {
  if (skipped.length === 0) {
    return null;
  }
  return (
    <>
      {WORKSPACE_COPY.skipped}
      <ul>
        {skipped.map((k) => (
          <li key={`${k.path}:${k.reason}`}>
            <code>
              <Escaped text={k.path} />
            </code>{" "}
            ({SKIP_COPY[k.reason] ?? SKIP_UNKNOWN})
          </li>
        ))}
      </ul>
    </>
  );
}

// O9 I3: what the install changed or what svapna put back, and the flags it raised.
function InstallDetails({ r }: { r: InstallResult }) {
  const lists = [
    {
      title: INSTALL_COPY.changed,
      paths: r.changed,
      more: r.changedMore,
    },
    { title: INSTALL_COPY.reset, paths: r.reset, more: r.resetMore },
  ].filter((l) => l.paths.length + l.more > 0);
  return (
    <>
      {lists.map((l) => (
        <div key={l.title} className="ws-skipped">
          {l.title}
          <ul>
            {l.paths.map((p) => (
              <li key={p.path}>
                <code>
                  <Escaped text={p.path} />
                </code>
              </li>
            ))}
          </ul>
          {l.more > 0 && <div>{INSTALL_COPY.more(l.more)}</div>}
        </div>
      ))}
      {r.flags.length > 0 && <div>{flagsCopy(r.flags)}</div>}
    </>
  );
}

// O9 I4: the ignored files copied in, and what was left out.
function IgnoredDetails({ r }: { r: IgnoredCopyReport }) {
  if (r.held) {
    return <div className="ws-skipped">{INSTALL_COPY.copyHeld}</div>;
  }
  return (
    <div className="ws-skipped">
      <div>
        {r.listFailed
          ? INSTALL_COPY.copyListFailed
          : INSTALL_COPY.copied(r.copied, r.bytes)}
      </div>
      {r.timedOut && <div>{INSTALL_COPY.copyTimedOut}</div>}
      <Skips skipped={r.skipped} />
      {r.capSkipped > 0 && <div>{INSTALL_COPY.capped(r.capSkipped)}</div>}
      {r.more > 0 && <div>{INSTALL_COPY.more(r.more)}</div>}
    </div>
  );
}

// O9 I2: a quiet line for how the install ended; a failed workspace can only read, so there the agent can't run it.
function InstallOutcome({
  r,
  readOnly,
}: {
  r: InstallResult;
  readOnly: boolean;
}) {
  return (
    <div className="ws-install">
      {installCopy(r)}
      {r.outcome !== "passed" && !readOnly && ` ${INSTALL_COPY.goesOn}`}
    </div>
  );
}

function Installing({ store, chatId }: { store: AppStore; chatId: string }) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const stopping = useAppState(store, (s) => s.installStops[chatId] === true);
  return (
    <div className="ws-line">
      {INSTALL_COPY.installing}{" "}
      <Button
        kind="link"
        className="ws-toggle"
        disabled={!connected || stopping}
        onClick={() => {
          void store.stopInstall(chatId);
        }}
      >
        {INSTALL_COPY.stop}
      </Button>
    </div>
  );
}

function Details({
  w,
  commits,
}: {
  w: ChatWorkspaceParams;
  commits: string[];
}) {
  const path = w.path ?? null;
  const branch = w.branch ?? null;
  const skipped = w.report?.skipped ?? [];
  const first = w.baseCommit?.slice(0, 7) ?? null;
  const report = copiedAtStart(w, false);
  const fetch =
    path !== null && branch !== null
      ? `git fetch ${quote(path)} ${quote(branch)}`
      : null;
  return (
    <div className="ws-details">
      {branch !== null && (
        <div className="ws-field">
          {WORKSPACE_COPY.branch}:{" "}
          <code>
            <Escaped text={branch} />
          </code>
          <CopyButton text={branch} />
        </div>
      )}
      {path !== null && (
        <div className="ws-field">
          {WORKSPACE_COPY.path}:{" "}
          <code>
            <Escaped text={path} />
          </code>
          <CopyButton text={path} />
        </div>
      )}
      {first !== null && (
        <div className="ws-field">
          {WORKSPACE_COPY.firstCommit}: <code>{first}</code>
        </div>
      )}
      {report !== null && (
        <div className="ws-field">
          {WORKSPACE_COPY.copiedAtStart}: {report}
        </div>
      )}
      {skipped.length > 0 && (
        <div className="ws-skipped">
          <Skips skipped={skipped} />
        </div>
      )}
      {w.report?.ignored != null && <IgnoredDetails r={w.report.ignored} />}
      {w.install != null && <InstallDetails r={w.install} />}
      {fetch !== null && (
        <div className="ws-bring-back">
          <p>{WORKSPACE_COPY.bringBack}</p>
          <p>{WORKSPACE_COPY.cherryPick}</p>
          <Command text={fetch} />
          {commits.length > 0 && (
            <Command text={`git cherry-pick ${commits.join(" ")}`} />
          )}
          {commits.length > 0 && (
            <>
              <p>{WORKSPACE_COPY.patch}</p>
              <Command text={fetch} />
              {commits.map((c) => (
                <Command
                  key={c}
                  text={`git diff --binary ${c}^ ${c} | git apply`}
                />
              ))}
            </>
          )}
        </div>
      )}
    </div>
  );
}

function copiedAtStart(w: ChatWorkspaceParams, copiedIn = true): string | null {
  return w.report == null
    ? null
    : reportCopy(w.report.copied, w.report.deleted, w.report.bytes, copiedIn);
}

// Catch-up A6: the chat's branch, the folder's while it is another one, and the first commit only while it says where the copy is.
function CopyWords({
  w,
  pickedUp,
  justMoved,
}: {
  w: ChatWorkspaceParams;
  pickedUp: boolean;
  justMoved: boolean;
}) {
  const own = w.chatBranch ?? null;
  const folder = w.folderBranch ?? null;
  const away = own !== null && folder !== null && !samePlace(own, folder);
  if (own !== null && justMoved && !away) {
    return <Words parts={[WORKSPACE_COPY.onBranch, ...placeParts(own)]} />;
  }
  const start = {
    branch: w.sourceBranch ?? null,
    headCommit: w.baseCommit ?? null,
  };
  const at = own ?? start;
  const short = start.headCommit?.slice(0, 7) ?? null;
  const first = !away && !pickedUp && short !== null && samePlace(at, start);
  const from =
    at.branch !== null || (own !== null && !first) ? placeParts(at) : null;
  const report =
    away || pickedUp || !samePlace(at, start) ? null : copiedAtStart(w);
  return (
    <>
      {"Working on a private copy"}
      {from !== null && <Words parts={[" from ", ...from]} />}
      {away && (
        <Words
          parts={[WORKSPACE_COPY.yourFolder, ...placeParts(folder), ")"]}
        />
      )}
      {first && (
        <>
          {" at "}
          <code>{short}</code>
        </>
      )}
      {report !== null && ` · ${report}`}
    </>
  );
}

export function WorkspaceLine({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const [open, setOpen] = useState(false);
  const w = useAppState(store, (s) => s.workspaces[chatId]);
  const listed = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.workspaceState ?? null,
  );
  const commits = useAppState(
    store,
    (s) => s.views[chatId]?.taskCommits ?? EMPTY,
  );
  const pickedUp = useAppState(
    store,
    (s) => s.views[chatId]?.pickedUp ?? false,
  );
  const justMoved = useAppState(
    store,
    (s) => s.views[chatId]?.justMoved ?? false,
  );
  const state = w?.state ?? listed;
  // V2.6 MCP5 B11: read-only holds for the folder, not for what a service does.
  const hasService = useAppState(store, (s) => {
    const project = s.sidebar[chatId]?.info.projectId ?? "";
    const servers = s.servers.lists[project] ?? [];
    return servers.some((one) => one.on && one.setup.kind === "service");
  });
  const toggle = (className: string) => (
    <Button
      kind="link"
      className={className}
      aria-expanded={open}
      onClick={() => {
        setOpen(!open);
      }}
    >
      {open ? WORKSPACE_COPY.hide : WORKSPACE_COPY.details}
    </Button>
  );
  if (state === "preparing" && w?.stage === "installing") {
    return <Installing store={store} chatId={chatId} />;
  }
  if (state === "preparing") {
    return <div className="ws-line">{WORKSPACE_COPY.preparing}</div>;
  }
  const readOnly = readOnlyLine(state, w?.reason);
  const onlyHere = state === "readOnly" && hasService;
  if (readOnly !== null) {
    return (
      <>
        <div className={open ? "ws-line read-only open" : "ws-line read-only"}>
          {readOnly}
          {onlyHere && ` ${SERVER_COPY["ro.services"]}`}
          {state !== "readOnly" &&
            w?.message !== undefined &&
            w.message !== null &&
            w.message !== "" && (
              <div className="ws-message">
                <Escaped text={w.message} />
              </div>
            )}
          {w?.install != null && <InstallOutcome r={w.install} readOnly />}
        </div>
        {onlyHere && !open && (
          <span className="ro-short">{SERVER_COPY["ro.short"]}</span>
        )}
        {toggle("ws-toggle ws-peek")}
      </>
    );
  }
  if (w?.kind !== "clone") {
    return null;
  }
  return (
    <div className={open ? "ws-line copy-line open" : "ws-line copy-line"}>
      <span>
        <CopyWords w={w} pickedUp={pickedUp} justMoved={justMoved} />
      </span>{" "}
      {toggle("ws-toggle")}
      {w.install != null && <InstallOutcome r={w.install} readOnly={false} />}
      {open && <Details w={w} commits={commits} />}
    </div>
  );
}

const EMPTY: string[] = [];
