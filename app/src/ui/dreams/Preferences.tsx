// "How do you like to work?": the project's preferences, one a line, with a Save of their own (V2.5 D10b PB).
import { useEffect, useId, useReducer, useRef } from "react";
import { originOf } from "../../model/draft";
import { DREAM_COPY, say, tell } from "../../model/dreamCopy";
import { NO_BOX, pastedLines, sameSpans, saysOff } from "../../model/dreams";
import { refusalWords } from "../../model/noted";
import { type AppStore, useAppState } from "../../model/store";
import { type Before, editOf, setCaret } from "../Composer";
import { Sentence } from "../memory/Bits";
import { refersTo, useOffline } from "../memory/Writes";
import { Button } from "../parts/Button";
import { FieldError, LinedText } from "../parts/Field";

// They take no room, and no attribute holds them.
const UNSEEN = /[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}]/gu;

// Each line's number beside it; the field on top holds the text, and here it only keeps the room it takes.
function Lines({ text, bad }: { text: string; bad: ReadonlySet<number> }) {
  return (
    <div className="dream-mirror">
      {text.split("\n").map((line, i) => (
        <div key={i} className={bad.has(i + 1) ? "bad" : undefined}>
          <span
            className="dream-number"
            role="img"
            aria-label={tell("PB1.line", i + 1)}
          >
            {i + 1}
          </span>
          <span aria-hidden="true" data-text={line.replace(UNSEEN, "")} />
        </div>
      ))}
    </div>
  );
}

function BoxField({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const draft = store.noted.boxDraft(projectId);
  const box = useAppState(store, (s) => s.dreams.boxes[projectId] ?? NO_BOX);
  const isOff = useAppState(store, (s) => saysOff(s.dreams));
  const connected = useAppState(store, (s) => s.connection === "connected");
  const offline = useOffline(store);
  const field = useRef<HTMLTextAreaElement>(null);
  const before = useRef<Before | null>(null);
  const applying = useRef(false);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const id = useId();
  useEffect(() => {
    const el = field.current;
    if (el === null) {
      return undefined;
    }
    const show = () => {
      if (!applying.current && el.value !== draft.display()) {
        const caret = Math.min(el.selectionEnd, draft.display().length);
        setCaret(el, draft, caret);
      }
      redraw();
    };
    show();
    const stop = draft.subscribe(show);
    const onBeforeInput = (e: InputEvent) => {
      before.current = {
        inputType: e.inputType,
        start: el.selectionStart,
        end: el.selectionEnd,
        value: el.value,
      };
    };
    const onInput = (e: Event) => {
      const b = before.current;
      before.current = null;
      const [start, end, inserted] = editOf(
        b?.value ?? draft.display(),
        el.value,
        b,
      );
      const inputType =
        b?.inputType ?? (e instanceof InputEvent ? e.inputType : "");
      applying.current = true;
      const { caret } = store.noted.editBox(
        projectId,
        start,
        end,
        inserted,
        originOf(inputType),
      );
      applying.current = false;
      if (el.value !== draft.display()) {
        setCaret(el, draft, caret);
      }
    };
    el.addEventListener("beforeinput", onBeforeInput);
    el.addEventListener("input", onInput);
    return () => {
      stop();
      el.removeEventListener("beforeinput", onBeforeInput);
      el.removeEventListener("input", onInput);
    };
  }, [store, draft, projectId]);
  const spans = draft.spans();
  const isUnsaved = !sameSpans(spans, box.stored ?? []);
  const { refusal } = box;
  const pasted = pastedLines(spans).filter((n) => n !== refusal?.line);
  const bad = new Set(pasted);
  if (refusal !== null && refusal.line !== null) {
    bad.add(refusal.line);
  }
  const canSave = connected && isUnsaved && !box.saving;
  const told = [
    ...(refusal === null ? [] : [`${id}-refused`]),
    ...(pasted.length === 0 ? [] : [`${id}-pasted`]),
    `${id}-help`,
  ];
  const refused =
    refusal === null ? null : <Sentence words={refusalWords(refusal)} />;
  return (
    <>
      <p id={`${id}-help`} className="memory-note">
        {DREAM_COPY["PB1.help"]}
      </p>
      <div className="field">
        <LinedText
          lines={<Lines text={draft.display()} bad={bad} />}
          ref={field}
          aria-labelledby={BOX_TITLE}
          aria-invalid={refusal !== null || undefined}
          aria-describedby={told.join(" ")}
          spellCheck
        />
        {refusal !== null && refusal.line !== null && (
          <FieldError id={`${id}-refused`} text={refused} />
        )}
        {pasted.length > 0 && (
          <div id={`${id}-pasted`}>
            {pasted.map((line) => (
              <FieldError key={line} text={tell("PB1.pasted", line)} />
            ))}
          </div>
        )}
        {isOff && <p className="memory-note">{DREAM_COPY["CP2.dreamsOff"]}</p>}
        {box.elsewhere && (
          <div className="memory-bar">
            <span>{DREAM_COPY["PB1.changedElsewhere"]}</span>
            <Button
              onClick={() => {
                store.noted.loadStored(projectId);
                field.current?.focus();
              }}
            >
              {DREAM_COPY["PB1.load"]}
            </Button>
          </div>
        )}
      </div>
      <div className="memory-bar">
        <Button
          aria-disabled={canSave ? undefined : true}
          aria-describedby={refersTo(
            offline,
            refusal?.line === null && `${id}-refused`,
          )}
          onClick={() => {
            if (canSave) {
              void store.noted.saveBox(projectId);
            }
          }}
        >
          {DREAM_COPY["RU3.save"]}
        </Button>
        {isUnsaved && (
          <span className="memory-note">{DREAM_COPY["PB1.unsaved"]}</span>
        )}
        {refusal?.line === null && (
          <FieldError id={`${id}-refused`} text={refused} />
        )}
      </div>
    </>
  );
}

const BOX_TITLE = "dream-box-title";

export function PreferencesBox({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const { stored, fault } = useAppState(
    store,
    (s) => s.dreams.boxes[projectId] ?? NO_BOX,
  );
  useEffect(() => store.noted.watchBox(projectId), [store, projectId]);
  return (
    <section className="dream-box">
      <h2 id={BOX_TITLE} data-section="work" tabIndex={-1}>
        {DREAM_COPY["PB1.title"]}
      </h2>
      {fault !== null ? (
        <p className="memory-danger">
          <Sentence
            words={say(fault.kind === "state" ? "PB.unreadable" : "RU3.failed")}
          />
        </p>
      ) : stored === null ? (
        <>
          <p className="memory-note">{DREAM_COPY["RU3.loading"]}</p>
          <div className="field">
            <LinedText aria-labelledby={BOX_TITLE} disabled />
          </div>
        </>
      ) : (
        <BoxField store={store} projectId={projectId} />
      )}
    </section>
  );
}
