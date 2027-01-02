// UI-4 step 2 (AC): the planted accessibility pages; each is GOOD with the one change its name says.
const SKIP = { capture: true };

export function access({ $, add, later, log, again }) {
  const make = (tag, props = {}, ...children) => {
    const el = Object.assign(document.createElement(tag), props);
    el.append(...children);
    return el;
  };
  const attrs = (el, all) => {
    for (const [name, value] of Object.entries(all)) {
      el.setAttribute(name, value);
    }
    return el;
  };
  const button = (text, className = "") =>
    make("button", { type: "button", textContent: text, className });
  // Planted parts go first in the chat's list.
  const spot = (...parts) => {
    const box = make("div", { className: "spot" }, ...parts);
    $(".rows-inner").prepend(box);
    return box;
  };
  const three = () => {
    const all = ["One", "Two", "Three"].map((t) => button(t));
    spot(...all);
    return all;
  };
  const onTab = (el, act) =>
    el.addEventListener("keydown", (e) => {
      if (e.key === "Tab" && !e.shiftKey) {
        e.preventDefault();
        act?.();
      }
    });
  const goes = (from, to) => onTab(from, () => to.focus());
  const line = (text, style, to) =>
    (to ?? spot()).appendChild(
      attrs(make("p", { textContent: text }), { class: style }),
    );
  const row = (name, checked, more = {}) =>
    make(
      "label",
      {},
      Object.assign(make("input", { type: "radio" }), {
        name,
        checked,
        ...more,
      }),
      name + (checked ? " yes" : " no"),
    );
  const typed = (field, tabindex = -1) => {
    const rows = ["Oak", "Elm", "Ash"].map((name) =>
      attrs(make("div", { textContent: name }), { role: "option", tabindex }),
    );
    const list = { id: "trees", role: "listbox", "aria-label": "Trees" };
    spot(
      attrs(make("textarea"), {
        "aria-label": "Tree",
        "aria-autocomplete": "list",
        "aria-controls": "trees",
        ...field,
      }),
      attrs(make("div", {}, ...rows), list),
    );
  };
  const moved = (...stops) => {
    const lines = ["Oak", "Elm", "Ash"].map((name, i) =>
      attrs(make("div", { textContent: name }), {
        role: "button",
        tabindex: stops[i],
      }),
    );
    spot(
      attrs(make("div", { className: "moved" }, ...lines), {
        "data-one-stop": "",
      }),
    );
  };
  const tree = (stops) => {
    const rows = ["Oak", "Elm", "Ash"].map((name, i) =>
      attrs(make("li", {}, make("span", { textContent: name })), {
        role: "treeitem",
        tabindex: stops.includes(i) ? 0 : -1,
      }),
    );
    spot(
      attrs(make("ul", {}, ...rows), { role: "tree", "aria-label": "Trees" }),
    );
    return rows;
  };
  const dialog = (names, props = {}) => {
    const el = attrs(make("dialog", {}, ...names.map((n) => button(n))), {
      "aria-label": names.join(" "),
      ...props,
    });
    document.body.append(el);
    // As in the app, a closed dialog leaves the page; its focus has gone back by then.
    el.addEventListener("close", () => el.remove());
    return el;
  };
  const TOP = { role: "dialog" };
  // Opened from a button of the page, which has the focus before.
  const opened = (names, props = TOP) => {
    const [opener] = three();
    opener.focus();
    const el = dialog(names, props);
    el.showModal();
    return { el, opener };
  };
  const cover = (el, share) => {
    const r = el.getBoundingClientRect();
    const sheet = add("div", { className: "bar" });
    sheet.style.cssText = `position:fixed;z-index:3;left:${r.left - 5}px;width:${r.width + 10}px;top:${r.bottom - r.height * share}px;height:${r.height * share + 5}px`;
  };
  const many = (count, plant = {}) => {
    const all = Array.from({ length: count }, (_, i) =>
      button(`Row ${i + 1}`, plant[i + 1] ?? ""),
    );
    spot(...all).classList.add("many");
    return all;
  };

  const start = {
    faint: () => line("Faint words", "faint"),
    "faint-just": () => line("Faint words", "faint-just"),
    "faint-half": () => line("Faint words", "faint-half"),
    "faint-far": () => line("Faint words", "faint", $(".rows-inner")),
    "faint-in-dialog": () => {
      line("Faint words", "faint", opened(["OK"]).el);
    },
    "faint-dark": () => line("Faint words", "faint-dark"),
    "faint-light": () => line("Faint words", "faint-light"),
    "large-enough": () => line("Large words", "large"),
    "large-too-small": () => line("Small words", "large small"),
    "faint-look": () => line("Faint words", ""),

    "name-none": () => spot(button("")),
    "name-icon": () => {
      const b = button("");
      b.append(
        attrs(make("span", { textContent: "x" }), { "aria-hidden": true }),
      );
      spot(b);
    },
    "name-field": () => spot(make("input", { type: "text" })),
    "name-choice": () =>
      spot(make("select", {}, make("option", { textContent: "a" }))),
    "name-tick": () => spot(make("input", { type: "checkbox" })),
    "name-link": () => {
      const icon = make("span", { textContent: "x" });
      spot(make("a", { href: "#" }, attrs(icon, { "aria-hidden": true })));
    },
    "name-picture": () => spot(make("img", { src: "/preview/dot.svg" })),
    "name-label": () => {
      const b = attrs(button(""), { "aria-label": "Close" });
      b.append(
        attrs(make("span", { textContent: "x" }), { "aria-hidden": true }),
      );
      spot(b);
    },
    "name-other": () =>
      spot(attrs(button("Close the window"), { "aria-label": "Open it" })),
    "name-other-row": () => {
      attrs(tree([0])[1], { "aria-label": "Something else" });
    },

    "role-none": () => spot(attrs(make("div"), { role: "buton" })),
    "state-none": () => spot(attrs(button("A"), { "aria-chekced": "true" })),
    "state-wrong": () => spot(attrs(button("A"), { "aria-pressed": "maybe" })),
    "state-missing": () =>
      spot(
        attrs(make("div", { textContent: "A" }), {
          role: "checkbox",
          tabindex: 0,
        }),
      ),
    "role-alone": () =>
      spot(attrs(make("div", { textContent: "A" }), { role: "listitem" })),
    "hidden-button": () => {
      attrs(spot(button("A")), { "aria-hidden": true });
    },

    "advice-heading": () =>
      spot(make("h1", { textContent: "A" }), make("h4", { textContent: "B" })),
    "advice-tiny": () => spot(button("a", "tiny"), button("b", "tiny")),
    "advice-disabled": () => {
      spot(Object.assign(button("Off", "faint"), { disabled: true }));
    },
    "advice-hidden": () => {
      line("Faint words", "faint").style.display = "none";
    },
    unsure: () => line("Words over a picture", "pictured"),
    "unsure-and-none": () => {
      line("Words over a picture", "pictured");
      spot(button(""));
    },
    "no-axe": () => {
      Object.defineProperty(window, "axe", { value: {}, writable: false });
    },
    "logs-focus": () => {
      document.addEventListener("focusin", () => {
        log(window.axe ? "focus moved in a look" : "focus moved in a walk");
      });
    },
    // Logs only in the loads of the looks, which hold axe-core.
    "logs-looks": () => {
      document.addEventListener("focusin", () => {
        if (window.axe) {
          log("focus moved in a look");
        }
      });
    },

    "all-kinds": () => {
      const box = spot(
        make("a", { href: "#", textContent: "A link", className: "skip" }),
        make("a", { href: "#", textContent: "Another link" }),
        make("label", {}, make("input", { type: "checkbox" }), "Tick"),
        make(
          "label",
          {},
          "Choice ",
          make("select", {}, make("option", { textContent: "a" })),
        ),
        make(
          "details",
          {},
          make("summary", { textContent: "More" }),
          button("Folded"),
        ),
        make("div", { className: "hover-only" }, button("Copy")),
        Object.assign(button("Off"), { disabled: true }),
        Object.assign(make("fieldset", {}, button("Off too")), {
          disabled: true,
        }),
        Object.assign(make("div", {}, button("Inert")), { inert: true }),
        Object.assign(make("div", {}, button("Gone")), { hidden: true }),
        make("h2", { textContent: "Heading", tabIndex: -1 }),
      );
      const unseen = button("Unseen");
      unseen.style.visibility = "hidden";
      box.append(unseen);
    },

    "order-swapped": () => {
      const [a, b, c] = three();
      goes(a, c);
      goes(c, b);
      goes(b, $("pre"));
    },
    "order-middle": () => {
      const [, b] = three();
      let first = true;
      document.addEventListener(
        "keydown",
        (e) => {
          if (e.key === "Tab" && first) {
            e.preventDefault();
            b.focus();
          }
          first = false;
        },
        SKIP,
      );
    },
    "order-wraps-late": () => goes($(".send"), three()[1]),
    "order-skips": () => {
      const [a, , c] = three();
      goes(a, c);
    },
    "order-back-once": () => {
      const [a, , c] = three();
      let done = false;
      c.addEventListener("keydown", (e) => {
        if (e.key === "Tab" && !done) {
          done = true;
          e.preventDefault();
          a.focus();
        }
      });
    },
    "order-no-focus": () => {
      spot(attrs(make("div", { textContent: "Press" }), { role: "button" }));
    },
    "moved-one": () => moved(0, -1, -1),
    "moved-none": () => moved(-1, -1, -1),
    "moved-two": () => moved(0, 0, -1),
    "order-nothing": () => {
      const [a] = three();
      onTab(a, () => a.blur());
    },
    "scroll-box-off": () => {
      attrs($("pre"), { tabindex: -1 });
    },
    "scroll-box-skipped": () => {
      const [, , c] = three();
      goes(c, $(".rows-inner > button"));
    },

    "trap-field": () => onTab($("textarea")),
    "trap-two": () => {
      const [a, b] = three();
      goes(a, b);
      goes(b, a);
    },
    "trap-last": () => onTab($(".send")),
    "trap-nothing-after": () => {
      onTab($(".send"), () => {
        $(".send").blur();
        document.addEventListener(
          "keydown",
          (e) => e.key === "Tab" && e.preventDefault(),
          SKIP,
        );
      });
    },
    "heals-trap": () => again || onTab($("textarea")),
    "mode-key": () => {
      $("textarea").addEventListener("keydown", (e) => {
        if (e.key === "Tab" && e.shiftKey) {
          e.preventDefault();
          log("the mode changed");
        }
      });
    },

    "group-picked": () =>
      spot(row("size", false), row("size", true), row("size", false)),
    "group-none": () => spot(row("size", false), row("size", false)),
    "group-two": () =>
      spot(
        row("size", true),
        row("size", false),
        row("shape", false),
        row("shape", true),
      ),
    "group-disabled": () =>
      spot(
        row("size", false, { disabled: true }),
        row("size", false),
        row("size", false),
      ),
    "group-skipped": () => {
      const [a, b] = [button("Before"), button("After")];
      spot(a, row("size", true), row("size", false), b);
      goes(a, b);
    },
    "tree-one": () => tree([1]),
    "tree-all": () => tree([0, 1, 2]),
    "tree-no-row": () => tree([]),
    "list-typed": () => typed({}),
    "list-typed-alone": () => typed({ "aria-controls": "elsewhere" }),
    "list-typed-undeclared": () => typed({ "aria-autocomplete": "none" }),
    "list-typed-off": () => typed({ disabled: "" }),
    "list-typed-all": () => typed({}, 0),

    "view-off": () => {
      three()[1].className = "off-below";
    },
    "view-cut": () => {
      const b = button("Cut");
      b.style.marginLeft = "120px";
      spot(make("div", { className: "cutting" }, b));
    },
    "view-under": () => cover(three()[1], 1),
    "view-half": () => cover(three()[1], 0.45),
    "view-clear": () => {
      three()[1].style.opacity = 0;
    },

    "ring-none": () => three()[1].classList.add("no-ring"),
    "ring-clear": () => three()[1].classList.add("clear-ring"),
    "ring-same": () => three()[1].classList.add("same-ring"),
    "ring-cut": () => {
      spot(make("div", { className: "hugging left" }, button("Cut")));
    },
    "ring-hugged": () => {
      spot(make("div", { className: "hugging" }, button("Hugged")));
    },
    "ring-edge": () => {
      add("button", {
        type: "button",
        textContent: "Edge",
        className: "at-edge",
      });
    },
    "ring-tall": () => {
      spot(make("div", { className: "low-box" }, button("Tall")));
    },
    "ring-outer": () => {
      const inner = make("div", { className: "wide-box" }, button("Outer"));
      spot(make("div", { className: "outer-box" }, inner));
    },
    "ring-dark": () => three()[1].classList.add("no-ring-dark"),
    "ring-always": () => three()[1].classList.add("always-ringed"),
    "ring-around-always": () => {
      spot(
        make("div", { className: "ringed-box" }, button("Inside", "no-ring")),
      );
    },
    "ring-inside": () => three()[1].classList.add("inner-ring"),
    "ring-row": () => {
      tree([1])[1].classList.add("row-ring");
    },
    "ring-box": () => {
      spot(make("div", { className: "edge-box" }, button("Boxed", "no-ring")));
    },
    "ring-box-still": () => {
      spot(
        make(
          "div",
          { className: "edge-box still" },
          button("Boxed", "no-ring"),
        ),
      );
    },

    "dialog-three": () => opened(["OK", "Later", "Cancel"]),
    "dialog-one": () => opened(["OK"]),
    "dialog-two": () => {
      opened(["Under"], {});
      const top = dialog(["OK", "Cancel"], TOP);
      top.showModal();
      // Edge's own Esc closes both, since no click opened them.
      top.addEventListener("keydown", (e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          top.close();
        }
      });
    },
    "dialog-leaks": () => {
      const el = add("div", { className: "dialog" });
      attrs(el, { role: "dialog", "aria-label": "Leaks" }).append(button("OK"));
      el.firstChild.focus();
      $(".composer").after(button("Behind"));
    },
    "dialog-skips": () => {
      const { el } = opened(["OK", "Later", "Cancel"]);
      goes(el.children[0], el.children[2]);
    },
    "esc-dead": () => {
      opened(["OK"]).el.addEventListener("cancel", (e) => e.preventDefault());
    },
    "esc-lost": () => {
      opened(["OK"]).el.addEventListener("close", () =>
        document.activeElement.blur(),
      );
    },
    "esc-off": () => {
      const { el, opener } = opened(["OK"]);
      el.addEventListener("close", () => {
        opener.className = "off-below";
      });
    },
    "esc-both": () => {
      const { el } = opened(["Under"], {});
      const top = dialog(["OK"], TOP);
      top.showModal();
      top.addEventListener("close", () => el.close());
    },
    "esc-box": () => {
      const { el, opener } = opened(["OK"]);
      el.addEventListener("close", () => {
        opener.remove();
        $("textarea").focus();
      });
    },
    "esc-heading": () => {
      const { el, opener } = opened(["OK"]);
      const h = make("h1", { textContent: "Page", tabIndex: -1 });
      $(".spot").prepend(h);
      el.addEventListener("close", () => {
        opener.remove();
        h.focus();
      });
    },
    "stays-open": () => opened(["OK", "Log"], { ...TOP, closedby: "none" }),
    "stays-closes": () => {
      const { el } = opened(["OK"], { ...TOP, closedby: "none" });
      addEventListener("keydown", (e) => e.key === "Escape" && el.close());
    },
    "stays-loses": () => {
      opened(["OK"], { ...TOP, closedby: "none" });
      addEventListener(
        "keydown",
        (e) => e.key === "Escape" && document.activeElement.blur(),
      );
    },

    "index-third": () => attrs(three()[2], { tabindex: 3 }),
    "index-first": () => {
      const first = $(".sidebar button") ?? $(".show-side");
      attrs(first, { tabindex: 1 });
    },

    "long-list": () => virtual(),
    "long-list-skips": () => virtual(5),
    grows: () => {
      const box = spot(button("New"));
      box.addEventListener("focusin", (e) => {
        if (e.target === box.lastChild) {
          box.append(button("New"));
        }
      });
    },
    vanishes: () => {
      const [, b] = three();
      b.addEventListener("focus", () => b.remove());
    },
    "stops-150": () => many(150 - 5),
    "stops-151": () => many(151 - 5),
    "one-stop-200": () => {
      for (const b of many(200).slice(1)) {
        b.tabIndex = -1;
      }
    },
    ...Object.fromEntries(
      ["no-ring", "same-ring", "see-through"].flatMap((fault) =>
        [60, 100].map((n) => [
          `row-${n}-${fault}`,
          () => many(200, { [n]: fault }),
        ]),
      ),
    ),
    "stops-first": () => {
      many(200);
      ($(".sidebar button") ?? $(".show-side")).classList.add("no-ring");
    },

    "many-faults": () => {
      log("planted among others");
      const all = three();
      all[1].classList.add("no-ring");
      all[2].after(button(""));
      line("Faint words", "faint");
    },
  };

  // Rows drawn only near the view, each with a button; `skipped` is one that Tab jumps over.
  function virtual(skipped) {
    const HIGH = 40;
    const ROWS = 120;
    const list = spot();
    list.className = "drawn-late";
    list.style.height = `${ROWS * HIGH}px`;
    const drawn = new Map();
    const draw = () => {
      const at = Math.floor($(".rows").scrollTop / HIGH);
      const last = at + Math.ceil($(".rows").clientHeight / HIGH) + 2;
      for (let i = 0; i < ROWS; i++) {
        const near = i >= at - 3 && i <= last;
        const has = drawn.get(i);
        if (near && !has) {
          const b = button(`Row ${i}`);
          b.style.top = `${i * HIGH + 8}px`;
          const next = [...drawn.keys()]
            .filter((k) => k > i)
            .sort((x, y) => x - y)[0];
          list.insertBefore(b, drawn.get(next) ?? null);
          drawn.set(i, b);
          b.addEventListener("focus", () => {
            window.focused = (window.focused ?? 0) + 1;
          });
          if (i === skipped - 1) {
            onTab(b, () => drawn.get(i + 2).focus());
          }
        } else if (!near && has && has !== document.activeElement) {
          has.remove();
          drawn.delete(i);
        }
      }
    };
    draw();
    $(".rows").addEventListener("scroll", draw);
    addEventListener("resize", draw);
  }

  const laid = {
    "faint-look": (look, want) => {
      $(".spot p")?.classList.toggle("faint", look === want);
    },
    "trap-look": (look, want) => {
      window.trapped = look === want;
    },
    "ring-look": (look, want) => {
      $(".send").classList.toggle("no-ring", look === want);
    },
  };
  start["trap-look"] = () => {
    $("textarea").addEventListener("keydown", (e) => {
      if (e.key === "Tab" && window.trapped) {
        e.preventDefault();
      }
    });
  };
  return { start, laid };
}

// The narrow layout's sidebar, which slides over the page; `fault` names what is wrong with it.
export function slideOver({ $, add, fault }) {
  const close = () => {
    $(".sidebar.over").remove();
    $(".main").inert = false;
    $(".statusbar").inert = false;
    if (fault === "side-lost") {
      document.activeElement.blur();
    } else {
      $(fault === "side-other" ? ".send" : ".show-side").focus();
    }
  };
  if (fault === "side-none") {
    $(".show-side").remove();
    return;
  }
  if (fault === "side-status") {
    add(
      "button",
      { type: "button", textContent: "Details", className: "inner-ring" },
      $(".statusbar"),
    );
  }
  $(".show-side").addEventListener("click", () => {
    if (fault === "side-shut") {
      return;
    }
    const side = add("div", { className: "sidebar over" }, $(".app"));
    $(".app").prepend(side);
    for (const name of ["New chat", "Close"]) {
      add("button", { type: "button", textContent: name }, side);
    }
    side.lastChild.addEventListener("click", close);
    $(".main").inert = fault !== "side-leaks";
    $(".statusbar").inert = fault !== "side-status";
    side.firstChild.focus();
  });
  addEventListener("keydown", (e) => {
    if (e.key === "Escape" && $(".sidebar.over") && fault !== "side-esc-dead") {
      close();
    }
  });
}
