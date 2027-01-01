// The box for the JSON a server's docs show, and what became of it (V2.6 MCP5, MCP1 B); the pasted text is held only here.
import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import {
  type Block,
  type BlockServer,
  faultText,
  readBlock,
} from "../../model/toolServerBlock";
import { hostOf } from "../../model/serverForm";
import { SERVER_COPY, serverText } from "../../model/serverCopy";
import { Escaped, Named } from "../AskCard";
import { Button } from "../parts/Button";
import { Choice, CodeField } from "../parts/Field";
import { Notice } from "../parts/Notice";
import { folderName } from "./Row";

const FOLDER = "${workspaceFolder}";

// What the form says after a paste: names of fields only, never a value.
export interface Filled {
  leftEmpty: readonly string[];
  toFill: readonly string[];
  unused: readonly string[];
  hasFolder: boolean;
  isOldForm: boolean;
}

function fieldLabel(field: string): string {
  const [list = "", ...rest] = field.split(".");
  const name = rest.join(".");
  switch (list) {
    case "args":
      return serverText("form.argIn", { n: Number(name) + 1 });
    case "env":
    case "headers":
      return name;
    case "url":
      return SERVER_COPY["form.address"];
    case "key":
      return SERVER_COPY["form.key"];
    default:
      return SERVER_COPY["form.command"];
  }
}

function filledFrom(
  server: BlockServer,
  text: string,
  unused: readonly string[],
): Filled {
  const { setup } = server;
  return {
    leftEmpty: server.leftEmpty.map(fieldLabel),
    toFill: server.toFill.map(fieldLabel),
    unused: [...unused, ...server.unused],
    hasFolder:
      setup.kind === "program" &&
      text.includes(FOLDER) &&
      [...setup.args, ...setup.env.map(({ value }) => value)].some((value) =>
        value.includes("."),
      ),
    isOldForm: setup.kind === "service" && setup.isOldForm,
  };
}

function Names({ names }: { names: readonly string[] }) {
  return <Named text={names.join(", ")} />;
}

export function FilledNotice({
  filled,
  onAgain,
}: {
  filled: Filled;
  onAgain: () => void;
}) {
  const say = (key: Parameters<typeof serverText>[0], names: ReactNode) => {
    const [before, after] = SERVER_COPY[key].split("{fields}");
    return (
      <li>
        {before}
        {names}
        {after}
      </li>
    );
  };
  const lines = [
    filled.leftEmpty.length > 0 && "leftEmpty",
    filled.toFill.length > 0 && "toFill",
    filled.hasFolder && "folder",
    filled.isOldForm && "sse",
    filled.unused.length > 0 && "unused",
  ].filter((line) => line !== false);
  return (
    <Notice
      kind="needs"
      actions={
        <Button onClick={onAgain}>{SERVER_COPY["form.pasteAgain"]}</Button>
      }
    >
      <span role="status">{SERVER_COPY["form.filled"]}</span>
      {lines.length > 0 && (
        <ul>
          {filled.leftEmpty.length > 0 &&
            say("form.leftEmpty", <Names names={filled.leftEmpty} />)}
          {filled.toFill.length > 0 &&
            say("form.toFill", <Names names={filled.toFill} />)}
          {filled.hasFolder && (
            <li>{serverText("form.folder", { from: FOLDER, to: "." })}</li>
          )}
          {filled.isOldForm && <li>{SERVER_COPY["form.sse"]}</li>}
          {filled.unused.length > 0 &&
            say("form.unused", <Names names={filled.unused} />)}
        </ul>
      )}
    </Notice>
  );
}

const placeOf = ({ setup }: BlockServer): string =>
  setup.kind === "service" ? hostOf(setup.address) : folderName(setup.command);

type Several = Extract<Block, { ok: true }>;

export function PasteBox({
  onFill,
  onHolds,
  onPicks,
}: {
  onFill: (server: BlockServer, filled: Filled) => void;
  // Whether something stands here that leaving would lose; never the text itself.
  onHolds: (holds: boolean) => void;
  // Whether the user has to pick a server first; the form waits until then.
  onPicks: (picks: boolean) => void;
}) {
  const id = useId();
  const [text, setText] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [several, setSeveral] = useState<{
    block: Several;
    text: string;
  } | null>(null);
  const [picked, setPicked] = useState("");
  const holds = text.trim() !== "" || several !== null;
  const picks = several !== null;
  const box = useRef<HTMLElement>(null);
  useEffect(() => {
    onHolds(holds);
  }, [onHolds, holds]);
  useEffect(() => {
    onPicks(picks);
    if (picks) {
      box.current?.querySelector("input")?.focus();
    }
    return () => {
      onPicks(false);
    };
  }, [onPicks, picks]);
  const read = (raw: string) => {
    const block = readBlock(raw);
    if (!block.ok) {
      setError(faultText(block.fault));
      return;
    }
    setText("");
    setError(null);
    const [only, ...others] = block.servers;
    if (only !== undefined && others.length === 0) {
      onFill(only, filledFrom(only, raw, block.unused));
    } else {
      setSeveral({ block, text: raw });
    }
  };
  if (several !== null) {
    const { block, text: raw } = several;
    return (
      <section ref={box}>
        <h2>{SERVER_COPY["form.pasteTitle"]}</h2>
        <Choice
          className="stacked"
          label={serverText("form.pick", { n: block.servers.length })}
          options={block.servers.map((server, i) => ({
            value: String(i),
            label: (
              <span>
                <Named text={server.name} />{" "}
                <span className="kind">
                  ·{" "}
                  {
                    SERVER_COPY[
                      server.setup.kind === "service"
                        ? "page.service"
                        : "page.program"
                    ]
                  }{" "}
                  · <Escaped text={placeOf(server)} oneLine />
                </span>
              </span>
            ),
          }))}
          value={picked}
          onPick={(value) => {
            const server = block.servers[Number(value)];
            setPicked(value);
            if (server !== undefined) {
              setSeveral(null);
              onFill(server, filledFrom(server, raw, block.unused));
            }
          }}
        />
        <p className="help">{SERVER_COPY["form.pickHelp"]}</p>
        <Button
          onClick={() => {
            setSeveral(null);
          }}
        >
          {SERVER_COPY["form.pasteAgain"]}
        </Button>
      </section>
    );
  }
  return (
    <section>
      <h2>{SERVER_COPY["form.pasteTitle"]}</h2>
      <p id={`${id}-help`} className="help">
        {SERVER_COPY["form.pasteHelp"]}
      </p>
      <CodeField
        label={SERVER_COPY["form.paste"]}
        value={text}
        error={error}
        about={`${id}-help`}
        focusKey="paste"
        onChange={(value, isPaste) => {
          setText(value);
          setError(null);
          if (isPaste) {
            read(value);
          }
        }}
      />
      <Button
        disabled={text.trim() === ""}
        onClick={() => {
          read(text);
        }}
      >
        {SERVER_COPY["form.fill"]}
      </Button>
    </section>
  );
}
