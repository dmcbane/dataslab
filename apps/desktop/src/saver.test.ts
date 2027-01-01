import assert from "node:assert/strict";
import { test } from "node:test";
import { Saver, type SaveState } from "./saver.ts";

/** A save that is answered by hand. */
function slow() {
  const calls: { revision: number; value: string; done: () => void; fail: (e: unknown) => void }[] = [];
  const save = (revision: number, value: string) =>
    new Promise<{ revision: number }>((resolve, reject) => {
      calls.push({ revision, value, done: () => resolve({ revision: revision + 1 }), fail: reject });
    });
  const states: SaveState[] = [];
  const answers: string[] = [];
  const saver = new Saver<string, { revision: number }>(1, save, {
    state: (state) => states.push(state),
    saved: (_, value) => answers.push(value),
  });
  return { calls, saver, states, answers };
}

const settle = () => new Promise((resolve) => setImmediate(resolve));

test("one save at a time, and the last change is always saved", async () => {
  const { calls, saver, states, answers } = slow();
  saver.change("a");
  saver.change("ab");
  saver.change("abc");
  assert.deepEqual(calls.map((c) => c.value), ["a"]);
  calls[0].done();
  await settle();
  assert.deepEqual(calls.map((c) => [c.revision, c.value]), [[1, "a"], [2, "abc"]]);
  assert.equal(states.at(-1)?.kind, "saving");
  calls[1].done();
  await settle();
  assert.equal(states.at(-1)?.kind, "saved");
  assert.deepEqual(answers, ["a", "abc"]);
});

test("a failed save keeps the change for another try", async () => {
  const { calls, saver, states } = slow();
  saver.change("a");
  calls[0].fail({ kind: "other", message: "The disk is full" });
  await settle();
  assert.deepEqual(states.at(-1), { kind: "failed", error: { kind: "other", message: "The disk is full" } });
  const leaving = saver.flush();
  assert.equal(calls.length, 2);
  calls[1].fail({ kind: "other", message: "The disk is full" });
  assert.equal(await leaving, false);
  saver.change("ab");
  assert.deepEqual([calls[2].revision, calls[2].value], [1, "ab"]);
  calls[2].done();
  assert.equal(await saver.flush(), true);
  assert.equal(states.at(-1)?.kind, "saved");
});

test("leaving waits for what isn't saved yet", async () => {
  const { calls, saver } = slow();
  assert.equal(await saver.flush(), true);
  saver.change("a");
  saver.change("b");
  let left = false;
  const leaving = saver.flush().then((ok) => (left = ok));
  await settle();
  assert.equal(left, false);
  calls[0].done();
  await settle();
  assert.equal(left, false);
  calls[1].done();
  await leaving;
  assert.equal(left, true);
});
