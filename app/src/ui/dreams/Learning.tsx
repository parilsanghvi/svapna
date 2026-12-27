// One thing a night learned: what it says, where it comes from, why, and what the user can do with it (V2.5 D10b DP3, NT3, NT5).
import { useId, useRef } from "react";
import type { DreamSource } from "../../generated/DreamSource";
import type { MemoryNode } from "../../generated/MemoryNode";
import { DREAM_COPY, counted, say } from "../../model/dreamCopy";
import {
  canReject,
  decideLines,
  missingParts,
  nowKey,
  partsOf,
  reasonWords,
  sourceKey,
} from "../../model/dreamLearning";
import { wireDay } from "../../model/dreamNote";
import {
  type Copy,
  type DreamPage,
  type DreamVisit,
  type Shown,
  scopeOf,
} from "../../model/dreams";
import { NODE_COPY, type Words } from "../../model/memoryCopy";
import { WRITE_COPY } from "../../model/memoryFormCopy";
import type { AppStore } from "../../model/store";
import { Escaped } from "../AskCard";
import { ScopeName, Sentence, Title } from "../memory/Bits";
import { BodyAsWritten, FormattedBody, canFormat } from "../memory/Body";
import { Button } from "../parts/Button";
import { Notice } from "../parts/Notice";
import {
  Act,
  ChatLink,
  Failed,
  Loading,
  Mark,
  Scope,
  kindLabel,
  nameWith,
  useAsked,
} from "./parts";
import { EndMark } from "./seen";

export function learningTitle(
  { learning }: DreamVisit,
  page: Extract<DreamPage, { kind: "learning" }>,
): Words {
  const title = learning === null ? page.title : learning.title;
  return title === null ? say("NT2.untitled") : [{ value: title }];
}

export function LearningFacts({
  store,
  visit,
  learning,
}: {
  store: AppStore;
  visit: DreamVisit;
  learning: Shown;
}) {
  const { kind, scope, day } = learning;
  return (
    <div className="memory-marks">
      <Mark isStale={learning.held || learning.now === "rejected"}>
        {DREAM_COPY[nowKey(learning, visit.wasHeld)]}
      </Mark>
      <Mark>{kindLabel(kind)}</Mark>
      <Mark>
        <Scope store={store} scope={scope} />
      </Mark>
      {day !== undefined && (
        <Mark>
          <Sentence words={say("DP2.title", wireDay(day))} />
        </Mark>
      )}
    </div>
  );
}

function ByModel() {
  return <p className="memory-note">{DREAM_COPY["DP3.byModel"]}</p>;
}

function Source({
  store,
  source,
  part,
}: {
  store: AppStore;
  source: DreamSource;
  part: string;
}) {
  const { origin, day, chat, text, question } = source;
  return (
    <li className="dream-source">
      <div className="memory-marks">
        <Mark>{DREAM_COPY[sourceKey(origin)]}</Mark>
        <Mark>{wireDay(day)}</Mark>
        {chat !== null && <ChatLink store={store} chat={chat} about={text} />}
      </div>
      {question !== undefined && (
        <>
          <p className="memory-note">{DREAM_COPY["DP3.asked"]}</p>
          <blockquote className="dream-quote asked">
            <Escaped text={question} />
          </blockquote>
        </>
      )}
      <blockquote className="dream-quote">
        <Escaped text={text} />
        <EndMark part={part} />
      </blockquote>
    </li>
  );
}

function Argument({ title, text }: { title: string; text: string }) {
  return (
    <>
      <h3>{title}</h3>
      <ByModel />
      <blockquote className="dream-quote">
        <Escaped text={text} />
      </blockquote>
    </>
  );
}

export function BodyText({ text }: { text: string }) {
  return canFormat(text) ? (
    <FormattedBody text={text} />
  ) : (
    <BodyAsWritten text={text} />
  );
}

function NodeText({ node }: { node: MemoryNode }) {
  return (
    <>
      {node.author === "dream" && <ByModel />}
      <BodyText text={node.body} />
    </>
  );
}

// NT2: a memory with its whole text, and the way to its page.
export function CopyBlock({
  store,
  copy,
  node,
  canDelete,
}: {
  store: AppStore;
  copy: Copy;
  node: MemoryNode | "gone" | undefined;
  canDelete: boolean;
}) {
  if (node === undefined) {
    return <Loading />;
  }
  if (node === "gone") {
    return null;
  }
  const from = `copy:${copy.id}`;
  const open = () => {
    store.dreaming.go(
      {
        to: "memory",
        scope: copy.scope,
        page: { kind: "memory", id: copy.id },
        field: null,
      },
      from,
    );
  };
  const link = (
    <Button kind="link" className="memory-link" data-from={from} onClick={open}>
      <Title text={node.title} />
    </Button>
  );
  const scope = (
    <Mark>
      <ScopeName store={store} scope={copy.scope} />
    </Mark>
  );
  return canDelete ? (
    <div className="dream-copy">
      <div className="dream-now">
        <span className="dream-text">
          {link} <span className="memory-marks">{scope}</span>
        </span>
      </div>
      <NodeText node={node} />
      <div className="memory-bar">
        <Act
          store={store}
          aria-label={`${WRITE_COPY.delete}: ${node.title}`}
          onClick={() => {
            store.deleteCopy(copy, node.title);
          }}
        >
          {WRITE_COPY.delete}
        </Act>
      </div>
    </div>
  ) : (
    <section>
      <h2>{link}</h2>
      <div className="memory-marks">
        <Mark>{kindLabel(node.kind)}</Mark>
        {scope}
      </div>
      <NodeText node={node} />
    </section>
  );
}

function WrongButton({ store, one }: { store: AppStore; one: Shown }) {
  return (
    <Act
      store={store}
      aria-label={nameWith("NT5.button", one.title)}
      off={one.commit === null}
      onClick={() => {
        store.dreaming.askWrong();
      }}
    >
      {DREAM_COPY["NT5.button"]}
    </Act>
  );
}

function Decide({
  store,
  visit,
  one,
  part,
}: {
  store: AppStore;
  visit: DreamVisit;
  one: Shown;
  part: string;
}) {
  const missing = missingParts(visit);
  const id = useId();
  const refusedId = `${id}-refused`;
  return (
    <section className="dream-decide">
      <ul className="dream-points">
        {decideLines(one).map((words, i) => (
          <li key={i}>
            <Sentence words={words} />
          </li>
        ))}
      </ul>
      <EndMark part={part} />
      <div className="memory-bar">
        <Act
          store={store}
          kind="primary"
          off={missing > 0}
          about={
            missing > 0 ? id : visit.refused === null ? undefined : refusedId
          }
          onClick={() => {
            void store.dreaming.accept();
          }}
        >
          {DREAM_COPY["NT3.accept"]}
        </Act>
        <WrongButton store={store} one={one} />
        {missing > 0 && (
          <span id={id} className="memory-note">
            <Sentence words={counted("NT3.missing", missing)} />
          </span>
        )}
        {visit.refused !== null && (
          <span id={refusedId} className="memory-danger">
            {DREAM_COPY[visit.refused]}
          </span>
        )}
      </div>
    </section>
  );
}

// NT5, DP3: what the user said about it, and the way back from that.
function Rejected({
  store,
  visit,
  one,
}: {
  store: AppStore;
  visit: DreamVisit;
  one: Shown;
}) {
  const { rejected, refused } = visit;
  return (
    <>
      <Notice
        actions={
          <Act
            store={store}
            data-from="takeBack"
            onClick={() => {
              void store.dreaming.takeBack();
            }}
          >
            {DREAM_COPY["DP3.takeBack"]}
          </Act>
        }
      >
        {
          DREAM_COPY[
            one.isMemory ? "DP3.rejected.means" : "DP3.rejected.candidate"
          ]
        }
        {refused !== null && (
          <span className="memory-danger"> {DREAM_COPY[refused]}</span>
        )}
      </Notice>
      {rejected !== null && rejected.length > 0 && (
        <section>
          <p>{DREAM_COPY["NT5.madeFrom"]}</p>
          <ul className="memory-plain">
            {rejected.map(({ id, scope, title }) => (
              <li key={id}>
                <Button
                  kind="link"
                  className="memory-link"
                  data-from={`madeFrom:${id}`}
                  onClick={() => {
                    store.dreaming.go(
                      {
                        to: "memory",
                        scope: scopeOf(scope),
                        page: { kind: "memory", id },
                        field: null,
                      },
                      `madeFrom:${id}`,
                    );
                  }}
                >
                  {title === null ? (
                    DREAM_COPY["NT2.untitled"]
                  ) : (
                    <Title text={title} />
                  )}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

function Why({ one }: { one: Shown }) {
  const { for: pro, against } = one;
  return (
    <section>
      <h2>{DREAM_COPY["DP3.why"]}</h2>
      <p>
        <Sentence words={reasonWords(one)} />
      </p>
      {pro === undefined && against === undefined && (
        <p className="memory-note">{DREAM_COPY["DP3.noArguments"]}</p>
      )}
      {pro !== undefined && (
        <Argument title={DREAM_COPY["DP3.for"]} text={pro} />
      )}
      {against !== undefined && (
        <Argument title={DREAM_COPY["DP3.against"]} text={against} />
      )}
    </section>
  );
}

export function LearningBody({
  store,
  visit,
  page,
}: {
  store: AppStore;
  visit: DreamVisit;
  page: Extract<DreamPage, { kind: "learning" }>;
}) {
  const { learning: one, fault, notice, nodes } = visit;
  const said = useRef<HTMLDivElement>(null);
  useAsked(store, { notice: said });
  const failed = fault !== null && fault !== "gone" && (
    <Failed
      store={store}
      onAgain={() => {
        store.dreaming.load();
      }}
    />
  );
  if (one === null) {
    return fault === "gone" ? (
      <p>{DREAM_COPY["DP3.gone"]}</p>
    ) : (
      failed || <Loading />
    );
  }
  const { summary, openWhen, body, sources } = one;
  const parts = partsOf(one);
  const isAccepted =
    one.now === "benched" && nowKey(one, visit.wasHeld) === "DP3.now.accepted";
  const left = page.copies.filter(({ id }) => nodes[id] !== "gone");
  return (
    <>
      {failed}
      {one.now === "rejected" && (
        <Rejected store={store} visit={visit} one={one} />
      )}
      {(notice !== null || isAccepted) && (
        <div ref={said} className="memory-form-notice" tabIndex={-1}>
          <Notice>{DREAM_COPY[notice ?? "NT3.accepted"]}</Notice>
        </div>
      )}
      {(summary ?? openWhen ?? body) !== undefined && <ByModel />}
      {summary !== undefined && (
        <section>
          <h2>{NODE_COPY.summary}</h2>
          <p>
            <Escaped text={summary} oneLine />
            <EndMark part={parts.summary ?? ""} />
          </p>
        </section>
      )}
      {openWhen !== undefined && (
        <section>
          <h2>{NODE_COPY.openWhen}</h2>
          <p>
            <Escaped text={openWhen} oneLine />
            <EndMark part={parts.openWhen ?? ""} />
          </p>
        </section>
      )}
      {body !== undefined && (
        <section>
          <h2>{NODE_COPY.text}</h2>
          <BodyText text={body} />
          <EndMark part={parts.body ?? ""} />
        </section>
      )}
      {left.length > 0 && (
        <section>
          <h2>{DREAM_COPY["NT2.copies"]}</h2>
          <p>
            <Sentence
              words={say(left.length === 1 ? "NT2.merge.one" : "NT2.merge", {
                title: one.title ?? "",
              })}
            />
          </p>
          {left.map((copy) => (
            <CopyBlock
              key={copy.id}
              store={store}
              copy={copy}
              node={nodes[copy.id]}
              canDelete
            />
          ))}
        </section>
      )}
      {sources.length > 0 && (
        <section>
          <h2>{DREAM_COPY["DP3.sources"]}</h2>
          <ul className="memory-plain">
            {sources.map((source, i) => {
              const part = parts.sources[i] ?? "";
              return (
                <Source key={part} store={store} source={source} part={part} />
              );
            })}
          </ul>
        </section>
      )}
      <Why one={one} />
      {one.held ? (
        <Decide store={store} visit={visit} one={one} part={parts.decide} />
      ) : (
        canReject(one) && (
          <section className="dream-decide">
            <div className="memory-bar">
              <WrongButton store={store} one={one} />
            </div>
          </section>
        )
      )}
    </>
  );
}
