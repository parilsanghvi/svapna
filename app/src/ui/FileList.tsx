// The list of files above the message box while an @ is being typed (B2 AT1, AT2, AT5).
import { type RefObject, useEffect, useRef, useState } from "react";
import type { ChatFilesResult } from "../generated/ChatFilesResult";
import type { Draft } from "../model/draft";
import { escapedText } from "../model/escape";
import {
  type AtWord,
  FILES_COPY,
  atWordOf,
  fitsWord,
  isAskable,
  pathParts,
} from "../model/files";
import { type AppStore, useAppState } from "../model/store";
import { Escaped } from "./AskCard";

export interface FileList {
  isOpen: boolean;
  isLoading: boolean;
  files: readonly string[];
  cut: boolean;
  marked: number;
  // Whether the list took the key.
  onKey: (e: React.KeyboardEvent) => boolean;
  // The user changed the text; nothing else opens the list.
  onInput: () => void;
  onCaret: () => void;
  shut: () => void;
  choose: (path: string) => void;
}

interface Answer {
  word: string;
  // Null when it failed: no list then, and typing goes on.
  result: ChatFilesResult | null;
}

export function useFiles(
  store: AppStore,
  chatId: string,
  draft: Draft,
  field: RefObject<HTMLTextAreaElement | null>,
  put: (at: AtWord, path: string) => void,
): FileList {
  const [at, setAt] = useState<AtWord | null>(null);
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [marked, setMarked] = useState(0);
  const shutAt = useRef<number | null>(null);
  const shutIn = useRef("");
  const isOffered = useAppState(
    store,
    (s) =>
      s.connection === "connected" && s.sidebar[chatId]?.info.kind === "chat",
  );
  const word = at?.word ?? null;
  useEffect(() => {
    if (!isOffered) {
      setAt(null);
    }
  }, [isOffered]);
  useEffect(() => {
    if (word === null) {
      setAnswer(null);
      return undefined;
    }
    if (!isAskable(word)) {
      setAnswer({ word, result: { files: [], cut: false } });
      return undefined;
    }
    let isOver = false;
    void store.filesOf(chatId, word).then((result) => {
      if (!isOver) {
        setAnswer({ word, result });
      }
    });
    return () => {
      isOver = true;
    };
  }, [store, chatId, word]);
  useEffect(() => {
    setMarked(0);
  }, [word]);

  const isAnswered = word !== null && answer?.word === word;
  const files =
    word === null
      ? []
      : (answer?.result?.files ?? []).filter((path) => fitsWord(path, word));
  const isOpen =
    word !== null && isOffered && !(isAnswered && answer.result === null);
  const shown = Math.min(marked, Math.max(files.length - 1, 0));

  const caretWord = () =>
    field.current === null || !isOffered
      ? null
      : atWordOf(draft, field.current.selectionEnd);
  const choose = (path: string) => {
    if (at !== null) {
      setAt(null);
      put(at, path);
    }
  };
  return {
    isOpen,
    isLoading: files.length === 0 && !isAnswered,
    files,
    cut: answer?.result?.cut === true,
    marked: shown,
    onInput: () => {
      const now = caretWord();
      const text = draft.display();
      if (shutAt.current !== null) {
        shutAt.current += movedBy(shutIn.current, text, shutAt.current);
        shutIn.current = text;
      }
      if (text[shutAt.current ?? -1] !== "@") {
        shutAt.current = null;
      }
      setAt(now === null || now.start === shutAt.current ? null : now);
    },
    onCaret: () => {
      const now = caretWord();
      setAt((was) =>
        was === null || now?.start !== was.start
          ? null
          : now.word === was.word
            ? was
            : now,
      );
    },
    shut: () => {
      setAt(null);
    },
    choose,
    onKey: (e) => {
      if (
        !isOpen ||
        at === null ||
        e.shiftKey ||
        e.ctrlKey ||
        e.altKey ||
        e.metaKey
      ) {
        return false;
      }
      const last = Math.max(files.length - 1, 0);
      if (e.key === "ArrowDown") {
        setMarked(shown === last ? 0 : shown + 1);
      } else if (e.key === "ArrowUp") {
        setMarked(shown === 0 ? last : shown - 1);
      } else if (e.key === "Escape") {
        shutAt.current = at.start;
        shutIn.current = draft.display();
        setAt(null);
      } else if (e.key === "Enter" || e.key === "Tab") {
        const path = files[shown];
        if (path !== undefined) {
          choose(path);
        }
      } else {
        return false;
      }
      e.preventDefault();
      e.stopPropagation();
      return true;
    },
  };
}

// How far an edit before place `at` moved what stands there.
function movedBy(was: string, now: string, at: number): number {
  let same = 0;
  while (same < was.length && was[same] === now[same]) {
    same += 1;
  }
  return same <= at ? now.length - was.length : 0;
}

const optionId = (id: string, i: number): string => `${id}-${String(i)}`;

export const markedFileId = (id: string, list: FileList): string | undefined =>
  list.isOpen && list.files.length > 0 ? optionId(id, list.marked) : undefined;

export function FileMenu({ id, list }: { id: string; list: FileList }) {
  const box = useRef<HTMLDivElement>(null);
  const { isOpen, files, marked } = list;
  useEffect(() => {
    box.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest" });
  }, [marked, files.length]);
  if (!isOpen) {
    return null;
  }
  return (
    <div
      ref={box}
      className="file-list"
      onMouseDown={(e) => {
        e.preventDefault();
      }}
    >
      <div
        id={id}
        role="listbox"
        aria-label={FILES_COPY.label}
        hidden={files.length === 0}
      >
        {files.map((path, i) => {
          const { folder, name } = pathParts(path);
          return (
            <div
              key={path}
              id={optionId(id, i)}
              className="file-row"
              role="option"
              aria-selected={i === marked}
              aria-label={escapedText(path)}
              title={escapedText(path)}
              onClick={() => {
                list.choose(path);
              }}
            >
              <span className="file-folder">
                <Escaped text={folder} oneLine />
              </span>
              <span className="file-name">
                <Escaped text={name} oneLine />
              </span>
            </div>
          );
        })}
      </div>
      {(files.length === 0 || list.cut) && (
        <p role="status">
          {files.length > 0
            ? FILES_COPY.cut
            : list.isLoading
              ? FILES_COPY.loading
              : FILES_COPY.none}
        </p>
      )}
    </div>
  );
}
