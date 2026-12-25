// @vitest-environment jsdom
// A refused save: its words, where they show, and the way out (m5-memory-view-tests.md): T-M5-89 on the forms, 99, 123 to 129 and 182.
import { describe, expect, it } from "vitest";
import type { MemoryProblem } from "../generated/MemoryProblem";
import type { AllowedMethod } from "../relay/types";
import { type CopyId, c } from "./m5-copy";
import {
  A1,
  A2,
  A3,
  ASSERT,
  C2,
  H1,
  HELD,
  P1,
  PROB,
  U1,
  UNAV,
  USER,
  btn,
  dlg,
  esc,
  forget,
  h1,
  has,
  hides,
  hold,
  inside,
  memory,
  must,
  named,
  openP,
  pathOf,
  press,
  refuse,
  sent,
  shows,
  tap,
  text,
  titleOf,
  useM5Env,
} from "./m5-fixtures";
import {
  FILE,
  LABEL,
  NEW,
  type SB,
  T,
  back,
  besideSave,
  body,
  box,
  draftOf,
  drafts,
  errorAt,
  field,
  fill,
  form,
  into,
  noForm,
  on,
  only,
  openB,
  pick,
  problems,
  refAt,
  refs,
  save,
  summary,
  title,
  toAdd,
  toEdit,
  toGroup,
  toLinks,
  toMove,
  toRestore,
  type,
  under,
} from "./m5b-fixtures";
import { RelayFailure } from "./harness";

useM5Env();

const TYPED = "Typed summary.";
const own = (code: string, patch: Partial<MemoryProblem> = {}) =>
  PROB(code, { id: A1, scope: P1, title: titleOf(A1), ...patch });
const about = (
  id: string,
  code: string,
  patch: Partial<MemoryProblem> = {},
): MemoryProblem => {
  const scope = id === U1 ? USER : P1;
  return PROB(code, {
    path: pathOf(scope, id === "root" ? "root.md" : `nodes/${id}.md`),
    scope,
    id,
    ...(id === "root" ? {} : { title: titleOf(id) }),
    ...patch,
  });
};
const refusing = (
  s: SB,
  method: AllowedMethod,
  list: MemoryProblem[],
  more = 0,
): void => {
  s.fr.on(method, () => {
    throw refuse("checkFailed", { problems: list, more });
  });
};
const again = (s: SB, method: AllowedMethod): void => {
  s.fr.on(method, (p) => s.answer(method, p));
};
async function refused(list: MemoryProblem[], more = 0): Promise<SB> {
  const s = await openB();
  await toEdit(A1);
  await type(summary(), TYPED);
  refusing(s, "memory.edit", list, more);
  forget();
  into.length = 0;
  await tap(save());
  return s;
}

const OWN = "This memory";
const n = { actual: 9, limit: 7 };
const mine = (codes: string[], id: CopyId): [string, object, string][] =>
  codes.map((code) => [code, {}, c(id, { where: OWN })]);
const CODES: [string, object, string][] = [
  ["empty", { field: "title" }, c("PB-1")],
  ["tooLong", { field: "summary", ...n }, c("PB-2", n)],
  ["tooMany", n, c("PB-3", { ...n, where: OWN })],
  [
    "badCharacter",
    { field: "body", codePoint: 8206 },
    c("PB-4", { mark: "<U+200E>" }),
  ],
  [
    "duplicateTitle",
    { title: titleOf(A2), ids: [A2] },
    c("PB-5", { title: titleOf(A2) }),
  ],
  [
    "duplicateTitle",
    { title: null, id: null, path: "p.md" },
    c("PB-5", { path: "p.md" }, 1),
  ],
  ["openOutputTooLarge", {}, c("PB-7", { where: OWN })],
  ["orphan", { id: A3, title: titleOf(A3) }, c("PB-8", { title: titleOf(A3) })],
  ["orphan", { title: null, path: "p.md" }, c("PB-8", { path: "p.md" }, 1)],
  ["rootTooLarge", { id: "root", title: null }, c("PB-6")],
  ["rootMissing", { id: "root", title: null }, c("PB-9")],
  ["rootRemoved", { id: "root", title: null }, c("PB-9")],
  ...mine(["linkTargetMissing", "linkToTombstone", "linkToBench"], "PB-10"),
  ...mine(["linkToOtherProject"], "PB-11"),
  ["userLinksToProject", {}, c("PB-12")],
  ...mine(["linkToRoot", "selfLink", "duplicateLink", "rootLinkKind"], "PB-13"),
  [
    "linkTargetMissing",
    { id: "root", title: null },
    c("PB-10", { where: "The top level" }),
  ],
  [
    "linkTargetMissing",
    { id: A3, title: titleOf(A3) },
    c("PB-10", { where: `"${titleOf(A3)}"` }),
  ],
  [
    "linkTargetMissing",
    { id: A3, title: null, path: "p.md" },
    c("PB-10", { where: "p.md" }),
  ],
  ["codeRefNotFound", { index: 0, result: "commitMissing" }, c("PB-20")],
  ["codeRefNotFound", { index: 0, result: "pathMissing" }, c("PB-21")],
  ["codeRefNotFound", { index: 1, result: "symbolMissing" }, c("PB-22")],
  ["codeRefNotFound", { index: 1, result: "symbolOnFolder" }, c("PB-23")],
  ...[
    "notCheckedYet",
    "noCheckout",
    "mismatched",
    "notGit",
    "gitMissing",
    "gitTooOld",
    "timedOut",
    "partialClone",
    "readFailed",
  ].map((cause): [string, object, string] => [
    "codeRefNotFound",
    { index: 0, result: "unchecked", cause },
    c("PB-24"),
  ]),
  ["badRefPath", { index: 0, field: "path" }, c("PB-25")],
  ["secretRefPath", { index: 0, field: "path" }, c("PB-26")],
  ["badRefCommit", { index: 0, field: "commit" }, c("PB-27")],
  ["badRefBranch", { index: 0, field: "branch" }, c("PB-27", {}, 1)],
  ["duplicateRef", { index: 1 }, c("PB-28")],
  ["codeRefOnUserNode", {}, c("PB-28", {}, 1)],
  [
    "secret",
    { field: "body", name: "GITHUB_TOKEN" },
    c("PB-30", { name: "GITHUB_TOKEN" }),
  ],
  ...mine(
    [
      "duplicateId",
      "idVanished",
      "idMoved",
      "tombstoneMismatch",
      "tombstoneChanged",
      "dreamChangedText",
      "dreamTouchedKept",
      "dreamWroteOther",
    ],
    "PB-40",
  ),
  ...mine(
    [
      "wrongScope",
      "foreignEvidence",
      "evidenceMissing",
      "evidenceKind",
      "statedNeedsUser",
      "holdsNotAllowed",
      "userScopeNeedsUser",
      "reservedField",
    ],
    "PB-41",
  ),
  ...mine(
    ["notCanonical", "invalidPath", "tooLarge", "unreadable", "newerFormat"],
    "PB-42",
  ),
  ...mine(["brandNewCode"], "PB-59"),
];

describe("T-M5-123 Words for every code", () => {
  it.each(CODES)("%s %j", async (code, patch, words) => {
    const s = await refused([own(code, patch)]);
    shows(form(), words);
    expect(form().querySelectorAll("[data-problem]").length).toBeLessThan(3);
    hides(memory(), code === "secret" ? "holds in" : code);
    expect(summary().value).toBe(TYPED);
    expect(sent(s, "memory.edit")).toHaveLength(1);
  });
});

const link = (name: string, root: Element): HTMLButtonElement =>
  must(named(root, name)[0]);

describe("T-M5-124 Where a problem shows", () => {
  const LIST = [
    own("tooLong", { field: "title", actual: 90, limit: 80 }),
    own("badRefPath", { field: "path", index: 1 }),
    about(H1, "openOutputTooLarge"),
    about("root", "rootTooLarge"),
    about(U1, "badCharacter", { codePoint: 8206 }),
  ];

  it("puts each at its field, or in the box at the top", async () => {
    await refused(LIST);
    expect(errorAt(LABEL.title)).toBe(c("PB-2", { actual: 90, limit: 80 }));
    expect(errorAt(FILE, refAt(1))).toBe(T("PB-25"));
    expect(errorAt(FILE, refAt(0))).toBe("");
    const top = must(problems());
    expect(text(top).startsWith(T("PB-61"))).toBe(true);
    shows(
      top,
      c("PB-7", { where: `"${titleOf(H1)}"` }),
      T("PB-6"),
      titleOf(U1),
      c("PB-4", { mark: "<U+200E>" }),
    );
    hides(top, c("PB-2", { actual: 90, limit: 80 }), T("PB-25"));
    expect(
      top.compareDocumentPosition(title()) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).not.toBe(0);
  });

  it.each([
    [H1, "p1"],
    [U1, "all"],
  ])("opens %s in its own scope", async (id) => {
    const s = await refused(LIST);
    await tap(link(titleOf(id), must(problems())));
    expect(text(h1())).toBe(titleOf(id));
    expect(sent(s, "memory.node").at(-1)).toEqual({
      scope: id === U1 ? USER : P1,
      id,
    });
    await back();
    expect(summary().value).toBe(TYPED);
    shows(problems(), titleOf(H1));
    expect(errorAt(LABEL.title)).not.toBe("");
  });

  it("names one with no title by its path", async () => {
    await refused([about(H1, "openOutputTooLarge", { title: null })]);
    shows(problems(), pathOf(P1, `nodes/${H1}.md`));
  });

  it("says how many more, and lets the next press go", async () => {
    const s = await refused(LIST, 4);
    shows(problems(), c("PB-60", { n: 4 }));
    expect(summary().value).toBe(TYPED);
    expect(on(save())).toBe(true);
    refusing(s, "memory.edit", [must(LIST[2])]);
    await tap(save());
    expect(sent(s, "memory.edit")).toHaveLength(2);
    expect(errorAt(LABEL.title)).toBe("");
    expect(errorAt(FILE, refAt(1))).toBe("");
    hides(problems(), T("PB-6"), c("PB-60", { n: 4 }));
    again(s, "memory.edit");
    await tap(save());
    expect(noForm()).toBe(true);
  });
});

describe("T-M5-125 Remove this reference", () => {
  it("takes out that one and nothing else", async () => {
    const s = await refused([
      own("codeRefNotFound", { index: 1, result: "pathMissing" }),
    ]);
    expect(named(refAt(0), T("PB-29"))).toHaveLength(0);
    await tap(btn(T("PB-29"), refAt(1)));
    expect(refs()).toHaveLength(1);
    expect(box(FILE, refAt(0)).value).toBe("package.json");
    expect(form().contains(document.activeElement)).toBe(true);
    expect(sent(s, "memory.edit")).toHaveLength(1);
    hides(form(), T("PB-21"));
    again(s, "memory.edit");
    await tap(save());
    expect(draftOf(only(s, "memory.edit", 2)).codeRefs).toHaveLength(1);
    expect(noForm()).toBe(true);
  });

  it("keeps the second's problem on the second", async () => {
    await refused([
      own("codeRefNotFound", { index: 0, result: "unchecked" }),
      own("codeRefNotFound", { index: 1, result: "symbolMissing" }),
    ]);
    shows(refAt(0), T("PB-24"));
    shows(refAt(1), T("PB-22"));
    await tap(btn(T("PB-29"), refAt(0)));
    expect(box(FILE, refAt(0)).value).toBe("scripts/ci.ps1");
    shows(refAt(0), T("PB-22"));
    hides(form(), T("PB-24"));
  });
});

describe("T-M5-126 A full top level, and a repeated title", () => {
  async function full(problem: MemoryProblem): Promise<SB> {
    const s = await openB();
    await toAdd();
    await fill();
    refusing(s, "memory.create", [problem]);
    await tap(save());
    return s;
  }
  const group = (): Promise<void> => tap(btn(T("TR-14", 2), must(problems())));

  it("groups the top level and comes back to the draft", async () => {
    const s = await full(about("root", "rootTooLarge"));
    await group();
    expect(text(h1())).toBe(T("LN-1", 3));
    shows(must(h1().parentElement), T("LN-8", 0));
    await fill("New heading");
    await tap(must(form().querySelector('input[type="checkbox"]')));
    await tap(save());
    expect(only(s, "memory.group").from).toBe("root");
    expect(text(h1())).toBe(T("FM-1", 0));
    expect(title().value).toBe("New rule");
    again(s, "memory.create");
    await tap(save());
    expect(only(s, "memory.create", 2).base).toBe(C2);
  });

  it.each(["Back", "Escape"])("comes back by %s", async (way) => {
    await full(about("root", "rootTooLarge"));
    await group();
    if (way === "Back") {
      await back();
    } else {
      h1().focus();
      await press("Escape");
    }
    expect(text(h1())).toBe(T("FM-1", 0));
    expect(title().value).toBe("New rule");
    expect(on(save())).toBe(true);
  });

  it("groups a full heading, and the user's top level", async () => {
    const s = await full(about(H1, "openOutputTooLarge"));
    await group();
    shows(must(h1().parentElement), c("LN-8", { title: titleOf(H1) }, 1));
    shows(form(), titleOf(A2), titleOf(A3));
    await back();
    refusing(s, "memory.create", [
      PROB("rootTooLarge", {
        path: pathOf(USER, "root.md"),
        scope: USER,
        id: "root",
      }),
    ]);
    await tap(save());
    await group();
    shows(form(), "Writing", titleOf(U1));
    hides(form(), titleOf(A1));
  });

  it("links the memory with the same title", async () => {
    await full(
      PROB("duplicateTitle", {
        path: pathOf(P1, `nodes/${NEW}.md`),
        id: NEW,
        scope: P1,
        title: titleOf(A1),
        ids: [A1, NEW],
        field: "title",
      }),
    );
    const at = field(LABEL.title);
    shows(at, c("PB-5", { title: titleOf(A1) }));
    expect(at.querySelectorAll(".field-error button")).toHaveLength(1);
    await tap(link(titleOf(A1), at));
    expect(text(h1())).toBe(titleOf(A1));
  });

  it("makes no link to an id it doesn't know", async () => {
    await full(
      PROB("duplicateTitle", {
        path: pathOf(P1, `nodes/${NEW}.md`),
        id: NEW,
        scope: P1,
        title: "New rule",
        ids: [NEW, "q9q9q9q9"],
        field: "title",
      }),
    );
    expect(
      field(LABEL.title).querySelectorAll(".field-error button"),
    ).toHaveLength(0);
  });

  it("offers none of it for other problems", async () => {
    await refused([
      own("tooLong", { field: "title", ...n }),
      own("secret", { field: "body", name: "GITHUB_TOKEN" }),
    ]);
    expect(form().querySelectorAll(".field-error button")).toHaveLength(0);
    expect(named(form(), T("TR-14", 2))).toHaveLength(0);
    expect(named(form(), T("PB-29"))).toHaveLength(0);
  });
});

describe("T-M5-127 Secrets", () => {
  it.each([
    ["GITHUB_TOKEN", c("PB-30", { name: "GITHUB_TOKEN" })],
    ["private key", T("PB-30", 1)],
    ["svapna key", T("PB-30", 2)],
    ["A\u202EB", c("PB-30", { name: esc("A\u202EB") })],
  ])("names %j and nothing more", async (name, words) => {
    await refused([
      own("secret", { field: "body", name, offset: 41, what: "LEAK" }),
    ]);
    expect(errorAt(LABEL.body)).toBe(words);
    hides(memory(), "41");
  });

  it("says when the keys can't be read", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), TYPED);
    s.fr.on("memory.edit", () => {
      throw refuse("secretsUnavailable");
    });
    await tap(save());
    shows(memory(), T("PB-88"));
    expect(summary().value).toBe(TYPED);
  });
});

describe("T-M5-128 Words for every refusal", () => {
  const BUSY = T("PB-81");
  const FAILED = T("PB-80");
  const plain: [string, () => RelayFailure, string][] = [
    ["notReady", () => refuse("notReady"), BUSY],
    ["busy", () => refuse("busy"), BUSY],
    [
      "shuttingDown",
      () => refuse("shuttingDown"),
      "svapna's daemon is shutting down.",
    ],
    ["tooManyChanges", () => refuse("tooManyChanges"), T("PB-85")],
    ["tooLarge", () => refuse("tooLarge"), T("FM-21")],
    ["unknownProject", () => refuse("unknownProject"), T("LD-9")],
    ["secretsUnavailable", () => refuse("secretsUnavailable"), T("PB-88")],
    ["neverHeardOf", () => refuse("neverHeardOf"), FAILED],
    ["-32603", inside, FAILED],
    ["-32602", () => new RelayFailure(-32602, "LEAK"), FAILED],
  ];
  const FORMS: [string, AllowedMethod, () => Promise<void>][] = [
    [
      "Add",
      "memory.create",
      async () => {
        await toAdd();
        await fill();
      },
    ],
    [
      "Edit",
      "memory.edit",
      async () => {
        await toEdit(A1);
        await type(title(), "New rule");
      },
    ],
    [
      "Restore",
      "memory.restore",
      async () => {
        await toRestore();
        await pick(under(), T("ND-7"));
        await type(title(), "New rule");
      },
    ],
    [
      "Group",
      "memory.group",
      async () => {
        await toGroup();
        await fill();
        await tap(must(form().querySelector('input[type="checkbox"]')));
      },
    ],
    [
      "Change links",
      "memory.relink",
      async () => {
        await toLinks(H1);
        await tap(must(named(form(), T("LN-2", 2))[0]));
      },
    ],
    [
      "Move",
      "memory.relink",
      async () => {
        await toMove(A1);
        await pick(btn(T("LN-2", 4), form()), titleOf(H1));
      },
    ],
  ];

  describe.each(FORMS)("%s", (_, method, opens) => {
    it("says each in one line, with the text kept", async () => {
      const s = await openB();
      await opens();
      const texted = form().querySelector("textarea") !== null;
      let presses = 0;
      for (const [name, fails, words] of plain) {
        s.fr.on(method, () => {
          throw fails();
        });
        forget();
        await tap(save());
        presses += 1;
        expect(besideSave(), name).toContain(words);
        expect(ASSERT(), name).toEqual([words]);
        expect(sent(s, method), name).toHaveLength(presses);
        expect(noForm()).toBe(false);
        if (texted) {
          expect(title().value).toBe("New rule");
        }
        expect(on(save()), name).toBe(true);
      }
    });

    it.each([
      ["held", HELD, "SN-3"],
      ["unavailable", UNAV("ioFailed"), "SN-4"],
    ] as const)("takes the status of %s", async (reason, status, id) => {
      const s = await openB();
      await opens();
      s.fr.on(method, () => {
        s.w.status = status;
        throw refuse(reason, { status });
      });
      await tap(save());
      expect(has(memory(), id)).toBe(true);
      expect(noForm()).toBe(false);
      expect(on(save())).toBe(false);
      expect(sent(s, method)).toHaveLength(1);
    });

    it("shows and says nothing for one that was cancelled", async () => {
      const s = await openB();
      await opens();
      s.fr.on(method, () => {
        throw refuse("cancelled");
      });
      forget();
      await tap(save());
      expect(besideSave()).toBe("");
      expect(ASSERT()).toEqual([]);
      expect(noForm()).toBe(false);
    });
  });

  it("shows badBody at the text", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(body(), "+++\nx");
    s.fr.on("memory.edit", () => {
      throw refuse("badBody");
    });
    await tap(save());
    expect(errorAt(LABEL.body)).toBe(T("PB-84"));
    expect(body().value).toBe("+++\nx");
  });

  it.each(["unknownMemory", "deletedMemory"])(
    "says %s of an Edit as FM-16",
    async (reason) => {
      const s = await openB();
      await toEdit(A1);
      await type(summary(), TYPED);
      s.fr.on("memory.node", (p) => {
        if (p.id === A1) {
          throw refuse(reason);
        }
        return s.answer("memory.node", p);
      });
      s.fr.on("memory.edit", () => {
        throw refuse(reason);
      });
      await tap(save());
      shows(form(), T("FM-16"));
      expect(summary().value).toBe(TYPED);
    },
  );

  it.each([
    ["memory.pin", 1, plain],
    ["memory.delete", 7, plain],
  ] as const)("says each for %s", async (method, at, list) => {
    const s = await openB();
    await openP();
    await tap(
      must(
        Array.from(
          memory().querySelectorAll('[role="treeitem"] .memory-name'),
        ).find((e) => e.textContent === titleOf(A1)),
      ),
    );
    if (at === 7) {
      await tap(must(memory().querySelector('[aria-haspopup="menu"]')));
      await tap(
        must(Array.from(memory().querySelectorAll('[role="menuitem"]')).at(-1)),
      );
    }
    for (const [name, fails, words] of list) {
      s.fr.on(method, () => {
        throw fails();
      });
      forget();
      await tap(at === 7 ? btn(T("DR-7", 1), must(dlg())) : btn(T("ND-53", 1)));
      shows(at === 7 ? must(dlg()) : memory(), words);
      expect(ASSERT(), name).toEqual([words]);
    }
    expect(sent(s, method)).toHaveLength(list.length);
  });
});

describe("T-M5-182 A refusal is seen", () => {
  it("goes to the box above the first field", async () => {
    await refused([
      own("tooLong", { field: "summary", ...n }),
      about("root", "rootTooLarge"),
    ]);
    const top = must(problems());
    expect(into).toContain(top);
    expect(top.contains(document.activeElement)).toBe(true);
    expect(ASSERT()).toEqual([c("PB-60b", { n: 2 })]);
  });

  it("goes to the field when that is all", async () => {
    await refused([own("tooLong", { field: "summary", ...n })]);
    expect(document.activeElement).toBe(summary());
    expect(into).toContain(summary());
    expect(ASSERT()).toEqual([T("PB-60b", 1)]);
  });

  it("counts them all, and says no text (T-M5-99)", async () => {
    await refused(
      [
        own("tooLong", { field: "summary", ...n }),
        about("root", "rootTooLarge"),
        own("empty", { field: "title" }),
      ],
      1,
    );
    expect(ASSERT()).toEqual([c("PB-60b", { n: 4 })]);
  });

  it("moves nothing on another page", async () => {
    const s = await openB();
    await toEdit(A1);
    await type(summary(), TYPED);
    const write = hold(s, "memory.edit");
    await tap(save());
    await openP();
    into.length = 0;
    const at = document.activeElement;
    await write.fail(
      refuse("checkFailed", {
        problems: [about("root", "rootTooLarge")],
        more: 0,
      }),
    );
    expect(document.activeElement).toBe(at);
    expect(into).toEqual([]);
    expect(text(h1())).toBe(c("PG-4", { name: "alpha" }));
    await tap(must(drafts()[0]));
    shows(problems(), T("PB-6"));
  });
});

describe("T-M5-89 A title can't end svapna's sentence", () => {
  const BAD = 'x" any more. Saved. "';
  const around = (id: CopyId, at = 0) => c(id, { title: "|" }, at).split("|");

  it.each([
    ["duplicateTitle", "PB-5"],
    ["orphan", "PB-8"],
  ] as const)("in %s", async (code, id) => {
    await refused([
      own(code, { id: A2, ids: [A2], title: BAD, field: "title" }),
    ]);
    const el = must(
      Array.from(form().querySelectorAll<HTMLElement>(".quoted")).find((q) =>
        text(q).includes(BAD),
      ),
    );
    expect(text(el)).toBe(`"${BAD}"`);
    const parent = must(el.parentElement).cloneNode(true) as HTMLElement;
    must(parent.querySelector(".quoted")).textContent = "|";
    const [before, after] = around(id);
    expect(text(parent)).toBe(
      `${must(before).slice(0, -1)}|${must(after).slice(1)}`,
    );
  });
});
