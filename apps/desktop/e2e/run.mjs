// Makes characters in the real screens, with the real commands and a real file. Started by
// src-tauri/tests/e2e.rs, which serves the app. Screenshots go to $E2E_SHOTS if set.
import assert from "node:assert/strict";
import { rmSync, appendFileSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "./browser.mjs";
import { watchMarks } from "./marks.mjs";

const [url, temp] = process.argv.slice(2);
const { page, close } = await launch(join(temp, "chrome"));
const file = join(temp, "Long Haul.slab");
/** In the made-up language, every text that can't be translated is found. The marks are taken off for the rest. */
const isMarked = process.env.E2E_LANGUAGE === "x-marked";

if (isMarked) {
  const language = `localStorage.getItem("dataslab-preferences") ?? localStorage.setItem("dataslab-preferences", '{"language":"x-marked"}');`;
  await page.send("Page.addScriptToEvaluateOnNewDocument", { source: `${language}\n${watchMarks}` });
}

/** What players and files have given their names to, and what's the same in every language. */
const GIVEN = [
  /^(Long Haul|One more|Second|Third|Fourth|Dataslab|English|· Language)$/,
  /^(Adventurer: )?(Expert|Psychic|Warrior)( and (Expert|Psychic|Warrior))?$/,
  /^(Ruled|<b>Half<\/b> made|Vela|Test Spy|Test Linked|Mars)$/,
  /\.slab\b/,
  // What was typed, or stood on the sheet.
  /^(A last effort|-20 Docking|Lucky coin, Odd Thing|Fights with drones|[\d ]*A strong mentor)$/,
  /^(13 rerolls|10m \(Unencumbered\)|Thermal Knife \( \)|Origin: .*)$/,
  // Dice. What's between the parts of a list has no marks.
  /^[\d, ]+ and \d+[\d ]*$/,
];
/** `given`: what has a name that the test doesn't know before. */
const checkMarks = async (where, given = []) => {
  if (!isMarked) return;
  const left = await page.evaluate(() => window.unmarked());
  const odd = left.filter((text) => !GIVEN.some((known) => known.test(text)) && !given.includes(text));
  assert.deepEqual(odd, [], `can't be translated, at ${where}`);
};

// What Tauri puts into its windows. The test's server answers the commands, and the dialogs answer themselves.
await page.send("Page.addScriptToEvaluateOnNewDocument", {
  source: `
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
    const callbacks = [];
    const closing = new Set();
    // What the window's own button does. The app then closes it with "destroy", or doesn't.
    window.askToClose = () => closing.size === 0 ? void (window.closed_ = true) : closing.forEach((id) => callbacks[id]({ event: "tauri://close-requested", id, payload: null }));
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
      transformCallback: (callback) => callbacks.push(callback) - 1,
      invoke: async (cmd, args = {}) => {
        if (cmd === "plugin:dialog|save" || cmd === "plugin:dialog|open") {
          (window.dialogs ??= []).push(args);
          // Where a sheet goes, which mustn't be one that's imported.
          if (cmd === "plugin:dialog|save" && window.target !== undefined) return window.target;
          const isSheet = args.options.filters[0].extensions.includes("pdf");
          return isSheet ? window.sheet : ${JSON.stringify(file)};
        }
        if (cmd === "plugin:event|listen") {
          if (args.event === "tauri://close-requested") closing.add(args.handler);
          return args.handler;
        }
        if (cmd === "plugin:event|unlisten") return void closing.delete(args.eventId);
        if (cmd === "plugin:window|close") return window.askToClose();
        if (cmd === "plugin:window|destroy") return void (window.closed_ = true);
        // It would open a program on the computer that runs the test.
        if (cmd === "print_sheet") {
          window.printed = args;
          return "名";
        }
        if (window.unplugged) throw { kind: "other", message: { english: "The disk is gone", template: "The disk is gone" } };
        const reply = await fetch("/invoke", { method: "POST", body: JSON.stringify({ cmd, args }) });
        const value = await reply.json();
        if (!reply.ok) throw value;
        return value;
      },
    };`,
});

/** What the next dialog for a sheet answers. */
const chooseSheet = (name) => page.evaluate((path) => void (window.sheet = path), name && join(temp, name));

const shot = async (name, given) => {
  await checkMarks(name, given);
  if (!process.env.E2E_SHOTS) return;
  mkdirSync(process.env.E2E_SHOTS, { recursive: true });
  // What a changed window size uncovers has to be drawn first.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 100))));
  await page.screenshot(join(process.env.E2E_SHOTS, `${name}.png`));
};

const call = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);

/** Opens a step, unless it is open already. */
const step = (name) =>
  page.until(`step ${name}`, (n) => {
    const button = document.querySelector(`[data-step=${n}] h2 button`);
    if (button?.getAttribute("aria-expanded") === "false") button.click();
    return button?.getAttribute("aria-expanded") === "true";
  }, name);
const status = (name, wanted) =>
  page.until(`${name} to be ${wanted}`, (n, w) => document.querySelector(`[data-step=${n}]`)?.dataset.status === w, name, wanted);
const saved = () => page.until("everything to be saved", () => document.querySelector("[role=status]")?.textContent === "Saved");
/** The steps and the sheet as they're read. */
const shown = async () => {
  await saved();
  return page.evaluate(() => [
    ...[...document.querySelectorAll(".step h2 button")].map((b) => b.innerText.replace(/\s+/g, " ")),
    document.querySelector(".sheet").innerText,
  ]);
};
const startOnDisk = async (name) => {
  const { characters } = await call("current_campaign");
  return (await call("read_character", { id: characters.find((c) => c.name === name).id })).start;
};
const characterOnDisk = async (name) => (await startOnDisk(name)).creation;
const reopen = async () => {
  await page.click("Close campaign");
  await page.click("Open a file…");
  await page.text("New character");
};
const back = () => page.click("← Long Haul");

/** Everything but class, foci and what comes with them. */
async function basics(name) {
  await page.click("New character");
  await step("identity");
  await page.fill("Name", name);
  await step("attributes");
  await page.tick("Roll 3d6");
  for (const [attribute, score] of Object.entries({
    Strength: 10, Dexterity: 4, Constitution: 13, Intelligence: 16, Wisdom: 8, Charisma: 7,
  })) await page.fill(attribute, score);
  await page.select("Change to 14", "Dexterity");
  await status("attributes", "done");
  await step("background");
  await page.select("Background", "Scholar");
  await page.tick("Take the quick skills");
  await step("hit_points");
  await page.fill("Hit die, 1d6", 4);
  await step("equipment");
  await page.tick("An equipment package");
  await status("equipment", "unfinished");
  await page.select("Package", "Soldier");
  await status("equipment", "done");
}

/** Chooses something in every open slot of a step, the last option of each. */
async function fillSlots(name) {
  await step(name);
  for (;;) {
    await saved();
    const more = await page.evaluate((n) => {
      const open = [...document.querySelectorAll(`[data-step=${n}] .slot select`)].find((s) => s.value === "");
      if (!open) return false;
      const option = [...open.options].filter((o) => !o.disabled).at(-1);
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(open, option.value);
      open.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, name);
    if (!more) return;
  }
}

const CLASSES = [
  "Expert",
  "Psychic",
  "Warrior",
  "Adventurer: Expert and Psychic",
  "Adventurer: Expert and Warrior",
  "Adventurer: Psychic and Warrior",
];
const before = {};

const scenarios = {
  async "the start"() {
    await page.send("Page.navigate", { url });
    await page.text("Start a campaign");
    await page.until("the picture of the slab", () => document.querySelector(".slab")?.naturalWidth > 0);
    await page.evaluate(async () => {
      const [, url] = getComputedStyle(document.body, "::before").backgroundImage.match(/url\("(.+)"\)/);
      const picture = new Image();
      picture.src = url;
      await picture.decode();
    });
    await shot("0-start");
    await page.evaluate(() => (document.querySelector("footer details").open = true));
    await page.text("Kevin Crawford");
    await shot("1-start");
  },

  async "a new campaign"() {
    await page.fill("Name of the campaign", "Long Haul");
    await page.click("Choose where to keep it…");
    await page.text("No characters yet");
    const [dialog] = await page.evaluate(() => window.dialogs);
    assert.match(dialog.options.defaultPath, process.platform === "linux" ? /^\/.+\/Long Haul\.slab$/ : /^Long Haul\.slab$/);
  },

  async "every class can be finished"() {
    for (const name of CLASSES) {
      await basics(name);
      await step("class");
      await page.tick(name);
      await fillSlots("class");
      await step("foci");
      await page.select("Focus", "Alert");
      if (name.includes("Expert")) await page.select("Expert focus", "Healer");
      if (name.includes("Warrior")) await page.select("Warrior focus", "Gunslinger");
      await fillSlots("background");
      await fillSlots("powers");
      await fillSlots("free_skill");
      for (const step of ["attributes", "background", "class", "foci", "free_skill", "hit_points", "equipment", "identity"]) {
        await status(step, "done");
      }
      await status("powers", /Psychic/.test(name) ? "done" : "optional");
      before[name] = [await shown(), await characterOnDisk(name)];
      // The die, and 2 more for warriors. Constitution 13 adds nothing.
      assert.match(before[name][0].at(-1), new RegExp(`Hit points\\s+${name.includes("Warrior") ? 6 : 4}\\s`));
      await shot(`2-${name.replace(/\W+/g, "-").toLowerCase()}`);
      await back();
      await page.text("New character");
    }
  },

  async "an allowed rule and an unfinished character"() {
    await basics("Ruled");
    await step("class");
    await page.tick("Warrior");
    await step("foci");
    await page.select("Focus", "Alert");
    await page.select("Warrior focus", "Hacker");
    await saved();
    await shot("3-breaks-a-rule");
    await status("foci", "breaks_rule");
    await page.fill("The GM allows it because", "Fights with drones");
    await page.click("Allow");
    await status("foci", "allowed");
    before.Ruled = [await shown(), await characterOnDisk("Ruled")];
    await shot("4-allowed");
    await back();
    await page.text("New character");

    await page.click("New character");
    await step("class");
    await page.tick("Psychic");
    await step("identity");
    await page.fill("Name", "<b>Half</b> made");
    await status("class", "unfinished");
    before["<b>Half</b> made"] = [await shown(), await characterOnDisk("<b>Half</b> made")];
    await back();
    await page.text("New character");
  },

  async "everything is the same after reopening"() {
    await shot("5-campaign");
    await reopen();
    for (const [name, [screen, creation]] of Object.entries(before)) {
      await page.click(`Open ${name}`);
      await page.until("the character", (n) => document.querySelector("h1")?.textContent === n, name);
      assert.deepEqual(await shown(), screen, name);
      assert.deepEqual(await characterOnDisk(name), creation, name);
      await back();
      await page.text("New character");
    }
  },

  async "trying another way loses nothing"() {
    await page.click("Open Expert");
    await step("background");
    await page.tick("Roll three times");
    await page.click("Roll on Growth");
    await page.select("Roll 1, Growth table", "2.");
    await page.select("Roll 1, +2 mental: choice 1", "Wisdom");
    await page.select("Roll 1, +2 mental: choice 2", "Wisdom");
    await saved();
    await page.tick("Take the quick skills");
    await page.tick("Roll three times");
    await page.text("2 rolls left");
    const { training, picks } = (await saved(), await characterOnDisk("Expert"));
    assert.deepEqual(training, { roll: { rolls: [{ table: "growth", result: 2 }] } });
    assert.deepEqual(picks["Scholar/growth/1/2"], ["Wisdom", "Wisdom"]);
    await shot("6-rolls");
    await step("equipment");
    await page.tick("2d6 × 100");
    await page.fill("Credits die 1", 1);
    await page.fill("Credits die 2", 2);
    await page.select("Buy", "Revolver");
    await page.click("Add");
    await page.select("Buy", "Ammo, 20 rounds");
    await page.click("Add");
    await page.type("Ammo, 20 rounds", "Backspace", "2");
    assert.equal(await page.valueOf("Ammo, 20 rounds"), "2");
    // What isn't a number of items changes nothing, and is gone once the cursor leaves.
    await page.type("Ammo, 20 rounds", "Backspace");
    await page.type("Revolver");
    await page.until("the number to be back", () => [...document.querySelectorAll("input")].find((i) => i.labels[0]?.textContent === "Ammo, 20 rounds").value === "2");
    await page.text("230 credits");
    await status("equipment", "done");
    await shot("7-shopping");
    await back();
  },

  async "a change from elsewhere isn't overwritten"() {
    await page.click("Open Warrior");
    await step("identity");
    const { characters } = await call("current_campaign");
    const line = characters.find((c) => c.name === "Warrior");
    const { creation } = (await call("read_character", { id: line.id })).start;
    const start = { creation: { ...creation, goal: "From elsewhere" } };
    await call("save_character", { id: line.id, revision: line.revision, start });
    await page.fill("Goal", "From here");
    await page.text("changed elsewhere");
    await shot("8-changed-elsewhere");
    await page.click("Show the changed character");
    await saved();
    await step("identity");
    await page.until("the other goal", () => [...document.querySelectorAll("input")].some((i) => i.value === "From elsewhere"));
    await page.fill("Goal", "Both");
    await saved();
    assert.equal((await characterOnDisk("Warrior")).goal, "Both");
    await back();
  },

  async "leaving works even when nothing can be saved"() {
    await page.click("Open Expert");
    await step("identity");
    const before = await characterOnDisk("Expert");
    await page.evaluate(() => void (window.unplugged = true));
    await page.fill("Goal", "Lost");
    await page.text("The disk is gone");
    await page.click("Leave without saving");
    await page.text("New character");
    await page.evaluate(() => void (window.unplugged = false));
    await page.click("Dismiss");
    assert.deepEqual(await characterOnDisk("Expert"), before);
  },

  async "everything and single steps at random"() {
    await page.click("New character");
    await page.click("Choose everything at random");
    for (const step of ["attributes", "background", "class", "foci", "free_skill", "hit_points", "equipment", "identity"]) {
      await status(step, "done");
    }
    const first = await shown();
    await shot("10-random", [await page.evaluate(() => document.querySelector("h1").textContent)]);
    await page.until("another character", (f) => {
      const same = document.querySelector(".sheet").innerText === f;
      if (same) [...document.querySelectorAll("button")].find((b) => b.innerText === "Choose everything at random").click();
      return !same;
    }, first.at(-1));
    await saved();

    // One step, and back again.
    await step("identity");
    await page.fill("Name", "Vela");
    await saved();
    await page.click("Choose at random: Name and goal");
    await page.until("another name", () => document.querySelector("h1").textContent !== "Vela");
    await page.click("Undo random choice");
    await page.until("the name to be back", () => document.querySelector("h1").textContent === "Vela");
    await saved();
    const creation = await characterOnDisk("Vela");
    await step("background");
    await page.click("Choose at random: Background");
    await page.text("Undo random choice");
    await saved();
    await shot("11-random-step");
    const after = await characterOnDisk("Vela");
    assert.deepEqual([after.name, after.class, after.foci], [creation.name, creation.class, creation.foci]);
    // A change by hand can't be undone by accident.
    await step("identity");
    await page.fill("Goal", "By hand");
    await page.until("no undo", () => !document.body.innerText.includes("Undo random choice"));
    await saved();
    await back();
    await page.text("New character");
  },

  async "an untouched level-up leaves nothing behind"() {
    await page.click("Open Warrior");
    const before = (await shown()).at(-1);
    await page.click("Levels and training");
    await page.click("Level up to 2");
    await page.until("the planned sheet", () => document.querySelector(".sheet h2").textContent === "Level 2");
    await page.click("Level 1");
    await page.until("the steps of the creation", () => document.querySelector("[data-step=class]") !== null);
    assert.equal((await shown()).at(-1), before);
    // The sheet follows the choices again.
    await step("hit_points");
    await page.fill("Hit die, 1d6", 1);
    await page.until("3 hit points", () => /Hit points\s+3\s/.test(document.querySelector(".sheet").innerText));
    await page.fill("Hit die, 1d6", 4);
    await saved();
    assert.equal((await shown()).at(-1), before);

    // Nor does one whose answer comes after the tab was changed.
    await page.click("Levels and training");
    await page.evaluate(() => {
      const click = (text) => [...document.querySelectorAll("button")].find((b) => b.innerText === text).click();
      click("Level up to 2");
      click("Level 1");
    });
    await saved();
    await new Promise((resolve) => setTimeout(resolve, 300));
    assert.equal((await shown()).at(-1), before);
    await back();
    await page.text("New character");
  },

  async "from level 1 to 10 and back"() {
    await page.click("Open Warrior");
    await page.text("Level 1");
    const creation = await characterOnDisk("Warrior");
    await page.click("Levels and training");
    const sheets = { 1: (await shown()).at(-1) };
    const foci = { 2: "Die Hard 1", 5: "Die Hard 2", 7: "Ironhide 1", 10: "Ironhide 2" };
    for (let level = 2; level <= 10; level++) {
      await page.click(`Level up to ${level}`);
      await status("hit_points", "to_do");
      await page.click(`Roll all ${level}`);
      await status("hit_points", "done");
      if (foci[level]) {
        await status("focus", "to_do");
        await page.select("Focus", foci[level]);
        await status("focus", "done");
      }
      if (level === 2) {
        await page.select("Learn", "Stab-0");
        await page.click("Add");
        await page.text("Stab-0 for 1 point");
        await status("points", "done");
        await shot("12-level-up");
        // Neither leaving nor changing the tab loses it by accident.
        await back();
        await page.text("This isn't recorded yet");
        await page.click("Keep working on it");
        await page.click("Level 1");
        await page.text("This isn't recorded yet");
        await page.click("Keep working on it");
        await page.text("Stab-0 for 1 point");
      }
      await page.click(`Record level ${level}`);
      await page.text(`Level ${level + 1} takes`);
      sheets[level] = (await shown()).at(-1);
      assert.match(sheets[level], new RegExp(`^Level ${level}\\s`));
    }
    assert.match(sheets[10], /Attack bonus\s+\+10/);
    await shot("13-level-10");

    await page.click("Level 1");
    await page.text("are locked");
    await step("class");
    assert.equal(await page.evaluate(() => document.querySelector("[data-step=class] input").matches(":disabled")), true);
    await step("identity");
    await page.fill("Goal", "Retire");
    await saved();
    await shot("14-locked");
    await back();
    await page.text("Level 10, Scholar, Warrior");
    await reopen();
    await page.click("Open Warrior");
    for (let level = 10; level >= 2; level--) {
      await page.text(`Level ${level + 1} takes`);
      assert.equal((await shown()).at(-1), sheets[level], `level ${level}`);
      await page.click(`Undo Level ${level}`);
      await page.click("Undo it");
      await page.click(`Level up to ${level}`);
      await page.click("Cancel");
    }
    assert.equal((await shown()).at(-1), sheets[1]);
    await page.click("Level 1");
    await step("class");
    assert.equal(await page.evaluate(() => document.querySelector("[data-step=class] input").matches(":disabled")), false);
    assert.deepEqual(await characterOnDisk("Warrior"), { ...creation, goal: "Retire" });
    await back();
  },

  async "a psychic's techniques, training and a rule the GM bends"() {
    await page.click("Open Psychic");
    await page.click("Levels and training");
    await page.click("Level up to 2");
    await page.fill("Die 1", 3);
    await page.fill("Die 2", 4);
    await page.select("Focus", "Psychic Training 1");
    await page.select("Psychic Training", "Telepathy");
    await status("focus", "unfinished");
    await page.select("Telepathy-1", "Facile Mind");
    await status("focus", "done");
    await page.select("Learn", "Telepathy-2");
    await page.click("Add");
    await page.select("Telepathy-2", "Far Thought");
    await status("points", "breaks_rule");
    await shot("15-breaks-a-rule");
    await page.fill("The GM allows it because", "A strong mentor");
    await page.click("Allow");
    await status("points", "allowed");
    await page.click("Record level 2");
    await page.text("Allowed by the GM: A strong mentor");
    await page.text("No skill points to spend");

    await page.click("Level up to 3");
    await page.click("Roll all 3");
    await status("points", "optional");
    await page.click("Record level 3");
    await page.text("1 for psychic skills and techniques");
    await page.click("Spend skill points");
    await page.select("Learn", "Transmit Thought");
    await page.click("Add");
    await page.click("Record training");
    await page.text("Transmit Thought for 1 point");
    await shot("16-history");

    // Thrown away on purpose.
    await page.click("Level up to 4");
    await page.click("Roll all 4");
    await status("hit_points", "done");
    await back();
    await page.click("Throw it away");
    await page.text("Level 3, Scholar, Psychic");
  },

  async "a sheet from elsewhere"() {
    await page.click("Import a character");
    await page.text("From a PDF");
    await shot("17-import");
    // A cancelled dialog changes nothing.
    await chooseSheet(null);
    await page.click("Choose a PDF…");
    await chooseSheet("letter.pdf");
    await page.click("Choose a PDF…");
    await page.text("isn't a character sheet that Dataslab knows");
    await page.click("Dismiss");

    await chooseSheet("sheet.pdf");
    await page.click("Choose a PDF…");
    await page.text("Armor class: 16 on the sheet, 15 here");
    await page.text("HP: 13 rerolls");
    await page.text("2 parts are still open");
    await status("attributes", "unfinished");
    await status("skills", "unfinished");
    await shot("18-import-read");
    assert.equal((await call("current_campaign")).characters.some((c) => c.name === "Test Spy"), false);
    await step("attributes");
    await page.fill("Times a score was raised with skill points", 0);
    await status("attributes", "done");
    // Correcting a number shows at once what follows from it.
    await page.fill("Dexterity", 14);
    await page.text("Dexterity modifier: 0 on the sheet, 1 here");
    await page.fill("Dexterity", 12);
    await page.until("one difference", () => !document.body.innerText.includes("Dexterity modifier: 0"));
    await shot("19-import-attributes");

    await page.click("Add to the campaign");
    await saved();
    const added = (await startOnDisk("Test Spy")).snapshot;
    assert.deepEqual([added.boosts, added.unspent, added.hit_points], [0, null, 24]);
    await page.click("Levels and training");
    await page.text("Complete the sheet first. Still open: Skills.");
    await page.click("Imported sheet");
    await step("skills");
    await page.click("None are left");
    // There's only one discipline, so nobody was asked which one the focus is for.
    await page.fill("For Telepathy and its techniques", 1);
    await status("skills", "done");
    await page.select("Another skill", "Sneak");
    await page.click("Add to the sheet: Another skill");
    await page.fill("Sneak", 1);
    await page.click("Remove Punch");
    await saved();
    await step("foci");
    await shot("20-imported-foci");
    await step("equipment");
    await page.fill("Something else", "Odd Thing");
    await page.click("Add it");
    await page.until("3 of them", () => [...document.querySelectorAll("input")].some((i) => i.labels[0]?.textContent === "Odd Thing" && i.value === "3"));
    await saved();
    await shot("21-imported-equipment");
    const before = await startOnDisk("Test Spy");
    assert.equal(before.snapshot.skills.Sneak, 1);
    assert.deepEqual(before.snapshot.unspent.training, { Telepathy: 1 });
    assert.equal("Punch" in before.snapshot.skills, false);

    const sheet = (await shown()).at(-1);
    await page.click("Levels and training");
    await page.click("Level up to 4");
    await page.click("Roll all 4");
    await page.click("Record level 4");
    await page.text("Level 5 takes");
    await page.click("Imported sheet");
    await page.text("The numbers of the sheet are locked");
    await step("identity");
    const disabled = (label) => page.evaluate((l) =>
      [...document.querySelectorAll("input, select")].find((i) => i.labels[0]?.textContent === l).matches(":disabled"), label);
    assert.deepEqual([await disabled("Class"), await disabled("Level"), await disabled("Name")], [true, true, false]);
    await page.fill("Goal", "Retire");
    await saved();
    await shot("22-imported-locked");
    await back();
    await page.text("Level 4, Criminal, Adventurer: Psychic and Warrior");
    await reopen();
    await page.click("Open Test Spy");
    await page.click("Undo Level 4");
    await page.click("Undo it");
    await page.text("Level 4 takes");
    assert.equal((await shown()).at(-1), sheet);
    const after = (await startOnDisk("Test Spy")).snapshot;
    assert.deepEqual(after, { ...before.snapshot, goal: "Retire" });
    await back();
  },

  async "leaving an import that isn't added"() {
    const warning = "This character isn't in the campaign yet";
    const warned = () => page.evaluate((w) => document.querySelector("[role=alert]")?.textContent.includes(w) ?? false, warning);
    const closed = () => page.evaluate(() => window.closed_ ?? false);
    // With nothing read, there's nothing to lose.
    await page.click("Import a character");
    await page.text("From a PDF");
    await back();
    await page.text("New character");

    await page.click("Import a character");
    await chooseSheet("sheet.pdf");
    await page.click("Choose a PDF…");
    await page.text("Add to the campaign");
    await step("attributes");
    await page.fill("Dexterity", 14);
    assert.equal(await warned(), false);
    await back();
    await page.until("the warning", (w) => document.querySelector("[role=alert]")?.textContent.includes(w), warning);
    await shot("24-import-leaving");
    await page.click("Stay here");
    assert.equal(await warned(), false);
    assert.equal(await page.valueOf("Dexterity"), "14");

    await page.evaluate(() => window.askToClose());
    await page.until("the warning", (w) => document.querySelector("[role=alert]")?.textContent.includes(w), warning);
    assert.equal(await closed(), false);
    await page.click("Leave without adding it");
    await page.until("the window to close", () => window.closed_ === true);
    await page.evaluate(() => void (window.closed_ = false));

    // Another one is read, so there's something to lose again.
    await page.click("Read another one");
    await page.click("Choose a PDF…");
    await page.text("Add to the campaign");
    const characters = (await call("current_campaign")).characters.length;
    await back();
    await page.click("Leave without adding it");
    await page.text("New character");
    assert.equal((await call("current_campaign")).characters.length, characters);
    await page.evaluate(() => window.askToClose());
    await page.until("the window to close", () => window.closed_ === true);
    await page.evaluate(() => void (window.closed_ = false));
  },

  async "a share link"() {
    await page.click("Import a character");
    await page.fill("Share link", "https://example.com/?name=Test");
    await page.click("Read the link");
    await page.text("isn't a share link of swncharactercreator.com");
    await page.fill("Share link", "https://www.swncharactercreator.com/?name=Test%20Linked&class=warrior&background=soldier&hp=3");
    await page.click("Read the link");
    await page.text("This isn't in the campaign yet");
    assert.equal(await page.evaluate(() => document.querySelector("[role=alert]")), null);
    await status("class", "done");
    await status("attributes", "to_do");
    await shot("23-import-link");
    await page.click("Add to the campaign");
    await step("class");
    await saved();
    assert.equal((await characterOnDisk("Test Linked")).class, "warrior");
    await back();
  },

  async "a whole session"() {
    const hitPoints = (text) => page.until(`hit points ${text}`, (t) => document.querySelector("[aria-label='Hit points'] .meter strong")?.textContent === t, text);
    const last = (text) => page.until(`"${text}" to be the last thing done`, (t) => document.querySelector("[role=log]")?.textContent.includes(t), text);
    const gear = () => page.evaluate(() => document.querySelector("section[aria-label=Gear]").innerText.replace(/\s+/g, " "));
    const playing = async () => {
      const { characters } = await call("current_campaign");
      return (await call("read_character", { id: characters.find((c) => c.name === "Adventurer: Psychic and Warrior").id })).playing;
    };
    await page.click("Open Adventurer: Psychic and Warrior");
    await page.click("Play");
    await hitPoints("6 of 6");
    assert.match(await gear(), /Readied 5 of 5, Stowed 3 of 10. Unencumbered, 10 m/);
    await shot("24-play");

    // A fight. Two quick clicks are two shots, and what's typed elsewhere stays.
    await page.fill("Credits for", "Docking");
    await page.evaluate(() => {
      const fire = document.querySelector("[aria-label='Burst Combat Rifle']");
      fire.click();
      fire.click();
    });
    await page.text("24 of 30 loaded");
    await page.click("Reload Combat Rifle");
    await page.text("30 of 30 loaded");
    await page.text("74 rounds");
    assert.equal(await page.valueOf("Credits for"), "Docking");
    await page.fill("Damage", 2);
    await page.click("Take damage");
    await hitPoints("4 of 6");
    // Or the next hit would begin with the last one.
    assert.equal(await page.valueOf("Damage"), "");

    // Effort, until there's none left.
    const { effort } = await playing();
    for (let n = 0; n < effort.maximum; n++) await page.click("For the scene");
    await page.until("no Effort left", (of) => document.querySelector("[aria-label=Effort] .meter strong").textContent === `0 of ${of}`, effort.maximum);
    await page.fill("Commit Effort for", "One more");
    await page.click("For the day");
    await page.text("There's no Effort left");
    await shot("25-play-breaks-a-rule");
    await page.click("Leave it");
    assert.equal((await playing()).effort.committed.length, effort.maximum);
    await page.click("For the day");
    await page.fill("The GM allows it because", "A last effort");
    await page.click("Do it anyway");
    await last("One more");
    await page.click("End of the scene");
    await last("End of the scene");
    assert.deepEqual((await playing()).effort.committed, [{ what: "One more", until: "day" }]);

    // Shopping, and a stim.
    await page.select("New gear", "Lift");
    await page.click("Buy");
    await last("Bought Lift for 50 credits");
    await page.fill("Amount", 20);
    await page.click("Pay");
    await last("-20 credits: Docking");
    await page.select("Uses up", "Lift");
    await page.fill("Healing", 1);
    await page.fill("Its System Strain", 1);
    await page.click("Heal");
    await hitPoints("5 of 6");
    await page.select("New gear", "Something that isn't");
    await page.fill("What it is", "Lucky coin");
    await page.fill("Encumbrance of one", 0);
    await page.click("Get it for free");
    await last("Got Lucky coin");

    // Down, and up again.
    await page.fill("Damage", 9);
    await page.click("Take damage");
    await page.text("Mortally wounded.");
    await shot("26-play-dying");
    await page.click("Stabilized");
    await page.click("Ten minutes later");
    await hitPoints("1 of 6");
    await page.click("Nursed for a week or more");
    await page.click("A night's rest");
    await hitPoints("2 of 6");
    await page.click("More about Combat Rifle");
    await page.click("Stow");
    await page.until("the rifle to be stowed", () => document.querySelector("[data-place=stowed]")?.innerText.includes("Combat Rifle"));
    assert.match(await gear(), /Readied 3 of 5, Stowed 5 of 10/);
    await page.send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 1900, deviceScaleFactor: 1, mobile: false });
    await shot("27-play-later");
    await page.send("Emulation.clearDeviceMetricsOverride");

    // The same after reopening, and it opens where it was left.
    const before = await playing();
    await back();
    await reopen();
    await page.click("Open Adventurer: Psychic and Warrior");
    await hitPoints("2 of 6");
    assert.deepEqual(await playing(), before);

    // A level in between: the damage stays. So does the play when it's undone.
    await page.click("Level 1");
    await page.text("tracked under Play now");
    assert.equal(await page.evaluate(() => [...document.querySelectorAll("button")].some((b) => b.textContent === "Choose everything at random")), false);
    await step("equipment");
    assert.equal(await page.evaluate(() => document.querySelector("#step-equipment").disabled), true);
    await page.click("Levels and training");
    await page.click("Level up to 2");
    for (const die of [1, 2]) await page.fill(`Die ${die}`, 6);
    await page.select("Focus", "Die Hard");
    await status("focus", "done");
    await page.click("Record level 2");
    await page.text("Undo Level 2");
    await page.click("Play");
    // 12, and 2 a level from the class and Die Hard each. 4 are missing.
    await hitPoints("16 of 20");
    await page.click("Levels and training");
    await page.click("Undo Level 2");
    await page.click("Undo it");
    await page.text("Undone");
    await page.click("Play");
    await hitPoints("2 of 6");

    // Radiation goes into the other history.
    await page.evaluate(() => (document.querySelector("details.rare").open = true));
    await page.select("Attribute", "Constitution");
    await page.fill("Points", 6);
    await page.click("Lose");
    // Constitution 7 takes 1 for the one die.
    await hitPoints("1 of 5");
    await page.click("Levels and training");
    await page.click("Undo Lost 6 Constitution");
    await page.click("Undo it");
    await page.text("Undone");
    await page.click("Play");
    await hitPoints("2 of 6");

    // All the way back.
    const count = before.log.length;
    for (let undone = 1; undone <= count; undone++) {
      await page.click("Undo");
      await page.until("it to be undone", (n) => document.querySelectorAll("[aria-label=Log] li.undone").length >= n, Math.min(undone, 20));
    }
    await hitPoints("6 of 6");
    await page.until("nothing to undo", () => document.querySelector("[role=log]") === null);
    assert.equal((await playing()).tracks_gear, false);
    await back();
  },

  async "a sheet to print and to keep"() {
    const target = (name) => page.evaluate((path) => void (window.target = path), name && join(temp, name));
    const note = () => readFileSync(join(temp, "Vela.md"), "utf8");
    await page.click("Open Adventurer: Psychic and Warrior");
    await page.click("Print or export");
    await shot("28-export");
    await page.tick("Letter");
    await page.click("Print…");
    await page.text("sent to your program for PDFs");
    // Letters that would be boxes are told.
    await page.text("so they're boxes: 名");
    const printed = await page.evaluate(() => window.printed);
    assert.deepEqual([printed.paper, printed.texts], ["letter", true]);

    await target("Vela.pdf");
    await page.click("Save as PDF…");
    await page.text("Vela.pdf");
    assert.equal(readFileSync(join(temp, "Vela.pdf")).subarray(0, 5).toString(), "%PDF-");
    const { defaultPath } = (await page.evaluate(() => window.dialogs.at(-1))).options;
    assert.match(defaultPath, process.platform === "linux" ? /^\/.+\/Adventurer- Psychic and Warrior\.pdf$/ : /^Adventurer- Psychic and Warrior\.pdf$/);

    await target("Vela.md");
    await page.click("Save as Markdown…");
    await page.text("Vela.md");
    const first = note();
    appendFileSync(join(temp, "Vela.md"), "Mine.\n");
    await page.click("Play");
    await page.fill("Amount", 7);
    await page.click("Receive");
    await page.text("7 credits");
    await saved();
    await page.click("Print or export");
    await page.click("Save as Markdown…");
    await page.text("Vela.md");
    assert.ok(note().endsWith("Mine.\n"));
    assert.notEqual(note(), first + "Mine.\n");

    // Cancelled, and then a file that isn't a sheet.
    await target(null);
    await page.click("Save as Markdown…");
    await page.until("nothing to be said", () => document.querySelector("[aria-label='What was done']").textContent === "");
    await target("Mine.md");
    appendFileSync(join(temp, "Mine.md"), "My own");
    await page.click("Save as Markdown…");
    await page.text("has no sheet of Dataslab");
    await shot("29-export-refused");
    assert.equal(readFileSync(join(temp, "Mine.md"), "utf8"), "My own");
    await page.click("Dismiss");
    await page.evaluate(() => void delete window.target);
    await back();
  },

  async "preferences"() {
    const looks = () =>
      page.evaluate(() => {
        const style = (of) => getComputedStyle(document.querySelector(of));
        return {
          ...document.documentElement.dataset,
          panel: style("main .panel").backgroundColor,
          picture: getComputedStyle(document.body, "::before").content !== "none",
          text: style("html").fontSize,
        };
      });
    const fits = async (what) => {
      const [page_, window_] = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
      const wide = await page.evaluate(() =>
        [...document.querySelectorAll("#root *")]
          .filter((e) => e.getBoundingClientRect().right > document.documentElement.clientWidth + 1)
          .map((e) => `${e.tagName}.${e.className} ${e.textContent.slice(0, 20)}`),
      );
      assert.ok(page_ <= window_, `${what}: ${page_} wide in ${window_}, by ${wide.slice(-4).join("; ")}`);
    };
    const isOpen = () => page.evaluate(() => document.querySelector("dialog")?.open ?? false);
    await page.click("Open Adventurer: Psychic and Warrior");
    await page.click("Play");
    await page.fill("Credits for", "Not lost");
    const first = await looks();
    await page.click("Preferences");
    assert.equal(await isOpen(), true);
    for (const [label, theme, panel] of [
      ["Light", "light", "rgb(251, 253, 250)"],
      ["Dark", "dark", "rgb(17, 34, 45)"],
      ["High contrast", "contrast", "rgb(0, 0, 0)"],
      ["No red and green", "red-green", "rgb(17, 34, 45)"],
      ["No blue and yellow", "blue-yellow", "rgb(17, 34, 45)"],
    ]) {
      await page.tick(label);
      const now = await looks();
      assert.deepEqual([now.theme, now.panel, now.picture], [theme, panel, theme !== "contrast"]);
      await shot(`30-theme-${theme}`);
    }
    await page.tick("High contrast");
    await page.tick("OpenDyslexic");
    await page.tick("Very large");
    await page.tick("A4");
    // Only then is the font there, which the content security policy could refuse.
    assert.equal(await page.evaluate(async () => (await document.fonts.load("16px OpenDyslexic")).length), 1);
    assert.equal((await looks()).text, "21px");
    await shot("31-preferences");
    await page.send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
    await page.until("the dialog to be gone", () => !document.querySelector("dialog"));
    assert.equal(await page.evaluate(() => document.activeElement.textContent), "Preferences");
    assert.equal(await page.valueOf("Credits for"), "Not lost");

    // Nothing is cut off, however large it is.
    for (const width of [420, 700, 1000, 1200]) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
      for (const tab of ["Level 1", "Levels and training", "Play", "Print or export"]) {
        await page.click(tab);
        await page.until(tab, (t) => document.querySelector(".tabs [aria-current=page]")?.textContent === t, tab);
        await fits(`${tab} at ${width}`);
        if (tab === "Level 1") {
          for (const name of ["attributes", "background", "class", "foci", "free_skill", "powers", "hit_points", "equipment", "identity"]) {
            await step(name);
            await fits(`${name} at ${width}`);
          }
        }
        if (tab === "Play") await shot(`32-very-large-${width}`);
      }
      await page.click("Preferences");
      await fits(`Preferences at ${width}`);
      if (width === 420) await shot("33-preferences-narrow");
      await page.click("Done");
    }
    await page.send("Emulation.clearDeviceMetricsOverride");
    assert.equal(await page.evaluate(() => document.querySelector("[aria-label='On paper'] input[type=radio]:checked").labels[0].textContent), "A4");

    // They're there the next time, from the first picture on.
    await page.send("Page.navigate", { url });
    await page.text("New character");
    const again = await looks();
    assert.deepEqual([again.theme, again.font, again.size], ["contrast", "dyslexic", "xl"]);
    await shot("34-characters-contrast");
    for (const width of [420, 700, 1000, 1200]) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
      await fits(`the characters at ${width}`);
      await page.click("Import a character");
      await page.text("From a PDF");
      await fits(`the import at ${width}`);
      await chooseSheet("sheet.pdf");
      await page.click("Choose a PDF…");
      await page.text("This isn't in the campaign yet");
      await fits(`a sheet to import at ${width}`);
      if (width === 420) await shot("35-very-large-import");
      await page.send("Page.navigate", { url });
      await page.text("New character");
      await page.click("Close campaign");
      await page.text("Start a campaign");
      await fits(`the start at ${width}`);
      if (width === 420) await shot("36-very-large-start");
      await page.click("Open a file…");
      await page.text("New character");
    }
    await page.send("Emulation.clearDeviceMetricsOverride");

    // What can't be kept still counts, and it's said.
    await page.click("Preferences");
    await page.evaluate(() => (Storage.prototype.setItem = () => { throw new Error("No room left"); }));
    await page.tick("Light");
    await page.text("No room left");
    assert.equal((await looks()).theme, "light");

    // What can't be read is said too, and the app works without it.
    await page.send("Page.navigate", { url });
    await page.text("New character");
    await page.evaluate(() => localStorage.setItem("dataslab-preferences", "{"));
    await page.send("Page.navigate", { url });
    await page.text("New character");
    await page.text("Your preferences can't be read");
    assert.equal((await looks()).theme, "system");
    const { identifier } = await page.send("Page.addScriptToEvaluateOnNewDocument", {
      source: "Storage.prototype.getItem = () => { throw new Error('Out of reach'); };",
    });
    await page.send("Page.navigate", { url });
    await page.text("New character");
    await page.text("Out of reach");
    // The language can't be known either.
    if (!isMarked) await shot("37-unreadable");
    await page.click("Dismiss");
    await page.send("Page.removeScriptToEvaluateOnNewDocument", { identifier });
    await page.send("Page.navigate", { url });
    await page.text("New character");
    await page.click("Preferences");
    await page.click("Back to how it was at first");
    await page.click("Done");
    await page.until("the dialog to be gone", () => !document.querySelector("dialog"));
    assert.deepEqual(await looks(), first);
    if (!isMarked) return;
    await page.evaluate(() => localStorage.removeItem("dataslab-preferences"));
    await page.send("Page.navigate", { url });
    await page.text("New character");
  },

  async "a theme of one's own"() {
    const style = (of, what) => page.evaluate((o, w) => getComputedStyle(document.querySelector(o))[w], of, what);
    const themes = () => page.evaluate(() => [...document.querySelectorAll("dialog fieldset")].find((f) => f.querySelector("legend").textContent === "Theme").innerText);
    const theme = () => page.evaluate(() => JSON.parse(localStorage.getItem("dataslab-preferences")).theme);
    await page.click("Preferences");
    await page.click("Back to how it was at first");
    await page.tick("Light");
    const light = await style("main .panel", "backgroundColor");
    await page.click("Clone this theme");
    await page.until("the editor", () => document.querySelector("dialog h2").textContent === "Edit a theme");
    // A copy looks the same until it's changed.
    assert.deepEqual([await page.valueOf("Name of the theme"), await style("main .panel", "backgroundColor")], ["Light (copy)", light]);
    await shot("40-theme-editor");
    await page.fill("Name of the theme", "Mars");
    await page.fill("Panels", "#ffe8dc");
    await page.fill("Buttons and links", "#8a1f00");
    await page.until("the new colour", () => getComputedStyle(document.querySelector("main .panel")).backgroundColor === "rgb(255, 232, 220)");
    assert.equal(await page.evaluate(() => document.querySelector("dialog .warning")), null);
    await page.fill("Text", "#ddccbb");
    await page.text("Text on panels: contrast 1.");
    // Whatever the theme looks like, it can be changed back.
    await page.text("has the colors of the dark theme");
    const readable = ["rgb(17, 34, 45)", "rgb(228, 236, 232)"];
    for (const of of ["dialog .panel", ".bar > button"]) {
      assert.deepEqual([await style(of, "backgroundColor"), await style(of, "color")], readable, of);
    }
    assert.equal(await style("main .panel", "color"), "rgb(221, 204, 187)");
    await shot("41-theme-hard-to-read");
    await page.fill("Text", "#331100");
    // The system's, whichever font is in the preferences.
    const system = await page.evaluate(() => {
      const probe = document.createElement("p");
      probe.style.font = "menu";
      document.body.append(probe);
      const family = getComputedStyle(probe).fontFamily;
      probe.remove();
      return family;
    });
    await page.click("Back to the preferences");
    await page.tick("OpenDyslexic");
    await page.until("the font", () => getComputedStyle(document.documentElement).fontFamily.includes("OpenDyslexic"));
    await page.click("Edit");
    await page.select("Font", "The system font");
    await page.until("the system font", (f) => getComputedStyle(document.documentElement).fontFamily === f, system);
    await page.select("Font", "Monospace");
    await page.until("the font", () => getComputedStyle(document.documentElement).fontFamily.includes("monospace"));
    // One of the computer's, whichever it has.
    await page.until("the list of fonts", () => document.querySelector("dialog select optgroup option") !== null);
    const font = await page.evaluate(() => [...document.querySelectorAll("dialog select optgroup option")][0].textContent);
    await page.select("Font", font);
    await page.until("that font", (f) => getComputedStyle(document.documentElement).fontFamily.includes(f), font);
    assert.equal(await style("dialog .panel", "backgroundColor"), "rgb(255, 232, 220)");
    // It may be one of pictures. So there's only a sample of it here.
    assert.ok((await style("dialog .sample", "fontFamily")).includes(font));
    for (const of of ["dialog select", ".bar > button"]) assert.ok(!(await style(of, "fontFamily")).includes(font), of);
    await page.tick("With the picture behind it");
    await page.until("no picture", () => getComputedStyle(document.body, "::before").content === "none");
    await shot("42-theme-mars", await call("fonts"));
    await page.click("Back to the preferences");
    assert.match(await themes(), /Mars\s+Your own/);
    await page.text("The theme has its own font");

    // It's there the next time.
    await page.send("Page.navigate", { url });
    await page.text("New character");
    assert.equal(await style("main .panel", "backgroundColor"), "rgb(255, 232, 220)");
    assert.equal(await page.evaluate(() => getComputedStyle(document.documentElement).colorScheme), "light");

    // A copy of a copy changes alone, and a change can be undone.
    await page.click("Preferences");
    await page.click("Clone this theme");
    assert.equal(await page.valueOf("Name of the theme"), "Mars (copy)");
    await page.fill("Panels", "#000000");
    await page.until("the new colour", () => getComputedStyle(document.querySelector("main .panel")).backgroundColor === "rgb(0, 0, 0)");
    await page.click("Undo changes");
    await page.until("the old colour", () => getComputedStyle(document.querySelector("main .panel")).backgroundColor === "rgb(255, 232, 220)");
    for (const width of [420, 1000]) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
      assert.ok(await page.evaluate(() => document.querySelector("dialog .panel").scrollWidth <= document.querySelector("dialog .panel").clientWidth), `${width}`);
      if (width === 420) await shot("43-theme-editor-narrow", await call("fonts"));
    }
    await page.send("Emulation.clearDeviceMetricsOverride");
    await page.click("Back to the preferences");

    // Without the theme that's shown, it's the default again.
    await page.click("Delete");
    await page.click("Keep it");
    await page.click("Delete");
    await shot("44-theme-delete");
    await page.click("Delete the theme");
    await page.until("the default", () => document.documentElement.dataset.theme === "system");
    assert.equal(await theme(), "system");
    assert.doesNotMatch(await themes(), /Mars \(copy\)/);
    assert.match(await themes(), /Mars/);
    assert.equal(await page.evaluate(() => document.documentElement.getAttribute("style") || ""), "");
    // Going back to how it was keeps what somebody made.
    await page.click("Back to how it was at first");
    assert.match(await themes(), /Mars/);
    await page.tick("Mars");
    await page.click("Edit");
    await page.click("Back to the preferences");
    await page.click("Delete");
    await page.click("Delete the theme");
    await page.until("no theme of one's own", () => !document.querySelector("dialog").innerText.includes("Your own"));
    await page.click("Done");
    await page.until("the dialog to be gone", () => !document.querySelector("dialog"));
  },

  async "recent campaigns and a new name"() {
    const recent = () => page.evaluate(() => [...document.querySelectorAll(".recent .campaign strong")].map((e) => e.textContent));
    const made = async (name) => {
      await page.evaluate((path) => void (window.target = path), join(temp, `${name}.slab`));
      await page.fill("Name of the campaign", name);
      await page.click("Choose where to keep it…");
      await page.text("No characters yet");
      await page.click("Close campaign");
      await page.text("Start a campaign");
    };
    await page.click("Close campaign");
    await page.text("Start a campaign");
    assert.deepEqual(await recent(), ["Long Haul"]);
    for (const name of ["Second", "Third"]) await made(name);
    assert.deepEqual(await recent(), ["Third", "Second", "Long Haul"]);
    await made("Fourth");
    assert.deepEqual(await recent(), ["Fourth", "Third", "Second"]);
    await shot("38-recent");

    // They're there after a restart, and one that's gone says so.
    await page.send("Page.navigate", { url });
    await page.text("Recent campaigns");
    assert.deepEqual(await recent(), ["Fourth", "Third", "Second"]);
    rmSync(join(temp, "Third.slab"));
    await page.click("Third");
    await page.text("There's no file");
    await page.click("Dismiss");
    await page.click("Take Third off the list");
    await page.until("two of them", () => document.querySelectorAll(".recent li").length === 2);

    await page.click("Second");
    await page.text("No characters yet");
    await page.click("Rename campaign");
    await page.fill("New name of the campaign", "Nothing");
    await page.click("Cancel");
    await page.click("Rename campaign");
    assert.equal(await page.valueOf("New name of the campaign"), "Second");
    await page.fill("New name of the campaign", "  ");
    assert.equal(await page.evaluate(() => [...document.querySelectorAll("button")].find((b) => b.textContent === "Rename it").disabled), true);
    await page.fill("New name of the campaign", "Renamed");
    await shot("39-rename");
    await page.click("Rename it");
    await page.until("the new name", () => document.querySelector("h1").textContent === "Renamed");
    assert.equal((await call("current_campaign")).name, "Renamed");
    await page.click("Close campaign");
    await page.text("Start a campaign");
    assert.deepEqual(await recent(), ["Renamed", "Fourth"]);

    await page.evaluate(() => localStorage.setItem("dataslab-recent", "["));
    await page.send("Page.navigate", { url });
    await page.text("The list of recent campaigns can't be read");
    await page.click("Dismiss");
    await page.click("Open a file…");
    await page.text("New character");
  },

  async "deleting asks first"() {
    await page.click("Delete Ruled");
    await page.click("Keep");
    await page.click("Delete Ruled");
    await page.click("Delete for good");
    await page.until("it to be gone", () => !document.body.innerText.includes("Ruled"));
  },

  async "an existing file isn't replaced"() {
    await page.click("Close campaign");
    await page.fill("Name of the campaign", "Another");
    await page.click("Choose where to keep it…");
    await page.text("exists already");
    await page.click("Dismiss");
    await page.click("Open a file…");
    await page.text("Psychic");
  },

  async "a narrow window"() {
    if (!process.env.E2E_SHOTS) return;
    await page.send("Emulation.setDeviceMetricsOverride", { width: 420, height: 900, deviceScaleFactor: 1, mobile: false });
    await shot("9-narrow-campaign");
    await page.click("Open Psychic");
    await shot("9-narrow-levels");
    await page.click("Level up to 4");
    await page.click("Roll all 4");
    await shot("9-narrow-level-up");
    await page.click("Cancel");
    await page.click("Play");
    await page.fill("Damage", 3);
    await page.click("Take damage");
    await page.click("For the scene");
    await page.select("New gear", "Lift");
    await page.evaluate(() => document.querySelectorAll("[aria-label^='More about']")[0].click());
    await page.send("Emulation.setDeviceMetricsOverride", { width: 420, height: 2900, deviceScaleFactor: 1, mobile: false });
    await shot("9-narrow-play");
    await page.click("Print or export");
    await shot("9-narrow-export");
    await page.send("Emulation.setDeviceMetricsOverride", { width: 420, height: 900, deviceScaleFactor: 1, mobile: false });
    await page.click("Level 1");
    await step("class");
    await shot("9-narrow-class");
    await page.send("Emulation.clearDeviceMetricsOverride");
    await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: "dark" }] });
    await step("powers");
    await shot("9-dark");
    await page.click("Play");
    await page.evaluate(() => (document.querySelector("details.rare").open = true));
    await page.send("Emulation.setDeviceMetricsOverride", { width: 1280, height: 2100, deviceScaleFactor: 1, mobile: false });
    await shot("9-dark-play");
    await page.click("Print or export");
    await shot("9-dark-export");
    await page.send("Emulation.clearDeviceMetricsOverride");
    await back();
    await page.send("Emulation.setDeviceMetricsOverride", { width: 420, height: 900, deviceScaleFactor: 1, mobile: false });
    await page.click("Import a character");
    await chooseSheet("sheet.pdf");
    await page.click("Choose a PDF…");
    await page.text("This isn't in the campaign yet");
    await shot("9-narrow-import");
    await step("equipment");
    await page.evaluate(() => document.querySelector("[data-step=equipment]").scrollIntoView());
    await shot("9-narrow-equipment");
    await back();
    await shot("9-narrow-import-leaving");
    await page.click("Leave without adding it");
    await page.send("Emulation.clearDeviceMetricsOverride");
    await page.click("Close campaign");
    await page.text("Start a campaign");
    await shot("9-dark-start");
    await page.send("Emulation.setDeviceMetricsOverride", { width: 420, height: 900, deviceScaleFactor: 1, mobile: false });
    await shot("9-narrow-start");
    await page.send("Emulation.clearDeviceMetricsOverride");
  },
};

let failed = false;
for (const [name, scenario] of Object.entries(scenarios)) {
  try {
    await scenario();
    if (page.errors.length > 0) throw new Error(`The page reported:\n${page.errors.join("\n")}`);
    console.log(`ok   ${name}`);
  } catch (error) {
    console.error(`FAIL ${name}\n${error.stack}`);
    if (!isMarked) await shot("failed");
    // Later ones build on it.
    failed = true;
    break;
  }
}
await close();
process.exit(failed ? 1 : 0);
