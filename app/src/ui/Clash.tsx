// Issue 304 A: one row per clashing file, with "Keep mine" and "Use svapna's", and the button that brings the rest back.
import { useId, useState } from "react";
import type { BringBackClash } from "../generated/BringBackClash";
import type { BringBackKeep } from "../generated/BringBackKeep";
import type { BringBackLine } from "../model/chat";
import { NO_PICKS, changedAgain, picked } from "../model/clash";
import { CLASH_COPY } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Button } from "./parts/Button";

const FIRST_ROWS = 10;
const ALL_FROM = 3;
const KEEPS: readonly BringBackKeep[] = ["mine", "svapna"];

type ClashLine = Extract<BringBackLine, { state: "clash" }>;

function Choice({
  label,
  why,
  chosen,
  disabled,
  takesFocus = false,
  onPick,
}: {
  label: React.ReactNode;
  why?: string;
  chosen: BringBackKeep | null;
  disabled: boolean;
  takesFocus?: boolean;
  onPick: (keep: BringBackKeep) => void;
}) {
  const id = useId();
  const whyId = useId();
  return (
    <div
      className="clash-row"
      role="group"
      aria-labelledby={id}
      aria-describedby={why === undefined ? undefined : whyId}
    >
      <div className="clash-file">
        <span id={id}>{label}</span>
        {why !== undefined && (
          <div id={whyId} className="clash-why">
            {why}
          </div>
        )}
      </div>
      <div className="actions">
        {KEEPS.map((keep, i) => (
          <Button
            key={keep}
            autoFocus={takesFocus && i === 0}
            aria-pressed={chosen === keep}
            disabled={disabled}
            onClick={() => {
              onPick(keep);
            }}
          >
            {CLASH_COPY[keep]}
          </Button>
        ))}
      </div>
    </div>
  );
}

export function Clash({
  line,
  folder,
  store,
  chatId,
  disabled,
  onPress,
}: {
  line: ClashLine;
  folder: string;
  store: AppStore;
  chatId: string;
  disabled: boolean;
  onPress: () => void;
}) {
  const picks = useAppState(store, (s) => s.bringBackPicks[chatId] ?? NO_PICKS);
  const [all, setAll] = useState(false);
  const first = useId();
  const { clashes, others, total } = line;
  const keeps = clashes.map((c) => picked(picks, c));
  const ready = keeps.every((k) => k !== null);
  const replaced = clashes.filter(
    (c, i) => keeps[i] === "svapna" && c.mine != null,
  );
  const writes = others + keeps.filter((k) => k === "svapna").length;
  const again = changedAgain(picks, clashes);
  const shown = all ? clashes : clashes.slice(0, FIRST_ROWS);
  const choose = (list: readonly BringBackClash[], keep: BringBackKeep) => {
    store.pickVersion(chatId, list, keep);
  };
  const one = keeps[0] ?? null;
  return (
    <div className="task-bring-back held clash">
      <p>{CLASH_COPY.title(clashes.length, total, folder)}</p>
      <div role="status">
        {again.length > 0 && <Escaped text={CLASH_COPY.again(again)} />}
      </div>
      {clashes.length >= ALL_FROM && (
        <Choice
          label={CLASH_COPY.all(clashes.length)}
          chosen={keeps.every((k) => k === one) ? one : null}
          disabled={disabled}
          onPick={(keep) => {
            choose(clashes, keep);
          }}
        />
      )}
      {shown.map((c, i) => (
        <Choice
          key={c.path}
          label={
            <code>
              <Escaped text={c.path} oneLine />
            </code>
          }
          why={CLASH_COPY.why(c)}
          chosen={keeps[i] ?? null}
          disabled={disabled}
          // The row that takes the place of "Show more" takes its focus.
          takesFocus={i === FIRST_ROWS}
          onPick={(keep) => {
            choose([c], keep);
          }}
        />
      ))}
      {shown.length < clashes.length && (
        <Button
          kind="ghost"
          className="flush"
          onClick={() => {
            setAll(true);
          }}
        >
          {CLASH_COPY.more(clashes.length - shown.length)}
        </Button>
      )}
      {replaced.length > 0 && <p className="clash-why">{CLASH_COPY.keptFor}</p>}
      <div className="actions">
        <Button
          kind="primary"
          disabled={disabled || !ready}
          aria-describedby={ready ? undefined : first}
          onClick={onPress}
        >
          {CLASH_COPY.press(writes, ready)}
        </Button>
      </div>
      {!ready && (
        <p id={first} className="clash-why">
          {CLASH_COPY.first}
        </p>
      )}
    </div>
  );
}
