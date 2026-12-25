// What svapna picked up from the user's folder or couldn't, and moving the chat to the folder's branch (catch-up A1 to A5).
import { useEffect, useId, useRef, useState } from "react";
import type { LeftOut } from "../generated/LeftOut";
import type { Row } from "../model/chat";
import {
  CATCH_UP_COPY,
  type Part,
  WAITS_FOR,
  fileStatusCopy,
  movedParts,
  moveButtonParts,
  otherBranchParts,
  pickedUpParts,
  samePlace,
  skippedCopy,
  waitingParts,
} from "../model/catchUpCopy";
import { SKIP_COPY, SKIP_UNKNOWN } from "../model/copy";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Button } from "./parts/Button";
import { Fold } from "./parts/Fold";

const FIRST_ROWS = 10;

function useFolder(store: AppStore, chatId: string): string {
  return useAppState(store, (s) => s.sidebar[chatId]?.info.folder ?? "");
}

export function Words({ parts }: { parts: readonly Part[] }) {
  return parts.map((part, i) =>
    typeof part === "string" ? (
      <Escaped key={i} text={part} oneLine />
    ) : (
      <code key={i}>
        <Escaped text={part.code} oneLine />
      </code>
    ),
  );
}

function LeftOutFiles({ files, total }: { files: LeftOut[]; total: number }) {
  return (
    <>
      <p>{CATCH_UP_COPY.leftOut}</p>
      <ul className="task-files">
        {files.map(({ path, reason }) => (
          <li key={path}>
            <code>
              <Escaped text={path} oneLine />
            </code>
            {" · "}
            {SKIP_COPY[reason] ?? SKIP_UNKNOWN}
          </li>
        ))}
      </ul>
      {total > files.length && (
        <p>{CATCH_UP_COPY.moreLeftOut(total - files.length)}</p>
      )}
    </>
  );
}

function PickedFiles({ row }: { row: Extract<Row, { kind: "pickedUp" }> }) {
  const [all, setAll] = useState(false);
  const firstNew = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (all) {
      firstNew.current?.focus();
    }
  }, [all]);
  const files = all ? row.files : row.files.slice(0, FIRST_ROWS);
  const unlisted = row.total - row.files.length;
  return (
    <div className="picked-files">
      <ul className="task-files">
        {files.map(({ path, status }, i) => (
          <li
            key={path}
            ref={i === FIRST_ROWS ? firstNew : undefined}
            tabIndex={i === FIRST_ROWS ? -1 : undefined}
          >
            <code>
              <Escaped text={path} oneLine />
            </code>
            {" · "}
            {fileStatusCopy(status)}
          </li>
        ))}
      </ul>
      {files.length < row.files.length && (
        <Button
          kind="link"
          onClick={() => {
            setAll(true);
          }}
        >
          {CATCH_UP_COPY.showMore(row.files.length - files.length)}
        </Button>
      )}
      {unlisted > 0 && <p>{CATCH_UP_COPY.moreFiles(unlisted)}</p>}
      {row.leftOutTotal > 0 && (
        <LeftOutFiles files={row.leftOut} total={row.leftOutTotal} />
      )}
    </div>
  );
}

export function PickedUp({
  row,
  store,
  chatId,
}: {
  row: Extract<Row, { kind: "pickedUp" }>;
  store: AppStore;
  chatId: string;
}) {
  const [open, setOpen] = useState(false);
  const folder = useFolder(store, chatId);
  return (
    <div className="row tool-group picked-up">
      <Fold
        open={open}
        onToggle={() => {
          setOpen(!open);
        }}
        line={<Words parts={pickedUpParts(row, folder)} />}
      >
        <PickedFiles row={row} />
      </Fold>
    </div>
  );
}

export function NotPickedUp({
  row,
  store,
  chatId,
}: {
  row: Extract<Row, { kind: "notPickedUp" }>;
  store: AppStore;
  chatId: string;
}) {
  const folder = useFolder(store, chatId);
  const { waitsFor } = row;
  if (row.reason !== "waiting" || waitsFor === null) {
    return (
      <div className="row quiet catch-up">
        <Escaped text={skippedCopy(row, folder)} oneLine />
      </div>
    );
  }
  const [before, after] = waitingParts(folder);
  return (
    <div className="row quiet catch-up">
      <Escaped text={before} oneLine />
      <Button
        kind="link"
        onClick={() => {
          store.goToRow(chatId, waitsFor.row);
        }}
      >
        {WAITS_FOR[waitsFor.what]}
      </Button>
      {after}
    </div>
  );
}

// Whether svapna last read the folder on the chat's own branch.
export function useOnOwnBranch(store: AppStore, chatId: string): boolean {
  return useAppState(store, (s) => {
    const w = s.workspaces[chatId];
    return (
      w?.chatBranch != null &&
      w.folderBranch != null &&
      samePlace(w.chatBranch, w.folderBranch)
    );
  });
}

// Catch-up A3, A4b: only the newest line or card about another branch has the button.
export function MoveChat({
  row,
  store,
  chatId,
}: {
  row: string;
  store: AppStore;
  chatId: string;
}) {
  const why = useId();
  const spot = useAppState(store, (s) => s.views[chatId]?.moveSpot ?? null);
  const move = useAppState(store, (s) => s.moves[chatId]);
  const onOwn = useOnOwnBranch(store, chatId);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const readOnly = useAppState(store, () => store.isReadOnly(chatId));
  const working = useAppState(store, (s) => {
    const info = s.sidebar[chatId]?.info;
    return (
      (s.views[chatId]?.taskOpen ?? info?.openTask) === true ||
      info?.state === "running" ||
      info?.state === "interrupted" ||
      s.workspaces[chatId]?.catchingUp === true
    );
  });
  if (spot?.row !== row || readOnly) {
    return null;
  }
  const mine = move?.spot === spot ? move : undefined;
  const place = mine?.place ?? spot.place;
  return (
    <>
      {!onOwn && (
        <div className="actions">
          <Button
            className="wraps"
            disabled={!connected || working || mine?.busy === true}
            aria-describedby={working ? why : undefined}
            onClick={() => {
              void store.moveBranch(chatId, spot, place);
            }}
          >
            <Words parts={moveButtonParts(place)} />
          </Button>
          {working && (
            <span id={why} className="help">
              {CATCH_UP_COPY.whyDisabled}
            </span>
          )}
        </div>
      )}
      {mine?.said != null && (
        <p role="status">
          <Words parts={mine.said} />
        </p>
      )}
    </>
  );
}

export function OtherBranch({
  row,
  store,
  chatId,
}: {
  row: Extract<Row, { kind: "otherBranch" }>;
  store: AppStore;
  chatId: string;
}) {
  const folder = useFolder(store, chatId);
  return (
    <div className="row quiet catch-up">
      <p>
        <Words parts={otherBranchParts(row, folder)} />
      </p>
      <MoveChat row={row.id} store={store} chatId={chatId} />
    </div>
  );
}

export function ChatMoved({
  row,
}: {
  row: Extract<Row, { kind: "chatMoved" }>;
}) {
  return (
    <div className="row quiet catch-up" data-row={row.id} tabIndex={-1}>
      <Words parts={movedParts(row.to)} />
    </div>
  );
}

export function Checking({
  store,
  chatId,
}: {
  store: AppStore;
  chatId: string;
}) {
  const folder = useFolder(store, chatId);
  return (
    <div className="row quiet working">
      <span className="working-dot" aria-hidden="true" />
      <span className="catch-up">
        <Escaped text={CATCH_UP_COPY.checking(folder)} oneLine />
      </span>
    </div>
  );
}
