// A4 N1 to N3: the Auto risk notice, a native modal; Not now first and focused, so Enter never accepts blindly.
import { useRef } from "react";
import { AUTO_NOTICE, NOTICE_COPY } from "../model/copy";
import { escapePieces } from "../model/escape";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";
import { Card } from "./Cards";
import { folderOf } from "./Chrome";

function plain(text: string): string {
  return escapePieces(text)
    .map((p) => ("text" in p ? p.text : p.escape))
    .join("");
}

// N2: AUTO_NOTICE's own layout: a heading, then paragraphs, a list's items starting "- ".
function Block({ block }: { block: string }) {
  const lines = block.split("\n");
  const items = lines.filter((l) => l.startsWith("- "));
  const text = lines.filter((l) => !l.startsWith("- ")).join(" ");
  return (
    <>
      {text !== "" && <p>{text}</p>}
      {items.length > 0 && (
        <ul>
          {items.map((item) => (
            <li key={item}>{item.slice(2)}</li>
          ))}
        </ul>
      )}
    </>
  );
}

export function AutoNoticeCard({ store }: { store: AppStore }) {
  const notice = useAppState(store, (s) => s.autoNotice);
  const connected = useAppState(store, (s) => s.connection === "connected");
  const project = useAppState(store, () =>
    notice === null ? "" : folderOf(store, notice.projectId),
  );
  const notNow = useRef<HTMLButtonElement>(null);
  if (notice === null) {
    return null;
  }
  const [heading = "", ...blocks] = AUTO_NOTICE.split("\n\n");
  const [before = "", after = ""] = heading.split(NOTICE_COPY.project);
  return (
    <Card
      title={`${before}${plain(project)}${after}`}
      heading={
        <>
          {before}
          <code>
            <Escaped text={project} />
          </code>
          {after}
        </>
      }
      initialFocus={notNow}
      onClose={() => {
        store.closeNotice();
      }}
    >
      {blocks.map((block) => (
        <Block key={block} block={block} />
      ))}
      <div className="actions">
        <button
          ref={notNow}
          type="button"
          className="ghost"
          onClick={() => {
            store.closeNotice();
          }}
        >
          {NOTICE_COPY.notNow}
        </button>
        <button
          type="button"
          className="primary"
          disabled={!connected || notice.busy}
          onClick={() => {
            void store.turnOnAuto();
          }}
        >
          {NOTICE_COPY.turnOn}
        </button>
      </div>
      {notice.error !== null && <div className="ask-error">{notice.error}</div>}
    </Card>
  );
}
