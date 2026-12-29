// The picker: a filter over titles and a flat list, for a parent or a link (M5 LN6, LN8, KB3).
import { useRef, useState } from "react";
import { type Pick, filterPicks } from "../../model/memoryDrafts";
import { LIST_COPY, NODE_COPY } from "../../model/memoryCopy";
import { LINK_COPY, REMOVE_COPY } from "../../model/memoryFormCopy";
import { Card } from "../Cards";
import { announce } from "../Live";
import { Button } from "../parts/Button";
import { TextField } from "../parts/Field";
import { Sentence, StandIn, Title } from "./Bits";

export function Picker({
  picks,
  marked,
  onPick,
  onClose,
}: {
  picks: readonly Pick[];
  marked: boolean;
  onPick: (id: string) => void;
  onClose: () => void;
}) {
  const [filter, setFilter] = useState("");
  const box = useRef<HTMLTextAreaElement>(null);
  const shown = filterPicks(picks, filter);
  return (
    <Card
      title={LINK_COPY.pick}
      initialFocus={box}
      onClose={() => {
        // KB4: Escape clears the filter only from its own box.
        if (filter !== "" && document.activeElement === box.current) {
          setFilter("");
        } else {
          onClose();
        }
      }}
    >
      <TextField
        label={LIST_COPY.filter}
        value={filter}
        error={null}
        boxRef={box}
        onChange={(text) => {
          setFilter(text);
          if (text !== "") {
            announce(LIST_COPY.count(filterPicks(picks, text).length));
          }
        }}
      />
      {shown.length === 0 ? (
        <p>
          {filter === "" ? (
            NODE_COPY.none
          ) : (
            <Sentence words={LIST_COPY.noMatch(filter)} />
          )}
        </p>
      ) : (
        <ul className="memory-plain memory-picks">
          {shown.map((p) => (
            <li key={p.id}>
              <Button
                kind="ghost"
                className="memory-pick"
                onClick={() => {
                  onClose();
                  onPick(p.id);
                }}
              >
                {p.title === null ? (
                  <StandIn>{NODE_COPY.topLevel}</StandIn>
                ) : (
                  <Title text={p.title} />
                )}
                {marked && p.user && (
                  <span className="memory-note">{LIST_COPY.allProjects}</span>
                )}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <div className="actions">
        <Button onClick={onClose}>{REMOVE_COPY.cancel}</Button>
      </div>
    </Card>
  );
}
