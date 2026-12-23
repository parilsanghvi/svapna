// The forms that change where memories lead: a list of links, a memory's parents, and a new heading for some of them (M5 LN).
import { useId, useState } from "react";
import { LIST_COPY, NODE_COPY } from "../../model/memoryCopy";
import {
  type Draft,
  type LinkPart,
  ROOT,
  addLink,
  dropLink,
  groupChoices,
  linkLimit,
  moveLink,
  picksFor,
  toggleEntry,
} from "../../model/memoryDrafts";
import { LINK_COPY } from "../../model/memoryFormCopy";
import { Button } from "../parts/Button";
import { Entry, useRowFocus } from "../parts/Entry";
import { FieldError, Tick } from "../parts/Field";
import { Sentence, StandIn, Title } from "./Bits";
import { type FormProps, FormNotice, ShortTexts, StoredNow } from "./Form";
import { Picker } from "./Picker";
import { ProblemBox, placeError } from "./Problem";

// ES9, LN8: a memory in a list of links, with whose it is in a project's own.
function LinkName({ d, id }: { d: Draft; id: string }) {
  const known = d.fresh.names.get(id);
  return id === ROOT ? (
    <StandIn>{NODE_COPY.topLevel}</StandIn>
  ) : known === undefined ? (
    <StandIn>{NODE_COPY.linkGone}</StandIn>
  ) : (
    <Title text={known.title} />
  );
}

const isMarked = (d: Draft, id: string): boolean =>
  d.scope.kind === "project" && d.fresh.names.get(id)?.user === true;

function Names({ d, ids }: { d: Draft; ids: readonly string[] }) {
  return ids.length === 0
    ? NODE_COPY.none
    : ids.map((id) => (
        <div key={id}>
          <LinkName d={d} id={id} />
        </div>
      ));
}

function Part({
  store,
  d,
  locked,
  go,
  part,
  title,
}: FormProps & { part: LinkPart; title: string }) {
  const [open, setOpen] = useState(false);
  const [list, focus] = useRowFocus();
  const id = useId();
  const ids = d.now[part];
  const full = ids.length >= linkLimit(part);
  const before = part === "open" ? 0 : d.now.open.length;
  const { edits } = store.memory;
  return (
    <section ref={list} aria-labelledby={id}>
      <h2 id={id}>{title}</h2>
      {ids.length === 0 && <p className="memory-note">{NODE_COPY.none}</p>}
      <ul className="memory-plain">
        {ids.map((to, at) => {
          const name = `${id}-${to}`;
          const error = placeError(d, `link:${String(before + at)}`, go);
          const move = (by: -1 | 1) => {
            const ways = [`up:${to}`, `down:${to}`];
            focus(...(by === 1 ? ways.reverse() : ways));
            edits.change((now) => moveLink(now, part, at, by));
          };
          return (
            <li key={to}>
              <Entry
                actions={
                  <span className="memory-row-acts">
                    <Button
                      kind="ghost"
                      data-focus={`up:${to}`}
                      aria-describedby={name}
                      disabled={locked || at === 0}
                      onClick={() => {
                        move(-1);
                      }}
                    >
                      {LINK_COPY.up}
                    </Button>
                    <Button
                      kind="ghost"
                      data-focus={`down:${to}`}
                      aria-describedby={name}
                      disabled={locked || at === ids.length - 1}
                      onClick={() => {
                        move(1);
                      }}
                    >
                      {LINK_COPY.down}
                    </Button>
                    <Button
                      kind="ghost"
                      className="flush-end"
                      data-focus={`remove:${to}`}
                      aria-describedby={name}
                      disabled={locked}
                      onClick={() => {
                        const next = ids[at + 1] ?? ids[at - 1];
                        focus(
                          ...(next === undefined ? [] : [`remove:${next}`]),
                          `add:${part}`,
                        );
                        edits.change((now) => dropLink(now, part, to));
                      }}
                    >
                      {LINK_COPY.remove}
                    </Button>
                  </span>
                }
                under={
                  error !== null && (
                    <div tabIndex={-1} data-problem="">
                      <FieldError text={error} />
                    </div>
                  )
                }
              >
                <span id={name} className="memory-row-name">
                  <LinkName d={d} id={to} />
                  {isMarked(d, to) && (
                    <span className="memory-note">{LIST_COPY.allProjects}</span>
                  )}
                </span>
              </Entry>
            </li>
          );
        })}
      </ul>
      <StoredNow d={d} field={part}>
        <Names d={d} ids={d.pending?.values[part] ?? []} />
      </StoredNow>
      <Button
        className="memory-add"
        data-focus={`add:${part}`}
        disabled={locked}
        aria-disabled={full}
        aria-describedby={full ? `${id}-full` : undefined}
        aria-haspopup="dialog"
        onClick={() => {
          setOpen(!full);
        }}
      >
        {LINK_COPY.add}
      </Button>
      {full && (
        <p id={`${id}-full`} className="memory-note">
          {LINK_COPY.limit}
        </p>
      )}
      {open && (
        <Picker
          picks={picksFor(d, part)}
          marked={d.scope.kind === "project"}
          onPick={(to) => {
            edits.change((now) => addLink(now, part, to));
          }}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </section>
  );
}

// LN1: the whole list of one memory, or of the top level, which has no conflicts.
export function LinksForm(props: FormProps) {
  const { store, d } = props;
  return (
    <>
      <FormNotice store={store} d={d} />
      <ProblemBox {...props} />
      <Part {...props} part="open" title={NODE_COPY.leadsTo} />
      {d.page.id !== ROOT && (
        <Part {...props} part="conflicts" title={NODE_COPY.conflicts} />
      )}
    </>
  );
}

// LN2: where a memory is listed, at least once.
export function MoveForm(props: FormProps) {
  const { store, d, locked } = props;
  const [open, setOpen] = useState(false);
  const [list, focus] = useRowFocus();
  const id = useId();
  const { parents } = d.now;
  const last = parents.length <= 1;
  const { edits } = store.memory;
  return (
    <div ref={list}>
      <FormNotice store={store} d={d} />
      <ProblemBox {...props} />
      <p>{LINK_COPY.listedUnder}</p>
      <ul className="memory-plain">
        {parents.map((parent, at) => {
          const name = `${id}-${parent}`;
          return (
            <li key={parent}>
              <Entry
                actions={
                  <Button
                    kind="ghost"
                    className="flush-end"
                    data-focus={`remove:${parent}`}
                    disabled={locked}
                    aria-disabled={last}
                    aria-describedby={last ? `${name} ${id}-last` : name}
                    onClick={() => {
                      if (!last) {
                        const next = parents[at + 1] ?? parents[at - 1] ?? "";
                        focus(`remove:${next}`, "add");
                        edits.change((now) => dropLink(now, "parents", parent));
                      }
                    }}
                  >
                    {LINK_COPY.remove}
                  </Button>
                }
              >
                <span id={name} className="memory-row-name">
                  <LinkName d={d} id={parent} />
                </span>
              </Entry>
            </li>
          );
        })}
      </ul>
      {last && (
        <p id={`${id}-last`} className="memory-note">
          {LINK_COPY.last}
        </p>
      )}
      <StoredNow d={d} field="parents">
        <Names d={d} ids={d.pending?.values.parents ?? []} />
      </StoredNow>
      <Button
        className="memory-add"
        data-focus="add"
        disabled={locked}
        aria-haspopup="dialog"
        onClick={() => {
          setOpen(true);
        }}
      >
        {LINK_COPY.elsewhere}
      </Button>
      {open && (
        <Picker
          picks={picksFor(d, "parents")}
          marked={false}
          onPick={(to) => {
            edits.change((now) => addLink(now, "parents", to));
          }}
          onClose={() => {
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}

// LN4: a new heading, and which of the parent's memories go under it.
export function GroupForm(props: FormProps) {
  const { store, d, locked } = props;
  const { entries } = d.errors;
  return (
    <>
      <FormNotice store={store} d={d} />
      <ProblemBox {...props} />
      <ShortTexts {...props} />
      <fieldset className="field choice stacked">
        <legend className="field-label">{LINK_COPY.groupHelp}</legend>
        {entries !== undefined && (
          <div tabIndex={-1} data-problem="">
            <FieldError text={<Sentence words={entries} />} />
          </div>
        )}
        <div className="choice-options">
          {groupChoices(d).map((id) => (
            <Tick
              key={id}
              checked={d.now.chosen.includes(id)}
              disabled={locked}
              onChange={() => {
                store.memory.edits.change((now) => toggleEntry(now, id));
              }}
            >
              <span className="memory-row-name">
                <LinkName d={d} id={id} />
                {isMarked(d, id) && (
                  <span className="memory-note">{LIST_COPY.allProjects}</span>
                )}
              </span>
            </Tick>
          ))}
        </div>
      </fieldset>
    </>
  );
}
