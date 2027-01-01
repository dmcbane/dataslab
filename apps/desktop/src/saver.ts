import type { Failure } from "./types/Failure.ts";

export type SaveState = { kind: "saved" } | { kind: "saving" } | { kind: "failed"; error: unknown };

/** Saves changes one after the other. While one is being saved, only the last of the next ones is kept. */
export class Saver<Value, Answer extends { revision: number }> {
  #revision: number;
  #save: (revision: number, value: Value) => Promise<Answer>;
  #tell: { state: (state: SaveState) => void; saved: (answer: Answer, value: Value) => void };
  #waiting: { value: Value } | null = null;
  #running: Promise<boolean> | null = null;
  #busy = false;

  constructor(
    revision: number,
    save: (revision: number, value: Value) => Promise<Answer>,
    tell: { state: (state: SaveState) => void; saved: (answer: Answer, value: Value) => void },
  ) {
    this.#revision = revision;
    this.#save = save;
    this.#tell = tell;
  }

  get revision() {
    return this.#revision;
  }

  change(value: Value) {
    this.#waiting = { value };
    void this.flush();
  }

  /** Saves what isn't saved yet, and says whether everything is now. */
  flush(): Promise<boolean> {
    if (this.#running) return this.#running;
    const run = this.#run();
    // It may have ended already, before there was anything to wait for.
    this.#running = this.#busy ? run : null;
    return run;
  }

  async #run(): Promise<boolean> {
    this.#busy = true;
    try {
      while (this.#waiting) {
        const { value } = this.#waiting;
        this.#waiting = null;
        this.#tell.state({ kind: "saving" });
        try {
          const answer = await this.#save(this.#revision, value);
          this.#revision = answer.revision;
          this.#tell.saved(answer, value);
        } catch (error) {
          // A newer change holds everything this one did.
          this.#waiting ??= { value };
          this.#tell.state({ kind: "failed", error });
          return false;
        }
        if (!this.#waiting) this.#tell.state({ kind: "saved" });
      }
      return true;
    } finally {
      this.#busy = false;
      this.#running = null;
    }
  }
}

export const isFailure = (error: unknown): error is Failure =>
  typeof error === "object" && error !== null && "kind" in error && "message" in error;

export const messageOf = (error: unknown) => (isFailure(error) || error instanceof Error ? error.message : String(error));
