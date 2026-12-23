// What a chat says of memory at a task: the notice where it started, and the memories that helped where it ended (M5 SN5, TL).
import { Fragment, useId } from "react";
import type { TaskMemory } from "../../generated/TaskMemory";
import { capText } from "../../model/copy";
import { isMemoryId } from "../../model/memory";
import { HELPED_COPY, SIGN_COPY } from "../../model/memoryCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped } from "../AskCard";
import { Button } from "../parts/Button";
import { StandIn } from "./Bits";

export function TaskNotice({
  store,
  chatId,
  row,
  taskId,
}: {
  store: AppStore;
  chatId: string;
  row: string;
  taskId: string;
}) {
  const state = useAppState(store, (s) =>
    s.memory.notices.get(chatId)?.get(taskId),
  );
  if (state === undefined) {
    return null;
  }
  const key = `notice:${taskId}`;
  return (
    <div className="row quiet">
      {state === "held" ? SIGN_COPY.taskHeld : SIGN_COPY.taskUnavailable}{" "}
      <Button
        kind="link"
        className="in-line"
        data-from={key}
        onClick={() => {
          store.openMemory({ kind: "user" }, { chatId, row, key });
        }}
      >
        {SIGN_COPY.open}
      </Button>
    </div>
  );
}

// TL5: while memory isn't working a link stays in the Tab order and says why it does nothing.
export function Helped({
  store,
  chatId,
  row,
  memories,
  more,
}: {
  store: AppStore;
  chatId: string;
  row: string;
  memories: readonly TaskMemory[];
  more: number;
}) {
  const projectId = useAppState(
    store,
    (s) => s.sidebar[chatId]?.info.projectId,
  );
  const inert = useAppState(
    store,
    (s) => s.memory.status?.state === "unavailable",
  );
  const why = useId();
  if (memories.length === 0) {
    return null;
  }
  const comma = (i: number) =>
    i < memories.length - 1 && (
      <span className="helped-comma" aria-hidden>
        ,
      </span>
    );
  const link = (memory: TaskMemory, i: number, title: string | null) => {
    const key = `helped:${row}:${String(i)}`;
    return (
      <Button
        kind="link"
        className={title === null ? "in-line helped-id" : "in-line"}
        data-from={key}
        aria-disabled={inert}
        aria-describedby={inert ? why : undefined}
        title={inert ? HELPED_COPY.inert : undefined}
        onClick={() => {
          if (!inert && projectId !== undefined) {
            store.openMemory(
              memory.scope === "user"
                ? { kind: "user" }
                : { kind: "project", projectId },
              { chatId, row, key },
              { kind: "memory", id: memory.id },
              title,
            );
          }
        }}
      >
        {title === null ? (
          <Escaped text={capText(memory.id)} oneLine />
        ) : (
          <>
            {'"'}
            <Escaped text={capText(title)} oneLine />
            {'"'}
          </>
        )}
        {comma(i)}
      </Button>
    );
  };
  return (
    <div className="task-helped">
      {HELPED_COPY.says}
      {memories.map((memory, i) => {
        const title = memory.title ?? null;
        return (
          <Fragment key={i}>
            {title !== null ? (
              link(memory, i, title)
            ) : (
              <span className="helped-untitled">
                <StandIn>{HELPED_COPY.noTitle}</StandIn>
                {"\u00a0"}
                {isMemoryId(memory.id) ? (
                  link(memory, i, null)
                ) : (
                  <code>
                    <Escaped text={capText(memory.id)} oneLine />
                    {comma(i)}
                  </code>
                )}
              </span>
            )}{" "}
          </Fragment>
        );
      })}
      {more > 0 && HELPED_COPY.more(more)}
      {inert && (
        <span id={why} className="sr-only">
          {HELPED_COPY.inert}
        </span>
      )}
    </div>
  );
}
