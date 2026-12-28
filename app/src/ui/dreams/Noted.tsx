// What the user noted: its line in the chat, and the project's waiting list (V2.5 D10b CP2, WL).
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { DREAM_COPY, say, tell } from "../../model/dreamCopy";
import {
  type DreamFault,
  type DreamsState,
  NO_LIST,
  type Noted,
  saysOff,
} from "../../model/dreams";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Marks, Sentence } from "../memory/Bits";
import { Button } from "../parts/Button";
import { Icon } from "../parts/Icon";
import { Act, Failed, Loading, nameWith } from "./parts";

export function NotedRow({
  store,
  chatId,
  row,
}: {
  store: AppStore;
  chatId: string;
  row: { id: string; itemId: string; text: string };
}) {
  const isOff = useAppState(store, (s) => saysOff(s.dreams));
  return (
    <div className="row quiet">
      <Sentence words={say("CP2.noted", { title: row.text })} />{" "}
      {isOff && `${DREAM_COPY["CP2.dreamsOff"]} `}
      <Button
        kind="link"
        data-from={`noted:${row.id}`}
        onClick={() => {
          store.seeNoted(chatId, row.itemId, row.id);
        }}
      >
        {DREAM_COPY["CP2.see"]}
      </Button>
    </div>
  );
}

export function FaultWords({ fault }: { fault: DreamFault }) {
  return (
    <Sentence
      words={
        fault.kind === "other"
          ? say("RU3.failed")
          : fault.why === "guardFailed" && fault.path !== null
            ? say("RU3.guardFailed", { value: fault.path })
            : say("RU3.dreamStateUnavailable")
      }
    />
  );
}

function stateWords(item: Noted, d: DreamsState): string {
  switch (item.state) {
    case "waiting":
      return !d.on
        ? DREAM_COPY["WL2.other"]
        : saysOff(d)
          ? DREAM_COPY["WL2.waitingOff"]
          : DREAM_COPY["WL2.waiting"];
    case "lookedAt":
      return DREAM_COPY["WL2.lookedAt"];
    case "beingChecked":
      return DREAM_COPY["WL2.beingChecked"];
    case "needsYou":
      return DREAM_COPY["WL2.needsYou"];
    default:
      return DREAM_COPY["WL2.other"];
  }
}

function hiddenWords(item: Noted, d: DreamsState): string | null {
  switch (item.shown ? undefined : item.hiddenWhy) {
    case "noRoom":
      return DREAM_COPY["WL2.hidden.noRoom"];
    case "notLookedAt":
      return DREAM_COPY[
        d.on ? "WL2.hidden.notLookedAt" : "WL2.hidden.notLookedAt.off"
      ];
    case "needsYou":
      return DREAM_COPY["WL2.hidden.needsYou"];
    default:
      return null;
  }
}

function ItemRow({
  store,
  projectId,
  item,
}: {
  store: AppStore;
  projectId: string;
  item: Noted;
}) {
  const d = useAppState(store, (s) => s.dreams);
  const said = d.lists[projectId]?.rows[item.id];
  const needsYou = item.state === "needsYou";
  // WL2: what a dream has taken up is judged on its own page.
  const learning =
    d.on && (needsYou || item.state === "beingChecked")
      ? (item.learning ?? null)
      : null;
  const leads = needsYou ? "NT3.see" : "NT5.button";
  const from = `item:${item.id}`;
  const hidden = hiddenWords(item, d);
  return (
    <li className="dream-line" tabIndex={-1} data-item={item.id}>
      <span className="dream-text">
        <Escaped text={item.text} />{" "}
        <span className="memory-marks">
          <Marks
            marks={[
              { text: stateWords(item, d), stale: needsYou },
              ...(hidden === null ? [] : [{ text: hidden, stale: !needsYou }]),
            ]}
          />
        </span>
      </span>
      {said !== undefined && (
        <span className="memory-danger">
          <Sentence words={said} />
        </span>
      )}
      {learning === null ? (
        <Act
          store={store}
          kind="ghost"
          aria-label={nameWith("WL2.remove", item.text)}
          onClick={() => {
            void store.noted.remove(projectId, item.id);
          }}
        >
          {DREAM_COPY["WL2.remove"]}
        </Act>
      ) : (
        <Button
          kind={needsYou ? "secondary" : "ghost"}
          aria-label={nameWith(leads, item.text)}
          data-from={from}
          onClick={() => {
            store.openLearning(learning, item.text, from);
          }}
        >
          {DREAM_COPY[leads]}
        </Button>
      )}
    </li>
  );
}

const isOut = (el: Element) => !el.isConnected;

export function WaitingList({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const { items, fault, goTo } = useAppState(
    store,
    (s) => s.dreams.lists[projectId] ?? NO_LIST,
  );
  const [isShut, setShut] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const focused = useRef<{ el: Element; row: number } | null>(null);
  const seen = useRef<number | null>(null);
  useEffect(() => store.noted.watchList(projectId), [store, projectId]);
  const count = items?.length ?? 0;
  const open = count > 0 && !isShut;
  // WL2: when the row with the focus goes, the next one's button takes it, and after the last one the heading.
  useLayoutEffect(() => {
    const was = focused.current;
    if (
      was === null ||
      !isOut(was.el) ||
      document.activeElement !== document.body
    ) {
      return;
    }
    focused.current = null;
    const rows = list.current?.children;
    const row = rows?.[Math.min(was.row, rows.length - 1)];
    (row?.querySelector("button") ?? heading.current)?.focus();
  }, [items]);
  // CP2: "See the list" leads to the item, or to the heading when it has left.
  useEffect(() => {
    if (goTo === null || goTo.n === seen.current) {
      return;
    }
    seen.current = goTo.n;
    setShut(false);
    const row = [...(list.current?.children ?? [])].find(
      (li) => li instanceof HTMLElement && li.dataset.item === goTo.id,
    );
    const el = row instanceof HTMLElement ? row : heading.current;
    el?.focus({ preventScroll: true });
    el?.scrollIntoView({ block: "center" });
  }, [goTo]);
  const title = `${DREAM_COPY["WL1.title"]}${count > 0 ? ` (${String(count)})` : ""}`;
  return (
    <section
      className="dream-waiting"
      onFocus={(e) => {
        const li = e.target.closest("li");
        focused.current =
          li === null
            ? null
            : {
                el: e.target,
                row: [...(list.current?.children ?? [])].indexOf(li),
              };
      }}
      onBlur={(e) => {
        const el = e.target;
        queueMicrotask(() => {
          if (focused.current?.el === el && !isOut(el)) {
            focused.current = null;
          }
        });
      }}
    >
      <h2 ref={heading} className="dream-head" tabIndex={-1}>
        {count > 0 ? (
          <Button
            kind="ghost"
            className="dream-fold flush"
            aria-expanded={open}
            onClick={() => {
              setShut(open);
            }}
          >
            <Icon name={open ? "chevron-down" : "chevron-right"} />
            <span>{title}</span>
          </Button>
        ) : (
          title
        )}
      </h2>
      {fault !== null ? (
        <Failed
          store={store}
          words={<FaultWords fault={fault} />}
          onAgain={() => {
            store.noted.readList(projectId);
          }}
        />
      ) : items === null ? (
        <Loading />
      ) : (
        items.length === 0 && <p className="memory-note">{tell("WL1.empty")}</p>
      )}
      {open && (
        <ul ref={list} className="memory-plain dream-lines">
          {items?.map((item) => (
            <ItemRow
              key={item.id}
              store={store}
              projectId={projectId}
              item={item}
            />
          ))}
        </ul>
      )}
    </section>
  );
}
