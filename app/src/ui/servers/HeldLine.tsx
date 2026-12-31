// Above a chat's message box: the list of MCP servers changed outside svapna, or can't be read (V2.6 MCP5 5d).
import { useEffect } from "react";
import { SERVER_COPY } from "../../model/serverCopy";
import { type AppStore, useAppState } from "../../model/store";
import { Button } from "../parts/Button";
import { Notice } from "../parts/Notice";

export function HeldServersLine({
  store,
  projectId,
}: {
  store: AppStore;
  projectId: string;
}) {
  const state = useAppState(store, (s) => s.servers.status?.state);
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  useEffect(() => {
    if (isConnected) {
      store.mcp.need(projectId);
    }
  }, [store, projectId, isConnected]);
  if (state !== "changedOutside" && state !== "unreadable") {
    return null;
  }
  const isHeld = state === "changedOutside";
  return (
    <Notice
      kind={isHeld ? "needs" : "problem"}
      className="held-line held-servers"
      actions={
        <Button
          onClick={() => {
            store.openServers(projectId);
          }}
        >
          {SERVER_COPY[isHeld ? "held.see" : "in.open"]}
        </Button>
      }
    >
      {SERVER_COPY[isHeld ? "held.line" : "bad.line"]}
    </Notice>
  );
}
