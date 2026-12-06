// The chat header's workspace line, its details and the bring-back commands (P2.6 W1 to W4).
import { useEffect, useState } from "react";
import type { ChatWorkspaceParams } from "../generated/ChatWorkspaceParams";
import type { ReadOnlyReason } from "../generated/ReadOnlyReason";
import type { WorkspaceState } from "../generated/WorkspaceState";
import {
  SKIP_COPY,
  WORKSPACE_COPY,
  readOnlyCopy,
  reportCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";

// W3: what a read-only, failed or damaged chat says, in the header and on a refused edit.
export function readOnlyLine(
  state: WorkspaceState | null | undefined,
  reason: ReadOnlyReason | null | undefined,
): string | null {
  switch (state) {
    case "readOnly":
      return `${WORKSPACE_COPY.readOnly} ${readOnlyCopy(reason)}`;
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
export function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) {
      return undefined;
    }
    const timer = window.setTimeout(() => {
      setCopied(false);
    }, 1500);
    return () => {
      window.clearTimeout(timer);
    };
  }, [copied]);
  return (
    <button
      type="button"
      className="copy"
      onClick={() => {
        void navigator.clipboard
          .writeText(text)
          .then(() => {
            setCopied(true);
          })
          .catch(() => undefined);
      }}
    >
      {copied ? WORKSPACE_COPY.copied : WORKSPACE_COPY.copy}
    </button>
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
      {skipped.length > 0 && (
        <div className="ws-skipped">
          {WORKSPACE_COPY.skipped}
          <ul>
            {skipped.map((k) => (
              <li key={`${k.path}:${k.reason}`}>
                <code>
                  <Escaped text={k.path} />
                </code>{" "}
                ({SKIP_COPY[k.reason]})
              </li>
            ))}
          </ul>
        </div>
      )}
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
  const state = w?.state ?? listed;
  if (state === "preparing") {
    return <div className="ws-line">{WORKSPACE_COPY.preparing}</div>;
  }
  const readOnly = readOnlyLine(state, w?.reason);
  if (readOnly !== null) {
    return (
      <div className="ws-line read-only">
        {readOnly}
        {state !== "readOnly" &&
          w?.message !== undefined &&
          w.message !== null &&
          w.message !== "" && (
            <div className="ws-message">
              <Escaped text={w.message} />
            </div>
          )}
      </div>
    );
  }
  if (w?.kind !== "clone") {
    return null;
  }
  const short =
    w.baseCommit === undefined || w.baseCommit === null
      ? null
      : w.baseCommit.slice(0, 7);
  const report =
    w.report === undefined || w.report === null
      ? null
      : reportCopy(w.report.copied, w.report.deleted, w.report.bytes);
  return (
    <div className="ws-line">
      <span>
        {"Working on a private copy"}
        {w.sourceBranch !== undefined && w.sourceBranch !== null && (
          <>
            {" from "}
            <code>
              <Escaped text={w.sourceBranch} />
            </code>
          </>
        )}
        {short !== null && (
          <>
            {" at "}
            <code>{short}</code>
          </>
        )}
        {report !== null && ` · ${report}`}
      </span>{" "}
      <button
        type="button"
        className="ws-toggle"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        {open ? WORKSPACE_COPY.hide : WORKSPACE_COPY.details}
      </button>
      {open && <Details w={w} commits={commits} />}
    </div>
  );
}

const EMPTY: string[] = [];
