import assert from "node:assert/strict";
import { test } from "node:test";
import { MARKED, use } from "./lang/words.ts";
import { messageOf, Saver, type SaveState } from "./saver.ts";

const FULL = { english: "The disk is full", template: "The disk is full" };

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
  calls[0].fail({ kind: "other", message: FULL });
  await settle();
  assert.deepEqual(states.at(-1), { kind: "failed", error: { kind: "other", message: FULL } });
  const leaving = saver.flush();
  assert.equal(calls.length, 2);
  calls[1].fail({ kind: "other", message: FULL });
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

test("quick clicks each happen, in order, with the revision of the one before", async () => {
  const { calls, saver } = slow();
  const revisions: number[] = [];
  const hit = () =>
    saver.act(async (revision) => {
      revisions.push(revision);
      await settle();
      return { revision: revision + 1, answer: `hit ${revisions.length}` };
    });
  // What was changed before has to be there first.
  saver.change("a");
  const hits = [hit(), hit()];
  let left = false;
  const leaving = saver.flush().then(() => (left = true));
  calls[0].done();
  assert.equal(await hits[0], "hit 1");
  assert.equal(left, false);
  assert.equal(await hits[1], "hit 2");
  assert.deepEqual(revisions, [2, 3]);
  await leaving;
  saver.change("b");
  assert.equal(calls[1].revision, 4);
});

test("an action that fails doesn't keep the next from happening", async () => {
  const { saver, states } = slow();
  const fails = saver.act(() => Promise.reject(new Error("There's none left")));
  // One that breaks a rule changes nothing either.
  const asks = saver.act(async () => ({ revision: null, answer: "why?" }));
  const works = saver.act(async (revision) => ({ revision: revision + 1, answer: revision }));
  await assert.rejects(fails, /none left/);
  assert.equal(await asks, "why?");
  assert.equal(await works, 1);
  assert.equal(saver.revision, 2);
  // It's for the caller to show.
  assert.ok(states.every((state) => state.kind !== "failed"));
});

test("nothing happens on top of what couldn't be saved", async () => {
  const { calls, saver } = slow();
  saver.change("a");
  const hit = saver.act(async () => assert.fail("it isn't saved"));
  calls[0].fail({ kind: "other", message: FULL });
  await assert.rejects(hit, { message: FULL });
});

test("what went wrong is said in the player's language", () => {
  use(MARKED, {});
  assert.equal(messageOf({ kind: "other", message: FULL }), "⟦The disk is full⟧");
  use("en", {});
  assert.equal(messageOf({ kind: "other", message: FULL }), "The disk is full");
  assert.equal(messageOf(new Error("odd")), "odd");
  assert.equal(messageOf("odd"), "odd");
});
