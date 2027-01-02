// The chats of the `pictures-` states: pictures in the message box and in the chat (b8 WI).
import type { ChatEvent } from "../src/generated/ChatEvent";
import type { ChatPicture } from "../src/generated/ChatPicture";
import type { ChatPictureResult } from "../src/generated/ChatPictureResult";
import type { JobModel } from "../src/generated/JobModel";
import type { JobModels } from "../src/generated/JobModels";
import type { QueuedMessage } from "../src/generated/QueuedMessage";
import type { DraftPicture } from "../src/model/draft";
import type { AppStore } from "../src/model/store";

export const isPictures = (scenario: string): boolean =>
  scenario.startsWith("pictures");

function drawn(width: number, height: number, hue: number): string {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext("2d");
  if (pen !== null) {
    const unit = Math.max(2, Math.min(width, height) / 12);
    pen.fillStyle = "#ffffff";
    pen.fillRect(0, 0, width, height);
    pen.fillStyle = `hsl(${String(hue)} 50% 25%)`;
    pen.fillRect(0, 0, width, unit * 1.5);
    pen.fillStyle = "#555555";
    pen.font = `${String(unit)}px sans-serif`;
    pen.fillText("Your order", unit, unit * 4);
    pen.fillStyle = `hsl(${String(hue + 160)} 55% 50%)`;
    pen.fillRect(width / 3, height / 2, width / 3, unit * 1.5);
  }
  return canvas.toDataURL("image/png").split(",")[1] ?? "";
}

function picture(number: number, width: number, height: number): ChatPicture {
  return {
    id: `p${String(number)}`,
    number,
    type: "image/png",
    width,
    height,
    bytes: 1000,
    sha256: String(number).padStart(64, "0"),
  };
}

const said = (text: string, pictures: ChatPicture[]): ChatEvent => ({
  type: "userMessage",
  messageId: `u${String(pictures[0]?.number)}`,
  spans: [{ text, origin: "typed" }],
  pictures,
});

const SENT = [picture(1, 1920, 1080)];
const MANY = [
  picture(1, 2576, 1449),
  picture(2, 390, 844),
  picture(3, 2400, 40),
  picture(4, 12, 12),
  picture(5, 800, 600),
];
const GONE = [
  picture(6, 800, 600),
  picture(7, 800, 600),
  picture(8, 800, 600),
  picture(9, 800, 600),
];
const ADDED: readonly (readonly [number, number])[] = [
  [390, 844],
  [1920, 1080],
  [2400, 40],
  [800, 600],
  [12, 12],
];

export function pictureEvents(scenario: string): ChatEvent[] {
  const chat: ChatEvent[] =
    scenario === "pictures-kinds"
      ? [
          said("Five of them, of every shape.", MANY),
          said("Some of these are gone.", GONE),
          { type: "pictureDeleted", id: "p6", number: 6 },
          { type: "pictureDeleted", id: "p7", number: 7 },
        ]
      : [said("The button covers the text here. Fix it.", SENT)];
  return [
    ...chat,
    { type: "taskState", taskId: "t1", state: "running" },
    { type: "messageStarted", messageId: "m1", role: "model" },
    {
      type: "textDelta",
      messageId: "m1",
      partIndex: 0,
      text: "The button was placed by fixed pixels, so it slid over the second line on narrow pages. It now stands below the text.",
    },
    ...(scenario === "pictures-worst"
      ? []
      : ([
          { type: "messageEnded", messageId: "m1", finishReason: "STOP" },
        ] as const)),
  ];
}

const JOB: JobModel = {
  picked: null,
  onGemini: "gemini-helium",
  onClaude: "gemini-helium",
  offered: ["gemini-helium"],
};
// With these the message box names its model.
export const PICTURE_JOBS: JobModels = {
  autoChecks: JOB,
  endCheck: JOB,
  dreams: JOB,
  keys: ["gemini"],
};

export const HELD_PICTURES = ["p7"];

// A check can name a picture of any shape in an event: "shape-1920-1080-7" is number 7.
function shaped(id: string): ChatPicture | undefined {
  const found = /^shape-(\d+)-(\d+)-(\d+)$/.exec(id);
  if (found === null) {
    return undefined;
  }
  const [width = 1, height = 1, number = 1] = found.slice(1).map(Number);
  return { ...picture(number, width, height), id };
}

const refused = (reason: string): Error =>
  Object.assign(new Error("invalid params"), {
    code: -32602,
    data: { reason },
  });

// What the daemon would answer about pictures; anything else is undefined.
export class PictureWorld {
  // A picture that is never read to its end.
  constructor(private readonly isSlow: boolean) {}

  // As many as a Stop can give back, more than one message takes (b8 ST5).
  many(count: number): DraftPicture[] {
    return Array.from({ length: count }, (_, i) => {
      const of = { ...picture(i + 30, 800, 600), id: `many${String(i)}` };
      const bytes = { type: of.type, data: this.fileOf(of) };
      return { key: -1 - i, isReady: true, picture: of, bytes };
    });
  }

  private added = 0;
  private readonly files = new Map<string, string>();
  private readonly known = new Map(
    [...SENT, ...MANY, ...GONE].map((p) => [p.id, p]),
  );

  // Drawn once, so that a check of the speed doesn't time the drawing.
  private fileOf({ id, width, height, number }: ChatPicture): string {
    const file =
      this.files.get(id) ?? drawn(width, height, (number * 70) % 360);
    this.files.set(id, file);
    return file;
  }

  request(method: string, params: object): Promise<unknown> | undefined {
    const { pictureId = "" } = params as { pictureId?: string };
    if (method === "chat.addPicture") {
      if (this.isSlow) {
        return new Promise(() => undefined);
      }
      const [width, height] = ADDED[this.added % ADDED.length] ?? [800, 600];
      this.added++;
      const made = picture(this.added + 20, width, height);
      this.known.set(made.id, made);
      return Promise.resolve({ picture: made });
    }
    if (method === "chat.picture") {
      const of = this.known.get(pictureId) ?? shaped(pictureId);
      if (of === undefined || pictureId === "p8") {
        return Promise.reject(refused("pictureUnreadable"));
      }
      const answer: ChatPictureResult = {
        type: of.type,
        data: this.fileOf(of),
      };
      return pictureId === "p9"
        ? new Promise(() => undefined)
        : // Through the daemon's pipe no answer comes at once.
          new Promise((done) => {
            window.setTimeout(done, 10, answer);
          });
    }
    if (method === "chat.dropPicture" || method === "chat.deletePicture") {
      return Promise.resolve({});
    }
    return undefined;
  }
}

const file = (): File => new File([new Uint8Array([1])], "x.png");

export function setUpPictures(
  scenario: string,
  store: AppStore,
  world: PictureWorld,
  queue: (pending: QueuedMessage[]) => void,
): void {
  const write = (text: string) => {
    store.draft("c1").appendRestored([{ text, origin: "typed" }]);
  };
  if (scenario === "pictures" || scenario === "pictures-blind") {
    store.addPictures("c1", [file()]);
    write("And this is how it looks on a phone.");
  } else if (scenario === "pictures-many") {
    store.draft("c1").setPictures(world.many(17));
    write("All of these came back.");
  } else if (scenario === "pictures-reading") {
    store.addPictures("c1", [file(), file()]);
    write("And this is how it looks on a phone.");
  } else if (scenario === "pictures-words") {
    store.addPictures("c1", [file()]);
  } else if (scenario === "pictures-worst") {
    queue([
      {
        queueId: "q1",
        spans: [{ text: "Then the same for the basket", origin: "typed" }],
        pictures: [picture(10, 800, 600), picture(11, 800, 600)],
      },
      {
        queueId: "q2",
        spans: [{ text: "And run the tests", origin: "typed" }],
      },
      {
        queueId: "q3",
        spans: [{ text: "Then tell me what changed", origin: "typed" }],
      },
    ]);
    store.addPictures("c1", [
      ...[file(), file(), file()],
      ...[file(), file(), file()],
    ]);
    write(
      Array.from(
        { length: 20 },
        (_, i) => `Line ${String(i + 1)} of what should change`,
      ).join("\n"),
    );
  }
}
