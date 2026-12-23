import os
here=os.path.dirname(os.path.abspath(__file__))
p='scripts/tests/ui-shots.mjs'
s=open(p,encoding='utf-8').read()
new=open(os.path.join(here,'shots4.js'),encoding='utf-8').read()
def r(a,b,c=1):
    global s
    assert s.count(a)==c,(a,s.count(a)); s=s.replace(a,b)
r("const SHOTS = [",new+"const SHOTS = [")
r('''    reducedMotion: "reduce",
    steps: whatMoves(true),
  },
];''','''    reducedMotion: "reduce",
    steps: whatMoves(true),
  },
  ...Object.entries({
    "123-narrow-limit": ["table", narrowLimit],
    "124-starts-hidden": ["table", startsHidden],
    "125-lies-over": ["table", liesOver],
    "126-sidebar-keys": ["table", sidebarKeys],
    "127-dialogs-over": ["table", dialogsOver],
    "128-resize-live": ["running", resizeWhileLive],
    "129-layer-light": ["table", layerLooks(false)],
    "129-layer-dark": ["table", layerLooks(false), { scheme: "dark" }],
    "129-layer-forced": [
      "table",
      layerLooks(true),
      { forcedColors: "active" },
    ],
    "131-worst-pile": ["waiting-two", worstPile],
    "132-gives-way": ["setup", givesWay],
    "133-peeks": ["table", peeks],
    "134-one-area": ["waiting-two", oneArea],
    "135-low-pages": ["settings", lowPages],
    "136-status-line": ["status-long", statusLine],
    "137-dialogs-fit": ["delete", dialogsFit],
    "138-cards-fit": ["setup", cardsFit],
    "139-small-menus": ["table", smallMenus, { rootFont: "28px" }],
    "140-tall-opens-100": ["running", tallOpens(14)],
    "140-tall-opens-200": ["running", tallOpens(28)],
    "141-tall-pinned": ["ask-tall", tallPinned],
    "142-four-lines": ["ask-tall", fourLines],
    "143-tall-while": ["ask-tall", tallWhile],
    "144-long-content-small": [
      "long-content",
      longContent,
      { rootFont: "28px" },
    ],
    "144-long-content-large": [
      "long-content",
      longContent,
      { w: 2560, h: 1440 },
    ],
    "146-slide": ["table", slideMoves(false)],
    "146-slide-reduced": [
      "table",
      slideMoves(true),
      { reducedMotion: "reduce" },
    ],
  }).map(([name, [s, steps, more]]) => ({
    name,
    s,
    w: 720,
    h: 480,
    steps,
    ...more,
  })),
  ...["light", "dark", "forced"].flatMap((look) =>
    [
      [1440, 900, 14],
      [1440, 900, 28],
      [720, 480, 14],
    ].map(([w, h, px]) => ({
      name: `145-dot-${look}-${w}-${px}`,
      s: "table",
      w,
      h,
      rootFont: `${px}px`,
      scheme: look === "dark" ? "dark" : "light",
      forcedColors: look === "forced" ? "active" : "none",
      steps: dotLooks(look === "forced"),
    })),
  ),
  ...SIZES.flatMap(([w, h, px]) =>
    [0, 1, 2, 3].map((part) => ({
      name: `130-pass-mark-${w}x${h}-${px}-${part}`,
      s: "table",
      w,
      h,
      rootFont: `${px}px`,
      steps: passMark(PASS_MARK.filter((_, i) => i % 4 === part)),
    })),
  ),
  ...[0, 1, 2, 3].map((part) => ({
    name: `130-pass-mark-dark-${part}`,
    s: "table",
    w: 720,
    h: 480,
    rootFont: "28px",
    scheme: "dark",
    steps: passMark(PASS_MARK.filter((_, i) => i % 4 === part)),
  })),
];''')
r('''    await page.addInitScript(() => {
      window.tokenColour''','''    await page.addInitScript(installSeen);
    await page.addInitScript(() => {
      window.tokenColour''')
open(p,'w',encoding='utf-8',newline='\n').write(s)
