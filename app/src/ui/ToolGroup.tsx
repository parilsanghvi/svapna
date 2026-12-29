// TF2, TF3, TR3: a tool group's one line, a button that opens and closes it; its rows are the virtualiser's own rows.
import { memo } from "react";
import type { ToolGroup } from "../model/fold";
import { Fold } from "./parts/Fold";
import { RowTime } from "./RowTime";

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
        <RowTime at={group.at} onHover />
      </div>
    );
  },
  (a, b) =>
    a.open === b.open &&
    a.onToggle === b.onToggle &&
    a.group.id === b.group.id &&
    a.group.line === b.group.line &&
    a.group.at === b.group.at,
);
