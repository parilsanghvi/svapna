// TF2, TF3, TR3: a tool group's one line, a button that opens and closes it; its rows are the virtualiser's own rows.
import { memo } from "react";
import type { ToolGroup } from "../model/fold";
import { Fold } from "./parts/Fold";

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
        <Fold
          open={open}
          onToggle={() => {
            onToggle(group.id);
          }}
          line={group.line}
        />
      </div>
    );
  },
  (a, b) =>
    a.open === b.open &&
    a.onToggle === b.onToggle &&
    a.group.id === b.group.id &&
    a.group.line === b.group.line,
);
