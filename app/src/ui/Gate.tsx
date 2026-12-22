// The checks in the chat: the card after failed runs, and what ran on a task's divider (O9 G).
import type { GateCardAnswer } from "../generated/GateCardAnswer";
import type { TaskGate } from "../generated/TaskGate";
import { type Row, isReplayed } from "../model/chat";
import {
  GATE_COPY,
  gateCheckCopy,
  gateFoldCopy,
  gateLayerCopy,
} from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { fallbackFocus } from "./Cards";

const ANSWERS: GateCardAnswer[] = ["tryAgain", "markDone", "keepWorking"];

export function GateCard({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: Extract<Row, { kind: "gateCard" }>;
}) {
  const connected = useAppState(store, (s) => s.connection === "connected");
  const replayed = useAppState(store, (s) => isReplayed(s.views[chatId]));
  const sent = useAppState(store, (s) => s.gateAnswers[row.cardId]);
  if (row.status !== "waiting") {
    return <div className="row quiet">{gateFoldCopy(row.status)}</div>;
  }
  if (!replayed) {
    return null;
  }
  const title = GATE_COPY.title(row.failedRuns);
  const choice = sent?.choice ?? null;
  return (
    <div
      className={choice === null ? "row gate-card" : "row gate-card pending"}
      role="group"
      aria-label={title}
    >
      <strong>{title}</strong>
      {row.plan === "unavailable" && <p>{GATE_COPY.noPlan}</p>}
      <div className="actions">
        {ANSWERS.map((answer) => (
          <button
            key={answer}
            type="button"
            disabled={!connected || choice !== null}
            onClick={() => {
              void store
                .answerGate(chatId, row.cardId, answer)
                .then((answered) => {
                  if (
                    answered &&
                    answer === "keepWorking" &&
                    store.getSnapshot().openChatId === chatId
                  ) {
                    fallbackFocus()?.focus();
                  }
                });
            }}
          >
            {GATE_COPY[answer]}
          </button>
        ))}
      </div>
      {sent?.error != null && <div className="ask-error">{sent.error}</div>}
    </div>
  );
}

// G10, G11: one item per layer, opening to each check and what the checks changed; the divider and the review card draw the judge's reasons.
export function GateStrip({
  gate,
  open,
  setOpen,
}: {
  gate: TaskGate | null;
  open: boolean;
  setOpen: (open: boolean) => void;
}) {
  if (gate === null) {
    return <>{GATE_COPY.unknown}</>;
  }
  const items = gate.layers.map(gateLayerCopy);
  if (gate.failedRuns > 0) {
    items.push(GATE_COPY.after(gate.failedRuns));
  }
  const checks = gate.layers.flatMap((layer) => layer.checks);
  return (
    <>
      <button
        type="button"
        className="tool-line gate-strip"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
        }}
      >
        <span className="caret">{open ? "▾" : "▸"}</span>{" "}
        <Escaped text={items.join(" · ")} oneLine />
      </button>
      {open && (
        <div className="gate-detail">
          {checks.length > 0 && (
            <ul>
              {checks.map((check, i) => (
                <li key={i}>
                  <Escaped
                    text={`${check.name} · ${gateCheckCopy(check)}`}
                    oneLine
                  />
                </li>
              ))}
            </ul>
          )}
          {gate.changedByChecks.length > 0 && (
            <>
              <div>{GATE_COPY.changed}</div>
              <ul>
                {gate.changedByChecks.map(({ path }) => (
                  <li key={path}>
                    <code>
                      <Escaped text={path} oneLine />
                    </code>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      )}
    </>
  );
}

// G11, E2: a judge's reasons, below every line svapna wrote.
export function GateReasons({ gate }: { gate: TaskGate }) {
  return (
    <>
      {gate.layers
        .flatMap((layer) => layer.verdict?.reasons ?? [])
        .map((text, i) => (
          <div key={i} className="gate-detail">
            <div>{GATE_COPY.judgeSays}</div>
            <div className="gate-reasons">
              <Escaped text={text} />
            </div>
          </div>
        ))}
    </>
  );
}
