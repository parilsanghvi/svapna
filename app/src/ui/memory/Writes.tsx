// What the buttons that change memory share: whether they are on, the line that says why not, and the drafts they lead to (M5 LD8, FM6).
import { useId } from "react";
import {
  type FormPage,
  type MemoryState,
  type MemoryVisit,
  onUserList,
  visitOf,
} from "../../model/memory";
import { type Words, wordsText } from "../../model/memoryCopy";
import {
  type Draft,
  draftKey,
  failedDrafts,
  isKept,
  scopeDrafts,
} from "../../model/memoryDrafts";
import { canWrite } from "../../model/memoryEdits";
import {
  FORM_COPY,
  WRITE_COPY,
  formHeading,
  underWords,
} from "../../model/memoryFormCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Button, type ButtonKind } from "../parts/Button";
import { type Go, Marks, MemoryLinkButton, Sentence, StandIn } from "./Bits";

// LD8: the lines that a disabled button refers to: the app's Reconnecting banner, and those at the top of the page.
export const OFFLINE_ID = "reconnecting";
export const SIGN_ID = "memory-sign";
export const UNDER_ID = "memory-under";
export const HELD_ID = "memory-held";
export const WRITING_ID = "memory-writing";

export const isWriting = ({ press }: MemoryState): boolean =>
  press === "save" || press === "pin" || press === "delete";

function reasonId(m: MemoryState): string | undefined {
  if (isWriting(m)) {
    return WRITING_ID;
  }
  switch (m.status?.state) {
    case "held":
      return onUserList(visitOf(m)) ? HELD_ID : SIGN_ID;
    case "unavailable":
      return onUserList(visitOf(m)) ? undefined : SIGN_ID;
    default:
      return undefined;
  }
}

// LD8: nothing else can change until the connection is back, so the banner comes before any other reason.
export function useOffline(store: AppStore): string | undefined {
  return useAppState(store, (s) =>
    s.connection === "reconnecting" ? OFFLINE_ID : undefined,
  );
}

export function refersTo(
  ...ids: (string | false | undefined)[]
): string | undefined {
  const all = ids.filter((id) => typeof id === "string");
  return all.length === 0 ? undefined : all.join(" ");
}

export interface WriteOff {
  off: boolean;
  about: string | undefined;
}

export function useWriteOff(store: AppStore): WriteOff {
  const off = useAppState(
    store,
    (s) => !canWrite(s.memory, s.connection === "connected"),
  );
  const offline = useOffline(store);
  const about = useAppState(store, (s) => reasonId(s.memory));
  return { off, about: off ? (offline ?? about) : undefined };
}

export function useDraft(
  store: AppStore,
  visit: MemoryVisit,
  page: FormPage,
): Draft | null {
  const key = draftKey(visit.scope, page);
  return useAppState(store, ({ memory: { drafts, saving } }) => {
    const d = drafts.get(key);
    return d !== undefined && isKept(d, saving) ? d : null;
  });
}

// LD8: a button that opens a form writes, unless a draft of its own waits there.
export function FormButton({
  store,
  visit,
  page,
  kind = "secondary",
  className,
  disabled = false,
  go,
  children,
}: {
  store: AppStore;
  visit: MemoryVisit;
  page: FormPage;
  kind?: ButtonKind;
  className?: string;
  disabled?: boolean;
  go: Go;
  children: string;
}) {
  const { off, about } = useWriteOff(store);
  const draft = useDraft(store, visit, page);
  const waits = off && draft === null;
  return (
    <Button
      kind={kind}
      {...(className === undefined ? {} : { className })}
      data-from={`form:${page.form}`}
      disabled={disabled || waits}
      aria-describedby={waits ? about : undefined}
      onClick={() => {
        go(visit.scope, page, `form:${page.form}`, null);
      }}
    >
      {children}
    </Button>
  );
}

export function UnsavedMark() {
  return <Marks marks={[{ stale: true, text: WRITE_COPY.unsaved }]} />;
}

// FM6: the title a draft started from, whatever its box holds now.
export function draftTitle(d: Draft): string | null {
  return d.page.form === "edit" || d.page.form === "restore"
    ? d.start.title
    : d.fresh.title;
}

export function draftHeading(d: Draft): Words {
  return formHeading(d.page.form, d.page.id, draftTitle(d));
}

function DraftName({ d }: { d: Draft }) {
  const { form } = d.page;
  if (form !== "add") {
    return <Sentence words={draftHeading(d)} />;
  }
  return d.now.title.trim() === "" ? (
    <StandIn>{WRITE_COPY.noTitle}</StandIn>
  ) : (
    <Sentence words={[{ title: d.now.title }]} />
  );
}

// FM6, TR-16: every draft can be reached here, also one in a closed branch or behind the filter.
export function UnsavedDrafts({
  store,
  visit,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  go: Go;
}) {
  const heading = useId();
  const drafts = useAppState(store, (s) => s.memory.drafts);
  const saving = useAppState(store, (s) => s.memory.saving);
  const shown = scopeDrafts(drafts, saving, visit.scope);
  if (shown.length === 0) {
    return null;
  }
  return (
    <section className="memory-drafts" aria-labelledby={heading}>
      <h2 id={heading}>{WRITE_COPY.drafts}</h2>
      <ul className="memory-plain">
        {shown.map((d) => (
          <li key={d.key}>
            <MemoryLinkButton
              from={`draft:${d.key}`}
              onClick={() => {
                go(visit.scope, d.page, `draft:${d.key}`, null);
              }}
            >
              <DraftName d={d} />
            </MemoryLinkButton>
            {d.page.form === "group" && (
              <span className="memory-note">
                {" "}
                <Sentence words={underWords(d.fresh.title)} />
              </span>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

// FM8, FM-13b: the saves that failed after the user left their forms.
export function FailedSaves({
  store,
  visit,
  go,
}: {
  store: AppStore;
  visit: MemoryVisit;
  go: Go;
}) {
  const drafts = useAppState(store, (s) => s.memory.drafts);
  const { scope, page } = visit;
  const open = page.kind === "form" ? draftKey(scope, page) : null;
  return failedDrafts(drafts, open).map((d) => (
    <p key={d.key} className="memory-failed">
      {FORM_COPY.failedAway}
      <MemoryLinkButton
        from={`failed:${d.key}`}
        label={FORM_COPY.failedAway + headingText(d)}
        onClick={() => {
          go(d.scope, d.page, `failed:${d.key}`, null);
        }}
      >
        <Sentence words={draftHeading(d)} />
      </MemoryLinkButton>
    </p>
  ));
}

export const headingText = (d: Draft): string => wordsText(draftHeading(d));
