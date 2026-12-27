// One read of each kind at a time: a newer reason to read makes one more follow, and an overtaken answer never lands (V2.5 D10b A9).
import { relayTag } from "./copy";

export type Landed<T> = { value: T } | { error: unknown };

interface Flight {
  again: boolean;
  dropped: boolean;
}

export class Reads {
  private link = 0;
  private readonly flights = new Map<string, Flight>();

  // Nothing of the old connection lands any more.
  cut(): void {
    this.link += 1;
    this.flights.clear();
  }

  // What is asked under `key` now is older than what is known; true when something was asked.
  drop(key: string): boolean {
    const flight = this.flights.get(key);
    if (flight !== undefined) {
      flight.dropped = true;
    }
    return flight !== undefined;
  }

  read<T>(
    key: string,
    ask: () => Promise<T>,
    land: (landed: Landed<T>) => void,
    wanted: () => boolean = () => true,
  ): void {
    const flight = this.flights.get(key);
    if (flight !== undefined) {
      flight.again = true;
      return;
    }
    void this.go(key, ask, land, wanted);
  }

  private async go<T>(
    key: string,
    ask: () => Promise<T>,
    land: (landed: Landed<T>) => void,
    wanted: () => boolean,
  ): Promise<void> {
    const { link } = this;
    const flight: Flight = { again: false, dropped: false };
    this.flights.set(key, flight);
    let landed: Landed<T>;
    try {
      landed = { value: await ask() };
    } catch (error) {
      landed = { error };
    }
    if (link !== this.link) {
      return;
    }
    this.flights.delete(key);
    if (flight.again) {
      if (wanted()) {
        this.read(key, ask, land, wanted);
      }
      return;
    }
    if (
      flight.dropped ||
      ("error" in landed && relayTag(landed.error) === "disconnected")
    ) {
      return;
    }
    land(landed);
  }
}
