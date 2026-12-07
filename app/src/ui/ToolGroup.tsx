// TF2, TF3, TR3: a tool group's one line, a button that opens and closes it; its rows are the virtualiser's own rows.
import { memo } from "react";
import type { ToolGroup } from "../model/fold";

export const ToolGroupLine = memo(
  function ToolGroupLine({
    group,
    open,
    onToggle,
  }: {
    group: ToolGroup;
    open: boolean;
    onToggle: (groupId: string) => void;
  }) {
    return (
      <div className="row tool-group">
        <button
          type="button"
          className="tool-line tool-group-line"
          onClick={() => {
            onToggle(group.id);
          }}
          aria-expanded={open}
        >
          <span className="caret">{open ? "▾" : "▸"}</span> {group.line}
        </button>
      </div>
    );
  },
  (a, b) =>
    a.open === b.open &&
    a.onToggle === b.onToggle &&
    a.group.id === b.group.id &&
    a.group.line === b.group.line,
);
