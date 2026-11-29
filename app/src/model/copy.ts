// What the window says (P1.6 S3, S8, S11, S12, C6, C28).
import type { RetryingReason } from "../generated/RetryingReason";
import { isRelayError, reasonOf } from "../relay/types";

export function connectErrorCopy(kind: string): string {
  switch (kind) {
    case "olderDaemonBusyIncompatible":
      return "An older svapna daemon is still working and can't talk to this app. Let its answers finish, or quit it.";
    case "newerDaemonIncompatible":
      return "A newer svapna daemon is running. Update the app.";
    case "incompatibleDaemon":
    case "versionMismatchAfterReplace":
      return "The running svapna daemon doesn't match this app.";
    case "replaceNeeded":
      return "An older svapna daemon is running. Try again to replace it.";
    case "replaceTimedOut":
      return "The old svapna daemon didn't stop in time.";
    case "daemonBinaryMissing":
      return "svapna's daemon program wasn't found next to the app.";
    case "spawnFailed":
      return "svapna's daemon couldn't be started.";
    case "connectTimedOut":
      return "svapna's daemon didn't answer in time.";
    case "handshakeRejected":
    case "tokenUnreadable":
      return "The app couldn't prove itself to svapna's daemon.";
    case "handshakeTimedOut":
      return "svapna's daemon didn't finish connecting in time.";
    case "pipeOwnerRefused":
      return "svapna's daemon connection belongs to another Windows user, so the app refused it.";
    case "home":
      return "svapna's data folder couldn't be found.";
    default:
      return "The app couldn't connect to svapna's daemon.";
  }
}

function relayErrorCopy(tag: string): string {
  switch (tag) {
    case "disconnected":
      return "svapna's daemon isn't connected. Try again once it reconnects.";
    case "unavailable":
      return "That isn't available right now.";
    case "invalidParams":
    case "invalidResult":
      return "The app and svapna's daemon didn't understand each other. Try again.";
    case "refused":
      return "Only web links can be opened.";
    case "openFailed":
      return "That couldn't be opened.";
    default:
      return connectErrorCopy(tag);
  }
}

export function requestErrorCopy(e: unknown): string {
  if (!isRelayError(e)) {
    return "Something went wrong.";
  }
  if (e.code === -32601) {
    return "The app isn't allowed to do that.";
  }
  const tag = (e.data as { relay?: unknown } | undefined)?.relay;
  if (typeof tag === "string") {
    return relayErrorCopy(tag);
  }
  if (e.code === -32010) {
    const data = e.data as { file?: unknown; reason?: unknown } | undefined;
    const file = typeof data?.file === "string" ? data.file : "a file";
    if (data?.reason === "newerFormat") {
      return `svapna can't read ${file}: it was written by a newer version.`;
    }
    if (data?.reason === "locked") {
      return `svapna can't open ${file}: another program has it locked.`;
    }
    return `svapna can't read ${file}: it looks damaged.`;
  }
  switch (reasonOf(e)) {
    case "folderNotFound":
      return "That folder doesn't exist any more.";
    case "notAFolder":
      return "That's a file, not a folder. Pick a folder.";
    case "unknownAsk":
      return "That question expired. Pick the folder again.";
    case "invalidChoice":
      return "That choice isn't available any more. Pick the folder again.";
    case "unknownChat":
      return "That chat no longer exists.";
    case "invalidMessage":
      return "That message can't be sent.";
    case "shuttingDown":
      return "svapna's daemon is shutting down.";
    case "notResumable":
      return "There is nothing to resume.";
    case "notRunning":
      return "Nothing is running.";
    default:
      return e.message;
  }
}

export function retryCopy(reason: RetryingReason, seconds: number): string {
  if (seconds <= 0) {
    return "Retrying now…";
  }
  const s = String(seconds);
  switch (reason) {
    case "rateLimited":
      return `Gemini is busy, retrying in ${s} s`;
    case "quotaUnclear":
      return `Gemini is limiting requests, retrying in ${s} s`;
    case "transient":
      return `Gemini had a temporary problem, retrying in ${s} s`;
  }
}

export function retryDoneCopy(reason: RetryingReason): string {
  switch (reason) {
    case "rateLimited":
      return "Gemini was busy; svapna retried";
    case "quotaUnclear":
      return "Gemini was limiting requests; svapna retried";
    case "transient":
      return "Gemini had a temporary problem; svapna retried";
  }
}

// 950, 1.2k, 3.4M (C28).
export function compact(n: number): string {
  if (n < 1000) {
    return String(n);
  }
  const [value, unit] = n < 1_000_000 ? [n / 1000, "k"] : [n / 1_000_000, "M"];
  const text =
    value >= 100 ? value.toFixed(0) : value.toFixed(1).replace(/\.0$/, "");
  return `${text}${unit}`;
}
