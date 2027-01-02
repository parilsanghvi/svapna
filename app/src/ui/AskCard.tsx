// The permission card and init offer inline in the chat, their keys, and the folded lines (P2.6 P1 to P9).
import {
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { DiffEntry } from "../generated/DiffEntry";
import type { PermissionAnswer } from "../generated/PermissionAnswer";
import type { PromptStop } from "../generated/PromptStop";
import type { ScriptView } from "../generated/ScriptView";
import {
  type AskRow,
  type AskStatus,
  changeOf,
  choicesFor,
  liveAsk,
} from "../model/chat";
import {
  AUTO_COPY,
  CARD_COPY,
  RULES_COPY,
  SCRIPT_COPY,
  capText,
  degradedFirstTitle,
  foldCopy,
  gatePromptCopy,
  judgeFailedCopy,
  judgeUnavailableCopy,
  reasonLines,
  sizeCopy,
} from "../model/copy";
import { type Piece, escapePieces, namePieces } from "../model/escape";
import { SERVER_COPY } from "../model/serverCopy";
import { type AppStore, scriptKey, useAppState } from "../model/store";
import {
  MoreBelow,
  OutsideBody,
  coversText,
  foldedText,
  isWarning,
} from "./OutsideAsk";
import { Button } from "./parts/Button";
import { folderName } from "./servers/Row";

export function Escaped({
  text,
  oneLine = false,
}: {
  text: string;
  oneLine?: boolean;
}) {
  return (
    <>
      {escapePieces(text, oneLine).map((p, i) =>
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

// The name of a server or a tool, on every screen that says whose words follow (V2.6 MCP5 B2).
export function Named({
  text,
  lines = false,
}: {
  text: string;
  // A longer text of others, whose line breaks stay.
  lines?: boolean;
}) {
  return <Pieces pieces={namePieces(text, lines)} />;
}

export function Pieces({ pieces }: { pieces: readonly Piece[] }) {
  return (
    <>
      {pieces.map((p, i) =>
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
      return row.outside?.kind === "start"
        ? SERVER_COPY["start.yes"]
        : CARD_COPY.allowOnce;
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

// A4 C2, C3: the lines a stop adds, before C3a's git login line.
function stopLines(row: AskRow, stop: PromptStop | null): React.ReactNode[] {
  const reasonsOf = (reasons: AskRow["reasons"]) =>
    reasonLines(row.tool, reasons, row.scripts);
  if (stop === null) {
    return reasonsOf(row.reasons);
  }
  switch (stop.kind) {
    case "structural":
      return stop.reasons.length === 0
        ? [AUTO_COPY.noReasons]
        : reasonsOf(stop.reasons);
    case "mcpNoEvidence":
      return [AUTO_COPY.mcpNoEvidence];
    case "deniedInTask":
      return [AUTO_COPY.deniedInTask];
    case "blockedInTask":
      return [AUTO_COPY.blockedInTask];
    case "judgeFailed":
      return [judgeFailedCopy(stop.cause)];
    case "judge":
      return [
        stop.askAlways
          ? AUTO_COPY.askAlways(stop.class.label)
          : AUTO_COPY.judgeAsk(stop.class.label),
      ];
    case "thirdBlock":
      return [
        AUTO_COPY.thirdBlock(stop.blocks.length),
        <ul key="blocks" className="ask-blocks">
          {stop.blocks.map((b, i) => (
            <li key={`${b.callId}:${String(i)}`}>
              <Escaped text={AUTO_COPY.blockedLabel(b.class.label)} />
              <div className="mono">
                <Escaped text={capText(b.summary)} />
              </div>
            </li>
          ))}
        </ul>,
      ];
    case "judgeUnavailable":
      return [
        judgeUnavailableCopy(stop.cause, stop.limit),
        ...reasonsOf(row.reasons),
      ];
    case "degraded":
      return [
        AUTO_COPY.degraded(degradedFirstTitle(stop.causes)),
        ...reasonsOf(row.reasons),
      ];
  }
}

// A4 C4, Q6: plain text, cut to 200 scalar values, LF shown as a space.
function AgentSays({ text }: { text: string }) {
  return (
    <div className="ask-says">
      <span className="ask-label">{CARD_COPY.agentSays}</span>{" "}
      <span className="ask-description">
        <Escaped text={capText(text).replace(/\n/g, " ")} />
      </span>
    </div>
  );
}

const SCRIPT_LINES = 40;
const SCRIPT_CHARS = 4000;

// A4 S2, Q7: the first 40 lines and at most 4,000 scalar values; k counts the lines shown.
function firstLines(lines: string[]): { shown: string[]; cut: boolean } {
  const shown: string[] = [];
  let used = 0;
  for (const line of lines.slice(0, SCRIPT_LINES)) {
    const chars = Array.from(line);
    if (used + chars.length > SCRIPT_CHARS) {
      const room = SCRIPT_CHARS - used;
      if (room > 0) {
        shown.push(chars.slice(0, room).join(""));
      }
      return { shown, cut: true };
    }
    shown.push(line);
    used += chars.length;
  }
  return { shown, cut: shown.length < lines.length };
}

function diffRow(entry: DiffEntry, i: number): React.ReactNode {
  switch (entry.op) {
    case "same":
      return (
        <span key={i}>
          <Escaped text={entry.text} />
        </span>
      );
    case "add":
      return (
        <span key={i} className="add">
          {"+ "}
          <Escaped text={entry.text} />
        </span>
      );
    case "del":
      return (
        <span key={i} className="del">
          {"- "}
          <Escaped text={entry.text} />
        </span>
      );
    case "skip":
      return (
        <span key={i} className="skip">
          {SCRIPT_COPY.skip(entry.count)}
        </span>
      );
  }
}

const SIGN = { same: "\u00a0", add: "+", del: "-" };

// M5 HC4: the same rows with a column for the sign, which a long word never leaves behind on a line of its own.
export function DiffRows({ entries }: { entries: readonly DiffEntry[] }) {
  return entries.map((entry, i) =>
    entry.op === "skip" ? (
      diffRow(entry, i)
    ) : (
      <span key={i} className={entry.op === "same" ? undefined : entry.op}>
        {`${SIGN[entry.op]}\u00a0`}
        <Escaped text={entry.text} />
      </span>
    ),
  );
}

// The text a diff row stands for, so S2's caps count it like a content line.
function diffText(entry: DiffEntry): string {
  return entry.op === "skip" ? SCRIPT_COPY.skip(entry.count) : entry.text;
}

// A4 S1 to S5: one script the prompt would run, from the daemon's view only (X4).
function Script({
  store,
  chatId,
  askId,
  script,
  isStartFile = false,
}: {
  store: AppStore;
  chatId: string;
  askId: string;
  script: ScriptView;
  // A file an MCP server's command names; the daemon gives no more of it than this.
  isStartFile?: boolean;
}) {
  const [all, setAll] = useState(false);
  const whole = useAppState(
    store,
    (s) => s.scriptTexts[scriptKey(chatId, askId, script.path)],
  );
  const header = (
    <div className="ask-script-head">
      {SCRIPT_COPY.script}
      <code>
        {isStartFile ? (
          <Named text={script.path} />
        ) : (
          <Escaped text={script.path} />
        )}
      </code>
      {script.unheld == null &&
        script.binary !== true &&
        typeof script.lines === "number" && (
          <> · {CARD_COPY.lines(script.lines)}</>
        )}
      {isStartFile && script.content != null && (
        <> · {SERVER_COPY["start.new"]}</>
      )}
    </div>
  );
  if (
    isStartFile &&
    script.binary !== true &&
    script.content == null &&
    script.diff == null
  ) {
    return (
      <div className="ask-script">
        {header}
        <div className="ask-count">{SERVER_COPY["start.notShown"]}</div>
      </div>
    );
  }
  if (script.unheld != null) {
    return (
      <div className="ask-script">
        {header}
        <div className="ask-count">{SCRIPT_COPY.unheld}</div>
      </div>
    );
  }
  if (script.binary === true) {
    return (
      <div className="ask-script">
        {header}
        <div className="ask-count">
          {SCRIPT_COPY.binary}
          {typeof script.size === "number" && <> · {sizeCopy(script.size)}</>}
        </div>
        {typeof script.hash === "string" && (
          <div className="mono">
            <Escaped text={script.hash} />
          </div>
        )}
      </div>
    );
  }
  const truncated = script.truncated === true;
  const diff = script.diff ?? null;
  const content =
    diff === null ? (script.content ?? "").split("\n") : diff.map(diffText);
  if (diff === null && content.length > 1 && content.at(-1) === "") {
    content.pop();
  }
  const { shown, cut } = firstLines(content);
  const total =
    diff === null ? (script.lines ?? content.length) : content.length;
  const expandable = cut || (truncated && !isStartFile);
  const loaded = whole?.state === "done" ? whole.content : null;
  const showAll = () => {
    setAll(true);
    if (truncated && !isStartFile) {
      void store.loadScriptText(chatId, askId, script.path);
    }
  };
  const endingsOnly =
    diff !== null && !diff.some((e) => e.op === "add" || e.op === "del");
  // S2, Q7: a shown diff line carries firstLines' cut, so the 4,000-character cap holds for diffs too.
  const cappedRow = (entry: DiffEntry, i: number): DiffEntry =>
    entry.op === "skip" ? entry : { ...entry, text: shown[i] ?? entry.text };
  let block: React.ReactNode;
  if (diff !== null) {
    block = (
      <>
        <div className="ask-count">
          {script.diffAgainst === "pin"
            ? SCRIPT_COPY.sincePin
            : SCRIPT_COPY.sinceBaseline}
        </div>
        {endingsOnly ? (
          <div className="ask-count">{SCRIPT_COPY.endingsOnly}</div>
        ) : (
          <pre className="ask-block ask-diff ask-script-text">
            {(all ? diff : diff.slice(0, shown.length).map(cappedRow)).map(
              diffRow,
            )}
          </pre>
        )}
        {all && loaded !== null && (
          <>
            <div className="ask-count">{SCRIPT_COPY.wholeFile}</div>
            <pre className="ask-block ask-script-text">
              <Escaped text={loaded} />
            </pre>
          </>
        )}
      </>
    );
  } else {
    const text = all ? (loaded ?? content.join("\n")) : shown.join("\n");
    block = (
      <pre className="ask-block ask-script-text">
        <Escaped text={text} />
      </pre>
    );
  }
  return (
    <div className="ask-script">
      {header}
      {block}
      {isStartFile && truncated && (all || !cut) && (
        <div className="ask-count">{SERVER_COPY["start.cut"]}</div>
      )}
      {expandable && !all && (
        <div className="ask-count">
          {SCRIPT_COPY.shown(shown.length, total)}{" "}
          <Button kind="ghost" onClick={showAll}>
            {SCRIPT_COPY.showAll}
          </Button>
        </div>
      )}
      {all && whole?.state === "error" && truncated && (
        <div className="ask-error">{SCRIPT_COPY.loadFailed}</div>
      )}
      {expandable && all && (
        <div className="ask-count">
          <Button
            kind="ghost"
            onClick={() => {
              setAll(false);
            }}
          >
            {SCRIPT_COPY.showLess}
          </Button>
        </div>
      )}
    </div>
  );
}

function Body({
  store,
  chatId,
  row,
  workspace,
  covers,
}: {
  store: AppStore;
  chatId: string;
  row: AskRow;
  workspace: string | undefined;
  covers: React.ReactNode;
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
  if (row.outside !== null) {
    const { outside } = row;
    return (
      <OutsideBody ask={outside} covers={covers}>
        {outside.kind === "start" &&
          outside.files.map((file) => (
            <Script
              key={file.path}
              store={store}
              chatId={chatId}
              askId={row.askId}
              script={file}
              isStartFile
            />
          ))}
      </OutsideBody>
    );
  }
  const lines = stopLines(row, row.stop);
  if (row.gitLoginOff) {
    lines.push(AUTO_COPY.gitLoginOff);
  }
  if (row.gateCheck !== null) {
    lines.push(gatePromptCopy(row.gateCheck));
  }
  return (
    <>
      {row.tool === "run_shell" ? (
        <pre className="ask-block ask-command">
          <Escaped text={row.summary} />
        </pre>
      ) : (
        <Change row={row} workspace={workspace} />
      )}
      {lines.map((line, i) =>
        typeof line === "string" ? (
          <p key={i} className="ask-reason">
            <Escaped text={line} />
          </p>
        ) : (
          line
        ),
      )}
      {row.description !== null && row.description !== "" && (
        <AgentSays text={row.description} />
      )}
      {row.scripts.map((script, i) => (
        <Script
          key={`${script.path}:${String(i)}`}
          store={store}
          chatId={chatId}
          askId={row.askId}
          script={script}
        />
      ))}
    </>
  );
}

function foldText(
  row: AskRow,
  status: Exclude<AskStatus, { state: "waiting" }>,
): React.ReactNode {
  if (row.outside !== null && status.state === "answered") {
    const { answer, ruleId } = status;
    if (row.outside.kind === "start" && answer !== "deny") {
      return foldedText(row.outside, "start");
    }
    if (answer === "alwaysAllow" && ruleId !== null) {
      return foldedText(row.outside, "remembered");
    }
  }
  return foldCopy(row.offer, status);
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
  const inAuto = useAppState(store, () => store.raisedInAuto(chatId, row.seq));
  const held = useAppState(store, (s) => {
    const projectId = s.sidebar[chatId]?.info.projectId;
    return (
      projectId !== undefined && s.rules[projectId]?.state === "changedOutside"
    );
  });
  if (row.status.state === "waiting") {
    return null;
  }
  const text = foldText(row, row.status);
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
      )}
      {inAuto && <> {AUTO_COPY.evidence}</>}{" "}
      <Button
        kind="ghost"
        className="ask-undo"
        disabled={!connected || undo?.phase === "sending"}
        onClick={() => {
          void store.undo(chatId, row.askId, ruleId);
        }}
      >
        {CARD_COPY.undo}
      </Button>
      {held && <> {RULES_COPY.inactive}</>}
      {undo?.error != null && <div className="ask-error">{undo.error}</div>}
    </div>
  );
}

const NEW_CARD_MS = 300;
const PIN_ROOM_LINES = 4;
const PIN_RULE_LINES = 2;

function lineHeight(el: Element): number {
  const { lineHeight: line, fontSize } = getComputedStyle(el);
  return parseFloat(line) || parseFloat(fontSize) * 1.5;
}

// UI-3 NL5a: a card taller than the chat's view pins its buttons and rule while four lines are left above them.
function usePinned(
  card: RefObject<HTMLElement | null>,
  foot: RefObject<HTMLElement | null>,
  live: boolean,
  roomLines = PIN_ROOM_LINES,
): boolean {
  const [pinned, setPinned] = useState(false);
  useLayoutEffect(() => {
    const [cardEl, footEl] = [card.current, foot.current];
    const pane = cardEl?.closest(".rows");
    if (
      cardEl === null ||
      footEl === null ||
      pane == null ||
      typeof ResizeObserver === "undefined"
    ) {
      return undefined;
    }
    const measure = () => {
      const rule = footEl.querySelector(".ask-rule");
      const ruleNow = rule?.clientHeight ?? 0;
      const ruleWhole = rule?.scrollHeight ?? 0;
      const rulePinned =
        rule === null
          ? 0
          : Math.min(ruleWhole, PIN_RULE_LINES * lineHeight(rule));
      const whole = cardEl.offsetHeight - ruleNow + ruleWhole;
      const room =
        pane.clientHeight - (footEl.offsetHeight - ruleNow + rulePinned);
      const line = lineHeight(cardEl.querySelector(".ask-block") ?? cardEl);
      setPinned(whole > pane.clientHeight && room >= roomLines * line);
    };
    measure();
    const watch = new ResizeObserver(measure);
    for (const el of [pane, cardEl, footEl]) {
      watch.observe(el);
    }
    return () => {
      watch.disconnect();
    };
  }, [card, foot, live, roomLines]);
  return pinned && live;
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
  const inAuto = useAppState(store, () => store.raisedInAuto(chatId, row.seq));
  const card = useRef<HTMLDivElement>(null);
  const foot = useRef<HTMLDivElement>(null);
  const { outside } = row;
  // A card for an MCP tool keeps its buttons in view in every window (V2.6 MCP5 B4).
  const pinned = usePinned(card, foot, live, outside === null ? undefined : 1);
  const project = useAppState(store, (s) =>
    folderName(s.sidebar[chatId]?.info.folder ?? ""),
  );
  const isShown = outside !== null && live && row.status.state === "waiting";
  useLayoutEffect(() => {
    if (isShown && card.current !== null) {
      card.current.dataset.since = String(performance.now());
    }
  }, [isShown]);
  if (row.status.state !== "waiting") {
    return <Folded store={store} chatId={chatId} row={row} />;
  }
  if (!live) {
    return null;
  }
  const chosen = answer?.choice ?? null;
  const covers =
    outside === null
      ? null
      : coversText(
          outside,
          choicesFor(row).includes("alwaysAllow"),
          <Escaped text={project} oneLine />,
        );
  const classes = [
    "row ask-card",
    ...(chosen === null ? [] : ["pending"]),
    ...(outside === null ? [] : ["out-card"]),
    ...(outside !== null && !connected ? ["off"] : []),
  ];
  return (
    <div
      ref={card}
      className={classes.join(" ")}
      data-ask-live={row.askId}
      data-card={row.id}
      tabIndex={-1}
    >
      <Body
        store={store}
        chatId={chatId}
        row={row}
        workspace={workspace}
        covers={covers}
      />
      <div ref={foot} className={pinned ? "ask-foot pinned" : "ask-foot"}>
        {outside !== null && (
          <MoreBelow card={card} foot={foot} isPinned={pinned} />
        )}
        {covers !== null && <div className="ask-rule">{covers}</div>}
        {row.offer !== "init" &&
          row.alwaysAllow !== null &&
          choicesFor(row).includes("alwaysAllow") && (
            <div className="ask-rule">
              {CARD_COPY.rule}{" "}
              <code>
                <Escaped text={row.alwaysAllow} />
              </code>
              {inAuto && <> {AUTO_COPY.ruleInAuto}</>}
            </div>
          )}
        <div className="actions">
          {choicesFor(row).map((choice) => (
            <Button
              key={choice}
              kind={
                choice === "allowOnce" &&
                (outside === null || (connected && !isWarning(outside)))
                  ? "accent"
                  : "secondary"
              }
              disabled={!connected || chosen !== null}
              aria-pressed={chosen === choice}
              onClick={() => {
                void store.answer(chatId, row.askId, choice);
              }}
            >
              {label(row, choice)}{" "}
              <span className="hint">{KEY_OF[choice]}</span>
            </Button>
          ))}
        </div>
        {answer?.error != null && (
          <div className="ask-error">{answer.error}</div>
        )}
      </div>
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
  if (key === "t" || (key === null && e.code === "KeyT")) {
    return "allowForTask";
  }
  if (key === "n" || (key === null && e.code === "KeyN")) {
    return "deny";
  }
  return null;
}

export function inView(
  el: Element | null,
  scroller: HTMLElement | null,
): boolean {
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

// P3, N4, A4 B1: Y, T, A and N answer the newest waiting card of the chat in view, only from outside text fields, with no modifier, repeat or IME.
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
      if (
        choice === null ||
        isTextField(document.activeElement) ||
        document.activeElement?.matches(".out-in .all") === true
      ) {
        return;
      }
      if (
        document.querySelector(
          '[role="dialog"], [role="alertdialog"], [role="menu"], dialog[open], .sidebar.over',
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
      // A key meant for what stood there before mustn't answer a card that just came (V2.6 MCP5 B3).
      const since =
        card instanceof HTMLElement ? card.dataset.since : undefined;
      if (
        since !== undefined &&
        performance.now() - Number(since) < NEW_CARD_MS
      ) {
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
