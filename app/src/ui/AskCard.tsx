// The permission card and init offer inline in the chat, their keys, and the folded lines (P2.6 P1 to P9).
import { type RefObject, useEffect } from "react";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import { type AskRow, changeOf, choicesFor, liveAsk } from "../model/chat";
import { CARD_COPY, RULES_COPY, foldCopy, reasonCopy } from "../model/copy";
import { escapePieces } from "../model/escape";
import { type AppStore, useAppState } from "../model/store";

export function Escaped({ text }: { text: string }) {
  return (
    <>
      {escapePieces(text).map((p, i) =>
        "text" in p ? (
          p.text
        ) : (
          <span key={i} className="esc">
            {p.escape}
          </span>
        ),
      )}
    </>
  );
}

// Workspace-relative only when the summary starts with the workspace path and a separator, compared exactly (P2.6 P2).
function shownPath(summary: string, workspace: string | undefined): string {
  if (
    workspace !== undefined &&
    workspace !== "" &&
    (summary.startsWith(`${workspace}\\`) ||
      summary.startsWith(`${workspace}/`))
  ) {
    return summary.slice(workspace.length + 1);
  }
  return summary;
}

// The count treats CRLF, LF and a lone CR each as one break, a trailing break adding none (P2.6 Q13); only LF breaks the display.
function lineCount(text: string): number {
  if (text === "") {
    return 0;
  }
  const breaks = text.match(/\r\n|\r|\n/g)?.length ?? 0;
  return /[\r\n]$/.test(text) ? breaks : breaks + 1;
}

function linesOf(text: string): string[] {
  const lines = text.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") {
    lines.pop();
  }
  return lines;
}

const PREVIEW_LINES = 20;

const KEY_OF: Record<PermissionAnswer, string> = {
  allowOnce: "Y",
  allowForTask: "T",
  alwaysAllow: "A",
  deny: "N",
};

function label(row: AskRow, choice: PermissionAnswer): string {
  if (row.offer === "init") {
    return choice === "deny" ? CARD_COPY.no : CARD_COPY.yes;
  }
  switch (choice) {
    case "allowOnce":
      return CARD_COPY.allowOnce;
    case "allowForTask":
      return CARD_COPY.allowForTask;
    case "alwaysAllow":
      return CARD_COPY.alwaysAllow;
    case "deny":
      return CARD_COPY.deny;
  }
}

function Change({
  row,
  workspace,
}: {
  row: AskRow;
  workspace: string | undefined;
}) {
  const path = (
    <div className="ask-path mono">
      <Escaped text={shownPath(row.summary, workspace)} />
    </div>
  );
  const change = changeOf(row);
  switch (change.kind) {
    case "edit":
      return (
        <>
          {path}
          <pre className="ask-block ask-diff">
            {linesOf(change.oldString).map((l, i) => (
              <span key={`o${String(i)}`} className="del">
                {"- "}
                <Escaped text={l} />
              </span>
            ))}
            {linesOf(change.newString).map((l, i) => (
              <span key={`n${String(i)}`} className="add">
                {"+ "}
                <Escaped text={l} />
              </span>
            ))}
          </pre>
        </>
      );
    case "write": {
      const lines = linesOf(change.content);
      return (
        <>
          {path}
          <pre className="ask-block">
            <Escaped text={lines.slice(0, PREVIEW_LINES).join("\n")} />
          </pre>
          <div className="ask-count">
            {CARD_COPY.lines(lineCount(change.content))}
          </div>
        </>
      );
    }
    case "missing":
      return (
        <>
          {path}
          <div className="ask-count">{CARD_COPY.cantShow}</div>
        </>
      );
    case "none":
      return path;
  }
}

function Body({
  row,
  workspace,
}: {
  row: AskRow;
  workspace: string | undefined;
}) {
  if (row.offer === "init") {
    const [a, git, b, end] = CARD_COPY.initWhere;
    return (
      <p className="ask-text">
        {CARD_COPY.initQuestion} {a}
        <code>{git}</code>
        {b}
        <code>
          <Escaped text={row.folder} />
        </code>
        {end}
      </p>
    );
  }
  return (
    <>
      {row.tool === "run_shell" ? (
        <>
          <pre className="ask-block ask-command">
            <Escaped text={row.summary} />
          </pre>
          {row.description !== null && row.description !== "" && (
            <div className="ask-says">
              <span className="ask-label">{CARD_COPY.agentSays}</span>{" "}
              <span className="ask-description">
                <Escaped text={row.description} />
              </span>
            </div>
          )}
        </>
      ) : (
        <Change row={row} workspace={workspace} />
      )}
      <p className="ask-reason">{reasonCopy(row.tool, row.reasons)}</p>
      {row.alwaysAllow !== null && choicesFor(row).includes("alwaysAllow") && (
        <div className="ask-rule">
          {CARD_COPY.rule}{" "}
          <code>
            <Escaped text={row.alwaysAllow} />
          </code>
        </div>
      )}
    </>
  );
}

function Folded({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: AskRow;
}) {
  const undo = useAppState(store, (s) => s.undos[row.askId]);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const held = useAppState(store, (s) => {
    const projectId = s.sidebar[chatId]?.info.projectId;
    return (
      projectId !== undefined && s.rules[projectId]?.state === "changedOutside"
    );
  });
  if (row.status.state === "waiting") {
    return null;
  }
  const text = foldCopy(row.offer, row.status);
  const ruleId =
    row.status.state === "answered" && row.status.answer === "alwaysAllow"
      ? row.status.ruleId
      : null;
  if (ruleId === null) {
    return <div className="row quiet ask-folded">{text}</div>;
  }
  if (row.undone || undo?.phase === "done") {
    return <div className="row quiet ask-folded">{CARD_COPY.ruleRemoved}</div>;
  }
  if (undo?.phase === "gone") {
    return <div className="row quiet ask-folded">{CARD_COPY.ruleGone}</div>;
  }
  return (
    <div className="row quiet ask-folded">
      {text}{" "}
      {row.alwaysAllow !== null && (
        <code>
          <Escaped text={row.alwaysAllow} />
        </code>
      )}{" "}
      <button
        type="button"
        className="ask-undo ghost"
        disabled={!connected || undo?.phase === "sending"}
        onClick={() => {
          void store.undo(chatId, row.askId, ruleId);
        }}
      >
        {CARD_COPY.undo}
      </button>
      {held && <> {RULES_COPY.inactive}</>}
      {undo?.error != null && <div className="ask-error">{undo.error}</div>}
    </div>
  );
}

export function AskView({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: AskRow;
}) {
  const live = useAppState(
    store,
    (s) => liveAsk(s.views[chatId])?.askId === row.askId,
  );
  const answer = useAppState(store, (s) => s.answers[row.askId]);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const workspace = useAppState(store, (s) => s.workspacePaths[chatId]);
  if (row.status.state !== "waiting") {
    return <Folded store={store} chatId={chatId} row={row} />;
  }
  if (!live) {
    return null;
  }
  const chosen = answer?.choice ?? null;
  return (
    <div
      className={chosen === null ? "row ask-card" : "row ask-card pending"}
      data-ask-live={row.askId}
    >
      <Body row={row} workspace={workspace} />
      <div className="actions">
        {choicesFor(row).map((choice) => (
          <button
            key={choice}
            type="button"
            className={choice === "allowOnce" ? "accent" : undefined}
            disabled={!connected || chosen !== null}
            aria-pressed={chosen === choice}
            onClick={() => {
              void store.answer(chatId, row.askId, choice);
            }}
          >
            {label(row, choice)} <span className="hint">{KEY_OF[choice]}</span>
          </button>
        ))}
      </div>
      {answer?.error != null && <div className="ask-error">{answer.error}</div>}
    </div>
  );
}

function isTextField(el: Element | null): boolean {
  if (el === null) {
    return false;
  }
  if (el instanceof HTMLElement && el.isContentEditable) {
    return true;
  }
  return (
    el instanceof HTMLInputElement ||
    el instanceof HTMLTextAreaElement ||
    el instanceof HTMLSelectElement
  );
}

function choiceOfKey(e: KeyboardEvent): PermissionAnswer | null {
  const key = /^[a-z]$/i.test(e.key) ? e.key.toLowerCase() : null;
  if (key === "y" || (key === null && e.code === "KeyY")) {
    return "allowOnce";
  }
  if (key === "a" || (key === null && e.code === "KeyA")) {
    return "alwaysAllow";
  }
  if (key === "n" || (key === null && e.code === "KeyN")) {
    return "deny";
  }
  return null;
}

function inView(el: Element | null, scroller: HTMLElement | null): boolean {
  if (el === null || scroller === null) {
    return false;
  }
  const r = el.getBoundingClientRect();
  const s = scroller.getBoundingClientRect();
  return (
    r.height > 0 &&
    r.bottom > s.top &&
    r.top < s.bottom &&
    r.bottom > 0 &&
    r.top < window.innerHeight
  );
}

// P3, N4: Y, A and N answer the newest waiting card of the chat in view, only from outside text fields, with no modifier, repeat or IME.
export function useAskKeys(
  store: AppStore,
  chatId: string,
  scroller: RefObject<HTMLDivElement | null>,
): void {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (
        e.repeat ||
        e.isComposing ||
        e.key === "Process" ||
        e.ctrlKey ||
        e.altKey ||
        e.metaKey
      ) {
        return;
      }
      const choice = choiceOfKey(e);
      if (choice === null || isTextField(document.activeElement)) {
        return;
      }
      if (
        document.querySelector(
          '[role="dialog"], [role="alertdialog"], [role="menu"], dialog[open]',
        ) !== null
      ) {
        return;
      }
      const s = store.getSnapshot();
      const ask = liveAsk(s.views[chatId]);
      if (
        s.openChatId !== chatId ||
        ask === null ||
        !choicesFor(ask).includes(choice)
      ) {
        return;
      }
      const card = [
        ...(scroller.current?.querySelectorAll("[data-ask-live]") ?? []),
      ].find((el) => el.getAttribute("data-ask-live") === ask.askId);
      if (!inView(card ?? null, scroller.current)) {
        return;
      }
      e.preventDefault();
      void store.answer(chatId, ask.askId, choice);
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [store, chatId, scroller]);
}
