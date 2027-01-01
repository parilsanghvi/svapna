// The form for one MCP server; what is typed or pasted lives here and nowhere else (V2.6 MCP5 B1, pictures "b-").
import {
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { ToolServerSignIn } from "../../generated/ToolServerSignIn";
import type { ToolServerView } from "../../generated/ToolServerView";
import {
  type Fault,
  type Faults,
  type ServerForm,
  changesSetup,
  emptyForm,
  formFaults,
  formOfBlock,
  formOfServer,
  isMoved,
  isOnThisPc,
  isSentAsBearer,
  isTouched,
  keepsKey,
  refusedFault,
  withLost,
  restFate,
  serverOfForm,
} from "../../model/serverForm";
import {
  SERVER_COPY,
  type ServerKey,
  countText,
  serverText,
} from "../../model/serverCopy";
import type { SaveResult } from "../../model/servers";
import { type AppStore, useAppState } from "../../model/store";
import { Escaped, Named } from "../AskCard";
import { covered } from "../Cards";
import { folderOf } from "../Chrome";
import { Confirm } from "../Confirm";
import { Button } from "../parts/Button";
import {
  Choice,
  FieldError,
  SecretField,
  TextField,
  Tick,
} from "../parts/Field";
import { Fold } from "../parts/Fold";
import { type Filled, FilledNotice, PasteBox } from "./Paste";
import { folderName } from "./Row";
import { Say } from "./Say";
import { LinesPasted, SavedValue, Values, faultText } from "./Values";

const NO_FAULTS: Faults = new Map();

// What the owner of a program can't be protected from, before anything is entered (MCP2 part 12).
function Risk({ form }: { form: ServerForm }) {
  const program = folderName(form.command.trim()).toLowerCase();
  const isContainer = /^(docker|podman)(\.exe)?$/.test(program);
  const more: ServerKey[] =
    form.kind === "program"
      ? [
          "risk.env",
          "risk.files",
          ...(isContainer ? ["risk.docker" as const] : []),
        ]
      : [];
  const main: ServerKey =
    form.kind === "program"
      ? "risk.program"
      : isOnThisPc(form.address)
        ? "risk.local"
        : "risk.service";
  return (
    <section className="ts-risk">
      <h2>{SERVER_COPY["risk.title"]}</h2>
      <p>{SERVER_COPY[main]}</p>
      {more.length > 0 && (
        <ul>
          {more.map((key) => (
            <li key={key}>{SERVER_COPY[key]}</li>
          ))}
        </ul>
      )}
    </section>
  );
}

interface PartProps {
  form: ServerForm;
  saved: ToolServerView | null;
  faults: Faults;
  // As it stands now, not as it stood when the form was opened.
  signIn: ToolServerSignIn | null;
  edit: (patch: Partial<ServerForm>) => void;
}

function ProgramFields({ form, saved, faults, edit }: PartProps) {
  const fault = faults.get("command");
  const moved = isMoved(form, saved);
  return (
    <>
      <TextField
        label={SERVER_COPY["form.command"]}
        value={form.command}
        error={faultText(fault)}
        help={fault === undefined ? SERVER_COPY["form.commandHelp"] : undefined}
        onChange={(command) => {
          edit({ command });
        }}
      />
      <Values
        list="args"
        rows={form.args}
        isMoved={moved}
        faults={faults}
        onChange={(args) => {
          edit({ args });
        }}
      />
      <Values
        list="env"
        rows={form.env}
        isMoved={moved}
        faults={faults}
        onChange={(env) => {
          edit({ env });
        }}
      />
    </>
  );
}

function RestLine({ form, saved, edit }: Omit<PartProps, "faults" | "signIn">) {
  const isPath = saved?.setup.kind === "service" && saved.setup.addressSecret;
  switch (restFate(form, saved)) {
    case "none":
      return undefined;
    case "kept":
      return (
        <span className="ts-saved rest">
          <span>{SERVER_COPY[isPath ? "more.pathHidden" : "edit.rest"]}</span>
          <Button
            kind="ghost"
            className="ts-rest-remove"
            onClick={() => {
              edit({ rest: null });
            }}
          >
            {SERVER_COPY["edit.removeRest"]}
          </Button>
        </span>
      );
    case "replaced":
      return SERVER_COPY[isPath ? "edit.replacesPath" : "edit.replaces"];
    case "gone":
      return SERVER_COPY[isPath ? "edit.restGonePath" : "edit.restGone"];
    case "again":
      return SERVER_COPY["edit.restAgain"];
  }
}

function KeyField({ form, saved, faults, signIn, edit }: PartProps) {
  const box = useRef<HTMLInputElement>(null);
  const [wantsFocus, setWantsFocus] = useState(false);
  useLayoutEffect(() => {
    if (wantsFocus) {
      box.current?.focus();
      setWantsFocus(false);
    }
  }, [wantsFocus]);
  const remove = (
    <Button
      kind="ghost"
      className={keepsKey(form, saved) ? "" : "flush"}
      onClick={() => {
        setWantsFocus(true);
        edit({ keptKey: { kind: "none" }, key: "" });
      }}
    >
      {SERVER_COPY["edit.removeKey"]}
    </Button>
  );
  if (keepsKey(form, saved)) {
    return (
      <SavedValue
        label={SERVER_COPY["form.key"]}
        text={
          <Say
            k="more.keySaved"
            fill={{
              header: (
                <code>
                  <Escaped text={form.header} oneLine />
                </code>
              ),
            }}
          />
        }
      >
        <Button
          onClick={() => {
            setWantsFocus(true);
            edit({ keptKey: { kind: "new" }, key: "" });
          }}
        >
          {SERVER_COPY["edit.newKey"]}
        </Button>
        {remove}
      </SavedValue>
    );
  }
  if (form.key.trim().includes("\n")) {
    return (
      <LinesPasted
        label={SERVER_COPY["form.key"]}
        name={SERVER_COPY["form.key"]}
        value={form.key}
        error={faultText(faults.get("key"))}
        onAgain={() => {
          setWantsFocus(true);
          edit({ key: "" });
        }}
      />
    );
  }
  // A moved address says at once that the key is needed again, before any Save.
  const fault: Fault | undefined =
    faults.get("key") ??
    (form.keptKey.kind === "kept" && form.key === ""
      ? { key: "edit.host" }
      : undefined);
  return (
    <>
      <SecretField
        label={SERVER_COPY["form.key"]}
        value={form.key}
        error={faultText(fault)}
        help={
          <>
            {signIn?.state === "done" && (
              <div>
                <Say
                  k="form.signedIn"
                  fill={{
                    host: <Named text={signIn.host ?? ""} />,
                  }}
                />
              </div>
            )}
            {SERVER_COPY["form.keyHelp"]}
          </>
        }
        boxRef={box}
        onChange={(key) => {
          edit({ key });
        }}
      />
      {form.keptKey.kind !== "none" && <div className="field">{remove}</div>}
    </>
  );
}

function ServiceFields(props: PartProps & { opensMore: boolean }) {
  const { form, saved, faults, edit, opensMore } = props;
  const [isOpen, setIsOpen] = useState(opensMore);
  const hasFault = [...faults.keys()].some((field) =>
    field.startsWith("header"),
  );
  useEffect(() => {
    if (opensMore || hasFault) {
      setIsOpen(true);
    }
  }, [opensMore, hasFault]);
  const header = form.header.trim();
  const example = serverText(
    isSentAsBearer(header, form.key) ? "form.headerAs" : "form.headerPlain",
    { header },
  );
  const isKept = keepsKey(form, saved);
  return (
    <>
      <TextField
        label={SERVER_COPY["form.address"]}
        value={form.address}
        error={faultText(faults.get("address"))}
        help={<RestLine form={form} saved={saved} edit={edit} />}
        onChange={(address) => {
          edit({ address });
        }}
      />
      <div className="field">
        <Tick
          checked={form.hidesPath}
          onChange={() => {
            edit({ hidesPath: !form.hidesPath });
          }}
        >
          {SERVER_COPY["form.addressSecret"]}
        </Tick>
        <div className="help">{SERVER_COPY["form.addressHelp"]}</div>
      </div>
      <KeyField {...props} />
      <div className="field ts-options">
        <Fold
          line={SERVER_COPY["form.more"]}
          open={isOpen}
          onToggle={() => {
            setIsOpen(!isOpen);
          }}
          between={
            (!isKept || form.headers.length > 0) && (
              <div className="help">
                {!isKept && (
                  <Say
                    k="form.keySent"
                    fill={{
                      example: (
                        <code>
                          <Escaped text={example} oneLine />
                        </code>
                      ),
                    }}
                  />
                )}{" "}
                {form.headers.length > 0 &&
                  countText("form.headersSent", form.headers.length)}
              </div>
            )
          }
        >
          <TextField
            label={SERVER_COPY["form.header"]}
            value={form.header}
            error={faultText(faults.get("header"))}
            help={SERVER_COPY["form.headerHelp"]}
            onChange={(next) => {
              edit({ header: next });
            }}
          />
          <Values
            list="headers"
            rows={form.headers}
            isMoved={isMoved(form, saved)}
            faults={faults}
            onChange={(headers) => {
              edit({ headers });
            }}
          />
        </Fold>
      </div>
    </>
  );
}

const LINE: Partial<Record<SaveResult["kind"], ServerKey>> = {
  held: "save.held",
  moved: "save.moved",
  gone: "save.gone",
};

function ResultLine({
  result,
  onReload,
  onSeeChange,
}: {
  result: SaveResult;
  onReload: () => void;
  onSeeChange: () => void;
}) {
  const key = LINE[result.kind];
  const text =
    key === undefined
      ? result.kind === "line"
        ? result.text
        : null
      : SERVER_COPY[key];
  if (text === null) {
    return null;
  }
  return (
    <div className="field-error" role="alert">
      {text}{" "}
      {result.kind === "moved" && (
        <Button onClick={onReload}>{SERVER_COPY["save.reload"]}</Button>
      )}
      {result.kind === "held" && (
        <Button onClick={onSeeChange}>{SERVER_COPY["held.see"]}</Button>
      )}
    </div>
  );
}

// `title` goes to the page's head, `body` and `bar` to its parts; the page keeps the form while it shows a held change.
export function useServerForm({
  store,
  projectId,
  opened,
  isShown,
  onDone,
  onSeeChange,
}: {
  store: AppStore;
  projectId: string;
  opened: ToolServerView | null;
  isShown: boolean;
  onDone: (serverId: string | null) => void;
  onSeeChange: () => void;
}): { title: ReactNode; body: ReactNode; bar: ReactNode; leave: () => void } {
  const [saved, setSaved] = useState(opened);
  const [start, setStart] = useState<ServerForm>(() =>
    opened === null ? emptyForm() : formOfServer(opened),
  );
  const [form, setForm] = useState(start);
  const [filled, setFilled] = useState<Filled | null>(null);
  const [isChecked, setIsChecked] = useState(false);
  const [refused, setRefused] = useState<[string, Fault] | null>(null);
  const [mixed, setMixed] = useState<{ name: string; fault: Fault } | null>(
    null,
  );
  const [result, setResult] = useState<SaveResult | null>(null);
  const [isSaving, setIsSaving] = useState(false);
  const [leaving, setLeaving] = useState<(() => unknown) | null>(null);
  const [hasPaste, setHasPaste] = useState(false);
  const [isPicking, setIsPicking] = useState(false);
  const [round, setRound] = useState(0);
  const page = useRef<HTMLDivElement>(null);
  const isMounted = useRef(true);
  const isConnected = useAppState(store, (s) => s.connection === "connected");
  const newest = useAppState(store, (s) =>
    s.servers.lists[projectId]?.find(
      (server) => server.serverId === saved?.serverId,
    ),
  );
  const project = useAppState(store, () => folderOf(store, projectId));
  useEffect(() => {
    isMounted.current = true;
    return () => {
      isMounted.current = false;
    };
  }, []);

  const touched = isTouched(form, start);
  const isGone = result?.kind === "gone";
  const canLose = (touched || hasPaste) && !isGone;

  // Every way out of the page asks here first while something would be lost.
  const hold = useCallback(
    (go: () => unknown) => {
      // The question stands in the form's own bar, which a held change covers.
      store.showServerChange(false);
      setLeaving(() => go);
    },
    [store],
  );
  useEffect(() => {
    if (!canLose) {
      return undefined;
    }
    store.holdLeaving(hold);
    return () => {
      store.holdLeaving(null);
    };
  }, [store, hold, canLose]);

  const own = isChecked ? formFaults(form, saved) : NO_FAULTS;
  const faults = new Map(own);
  if (refused !== null && !faults.has(refused[0])) {
    faults.set(...refused);
  }
  if (
    mixed?.name === form.name &&
    !form.isNameConfirmed &&
    !faults.has("name")
  ) {
    faults.set("name", mixed.fault);
  }

  const edit = (patch: Partial<ServerForm>) => {
    setRefused(null);
    setResult((was) =>
      was?.kind === "gone" || was?.kind === "moved" ? was : null,
    );
    setForm((was) => ({
      ...was,
      ...patch,
      ...(patch.name !== undefined && patch.name !== was.name
        ? { isNameConfirmed: patch.name === saved?.name }
        : {}),
    }));
  };

  const focusFirstFault = () => {
    requestAnimationFrame(() => {
      page.current
        ?.querySelector<HTMLElement>('[aria-invalid="true"]')
        ?.focus();
    });
  };

  const save = async () => {
    setIsChecked(true);
    setRefused(null);
    setResult(null);
    if (formFaults(form, saved).size > 0) {
      focusFirstFault();
      return;
    }
    setIsSaving(true);
    const server = serverOfForm(form, saved);
    const came =
      saved === null
        ? await store.mcp.add(projectId, server)
        : await store.mcp.edit(projectId, saved, server);
    if (!isMounted.current) {
      return;
    }
    setIsSaving(false);
    if (came.kind === "saved") {
      store.holdLeaving(null);
      onDone(saved?.serverId ?? null);
      return;
    }
    if (came.kind === "field") {
      const next = withLost(came.refusal, form);
      const fault = refusedFault(came.refusal, next);
      setForm(next);
      if (fault[1].canConfirm === true) {
        setMixed({ name: form.name, fault: fault[1] });
      } else {
        setRefused(fault);
      }
      focusFirstFault();
    }
    setResult(came);
  };

  const canSave = isConnected && touched && !isSaving && !isGone;
  const latest = useRef({ canSave, save, isShown });
  latest.current = { canSave, save, isShown };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const now = latest.current;
      if (
        e.key.toLowerCase() === "s" &&
        e.ctrlKey &&
        !e.altKey &&
        !e.shiftKey &&
        !e.metaKey &&
        !e.repeat &&
        !e.isComposing &&
        now.isShown &&
        now.canSave &&
        !covered()
      ) {
        void now.save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const leave = () => {
    if (canLose) {
      setLeaving(() => () => {
        onDone(saved?.serverId ?? null);
      });
    } else {
      onDone(saved?.serverId ?? null);
    }
  };

  const reload = () => {
    if (newest === undefined) {
      setResult({ kind: "gone" });
      return;
    }
    const next = formOfServer(newest);
    setSaved(newest);
    setStart(next);
    setForm(next);
    setIsChecked(false);
    setResult(null);
    setMixed(null);
    setRound(round + 1);
  };

  const isEdit = saved !== null;
  const folder = saved?.projectFolder;
  const title = isEdit ? (
    <Say k="form.edit" fill={{ server: <Named text={saved.name} /> }} />
  ) : (
    SERVER_COPY["form.add"]
  );
  const props = {
    form,
    saved,
    faults,
    signIn: newest?.signIn ?? null,
    edit,
  };
  const nameFault = faults.get("name");
  const body = (
    <div ref={page} key={round}>
      {!isEdit && filled === null && (
        <PasteBox
          onHolds={setHasPaste}
          onPicks={setIsPicking}
          onFill={(server, came) => {
            setHasPaste(false);
            setForm(formOfBlock(server));
            setFilled(came);
            setIsChecked(false);
            setRefused(null);
            setResult(null);
            requestAnimationFrame(() => {
              page.current
                ?.querySelector<HTMLElement>('[data-focus="name"]')
                ?.focus();
            });
          }}
        />
      )}
      {!isPicking && (
        <>
          {!isEdit && (
            <section>
              <Choice
                label={SERVER_COPY["form.kind"]}
                options={[
                  { value: "program", label: SERVER_COPY["form.program"] },
                  { value: "service", label: SERVER_COPY["form.service"] },
                ]}
                value={form.kind}
                onPick={(kind) => {
                  edit({ kind });
                }}
              />
            </section>
          )}
          <Risk form={form} />
          {filled !== null && (
            <FilledNotice
              filled={filled}
              onAgain={() => {
                setFilled(null);
                requestAnimationFrame(() => {
                  page.current
                    ?.querySelector<HTMLElement>('[data-focus="paste"]')
                    ?.focus();
                });
              }}
            />
          )}
          <section>
            <TextField
              label={SERVER_COPY["form.name"]}
              value={form.name}
              focusKey="name"
              error={faultText(nameFault)}
              help={
                nameFault === undefined
                  ? SERVER_COPY["form.nameHelp"]
                  : undefined
              }
              onChange={(name) => {
                edit({ name });
              }}
            />
            {mixed?.name === form.name && (
              <div className="field">
                <Tick
                  checked={form.isNameConfirmed}
                  onChange={() => {
                    edit({ isNameConfirmed: !form.isNameConfirmed });
                  }}
                >
                  {SERVER_COPY["err.mixedYes"]}
                </Tick>
              </div>
            )}
            {form.kind === "program" ? (
              <ProgramFields {...props} />
            ) : (
              <ServiceFields
                {...props}
                opensMore={filled !== null && form.headers.length > 0}
              />
            )}
          </section>
          <section>
            <h2>{SERVER_COPY["form.where"]}</h2>
            <Tick
              checked={form.allProjects}
              onChange={() => {
                edit({ allProjects: !form.allProjects });
              }}
            >
              {SERVER_COPY["form.all"]}
            </Tick>
            <div className="help">
              <Say
                k="form.allHelp"
                fill={{
                  project: (
                    <Escaped
                      text={folder == null ? project : folderName(folder)}
                      oneLine
                    />
                  ),
                }}
              />
            </div>
          </section>
        </>
      )}
    </div>
  );

  const why = !isConnected
    ? SERVER_COPY["save.offline"]
    : isEdit && changesSetup(form, start)
      ? SERVER_COPY["edit.pauses"]
      : "";
  const bar = (
    <footer className="save-bar">
      <div className="save-bar-inner">
        {leaving !== null ? (
          <Confirm
            label={SERVER_COPY["leave.leave"]}
            text={SERVER_COPY["leave.text"]}
            confirm={SERVER_COPY["leave.leave"]}
            cancel={SERVER_COPY["leave.stay"]}
            disabled={false}
            onConfirm={() => {
              setLeaving(null);
              void store.leaveHeld(leaving);
            }}
            onClose={() => {
              setLeaving(null);
            }}
          />
        ) : (
          <>
            {result !== null && (
              <ResultLine
                result={result}
                onReload={reload}
                onSeeChange={onSeeChange}
              />
            )}
            {faults.size > 0 && (
              <FieldError text={countText("save.fix", faults.size)} />
            )}
            <div className="actions">
              <Button
                kind="primary"
                disabled={!canSave}
                onClick={() => {
                  void save();
                }}
              >
                {SERVER_COPY["save.save"]}
              </Button>
              <span className="help why" role="status">
                {why}
              </span>
              <Button
                kind="ghost"
                className="at-end flush-end"
                disabled={isSaving}
                onClick={leave}
              >
                {SERVER_COPY["save.cancel"]}
              </Button>
            </div>
          </>
        )}
      </div>
    </footer>
  );
  return { title, body, bar, leave };
}
