// The same character made in English and in another language, which has to be stored as the same. $E2E_LANGUAGE is the
// other one. Then how that one fits on the screen.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { call, close, page, shot, status, step, temp, url } from "./app.mjs";

const OTHER = process.env.E2E_LANGUAGE;
const folder = new URL(`../src/lang/${OTHER}/`, import.meta.url);
const translated = Object.assign({}, ...readdirSync(folder).map((name) => JSON.parse(readFileSync(new URL(name, folder), "utf8"))));
const { name: ownName } = JSON.parse(readFileSync(new URL("../languages.json", folder), "utf8")).find(({ code }) => code === OTHER);

const inEnglish = (text, values = {}) => text.replace(/\{(\w+)\}/g, (_, place) => values[place]);
const inOther = (text, values) => {
  if (typeof translated[text] !== "string") throw new Error(`No ${OTHER} for "${text}"`);
  return inEnglish(translated[text], values);
};

const speak = async (language) => {
  await page.until("the preferences", () => {
    const button = document.querySelector(".bar > button");
    button?.click();
    return !!button;
  });
  // By the languages' own names, as somebody would who can't read the rest.
  await page.until(language, (name) => {
    const select = [...document.querySelectorAll("dialog select")].find((s) => [...s.options].some((o) => o.text === name));
    if (!select) return false;
    const { value } = [...select.options].find((o) => o.text === name);
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, value);
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, language);
  await page.evaluate(() => document.querySelector("dialog").close());
  await page.until("the dialog to be gone", () => !document.querySelector("dialog"));
};

/** Makes a character, gains a level and plays. Returns all that the app knows of it. */
async function make(language, w) {
  const saved = () => page.until("everything to be saved", (s) => document.querySelector("[role=status]")?.textContent === s, w("Saved"));
  const campaign = join(temp, `${language}.slab`);
  await page.evaluate((path) => void (window.campaign = path), campaign);
  await page.fill(w("Name of the campaign"), "Same");
  await page.click(w("Choose where to keep it…"));
  await page.click(w("New character"));
  await step("attributes");
  await page.tick(w("Roll 3d6 for each, in order"));
  for (const [attribute, score] of [["Strength", 10], ["Dexterity", 4], ["Constitution", 13], ["Intelligence", 16], ["Wisdom", 8], ["Charisma", 7]]) {
    await page.fill(w(attribute), score);
  }
  await page.select(w("Change to 14"), w("Dexterity"));
  await step("background");
  await page.select(w("Background"), "Scholar");
  await page.tick(w("Roll three times"));
  await page.click(w("Roll on Growth, {dice}", { dice: "1d6" }));
  await page.select(w("Roll {n}, Growth table", { n: 1 }), "2.");
  await shot(`${language}-background`);
  await page.tick(w("Take the quick skills"));
  await step("class");
  await page.tick(w("Warrior"));
  await step("foci");
  await page.select(w("Focus"), "Alert");
  await page.select(w("Warrior focus"), "Hacker");
  await status("foci", "breaks_rule");
  await page.fill(w("The GM allows it because"), "Drones");
  await page.click(w("Allow"));
  await status("foci", "allowed");
  await shot(`${language}-foci`);
  await step("free_skill");
  await page.select(w("Free skill"), "Sneak");
  await step("hit_points");
  await page.fill(w("Hit die, 1d6"), 4);
  await step("equipment");
  await page.tick(w("An equipment package"));
  await page.select(w("Package"), "Soldier");
  await step("identity");
  await page.fill(w("Name"), "Twin");
  await page.fill(w("Goal"), "Be the same");
  await saved();

  await page.click(w("Levels and training"));
  await page.click(w("Level up to {next}", { next: 2 }));
  await page.fill(w("Die {n}", { n: 1 }), 3);
  await page.fill(w("Die {n}", { n: 2 }), 5);
  await page.select(w("Focus"), "Die Hard 1");
  await page.select(w("Learn"), "Stab-0");
  await page.click(w("Add"));
  await status("points", "done");
  await shot(`${language}-level-up`);
  await page.click(w("Record level {level}", { level: 2 }));
  await page.text(w("History"));

  await page.click(w("Play"));
  await page.fill(w("Damage"), 3);
  await page.click(w("Take damage"));
  await page.select(w("New gear"), "Compad");
  await page.click(w("Get it for free"));
  await page.select(w("New gear"), "Revolver");
  await page.click(w("Buy"));
  await page.fill(w("Amount"), 5000);
  await page.click(w("Pay"));
  await page.fill(w("The GM allows it because"), "A loan");
  await page.click(w("Do it anyway"));
  await page.until("the loan", () => document.querySelector(".history")?.textContent.includes("A loan"));
  await shot(`${language}-play`);
  const { characters } = await call("current_campaign");
  const { id, revision, ...made } = await call("read_character", { id: characters[0].id });
  return made;
}

/** Nothing is wider than the window. */
const fits = async (what) => {
  const wide = await page.evaluate(() => {
    const most = document.documentElement.clientWidth;
    if (document.documentElement.scrollWidth <= most) return [];
    const all = [...document.querySelectorAll("#root *")].filter((e) => e.getBoundingClientRect().right > most + 1);
    return all.slice(-4).map((e) => `${e.tagName}.${e.className} ${e.textContent.slice(0, 40)}`);
  });
  assert.deepEqual(wide, [], `${what} is too wide`);
};

try {
  await page.send("Page.navigate", { url });
  await page.text("Start a campaign");
  const english = await make("en", inEnglish);
  await page.click("← Same");
  await page.click("Close campaign");
  await page.text("Start a campaign");

  await speak(ownName);
  await page.text(inOther("Start a campaign"));
  assert.equal(await page.evaluate(() => document.documentElement.lang), OTHER);
  await shot(`${OTHER}-start`);
  assert.deepEqual(await make(OTHER, inOther), english);

  const { characters } = await call("current_campaign");
  const sheet = (path, kind) => call("save_sheet", { id: characters[0].id, path: join(temp, path), kind, texts: false, language: OTHER });
  assert.equal((await sheet("same.pdf", { pdf: "a4" })).missing, "");
  await sheet("same.md", "markdown");
  assert.match(readFileSync(join(temp, "same.md"), "utf8"), new RegExp(`## ${inOther("Attacks")}`));

  // The largest text, in the narrowest window.
  await page.evaluate(() => {
    const kept = JSON.parse(localStorage.getItem("dataslab-preferences"));
    localStorage.setItem("dataslab-preferences", JSON.stringify({ ...kept, size: "xl" }));
  });
  await page.send("Page.navigate", { url });
  await page.click(inOther("Open {name}", { name: "Twin" }));
  for (const width of [420, 700, 1000, 1200]) {
    for (const tab of ["Level 1", "Levels and training", "Play", "Print or export"]) {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: false });
      await page.click(inOther(tab));
      await page.until(tab, (t) => document.querySelector(".tabs [aria-current=page]")?.textContent === t, inOther(tab));
      for (const name of tab === "Level 1" ? ["attributes", "background", "class", "foci", "free_skill", "hit_points", "equipment", "identity"] : []) {
        await step(name);
        await fits(`${name} at ${width}`);
      }
      await fits(`${tab} at ${width}`);
      if (width === 420) {
        await page.send("Emulation.setDeviceMetricsOverride", { width, height: 2600, deviceScaleFactor: 1, mobile: false });
        await shot(`${OTHER}-narrow-${tab.replace(/\W+/g, "-").toLowerCase()}`);
      }
    }
    await page.click(inOther("Preferences"));
    await fits(`the preferences at ${width}`);
    if (width === 1000) await shot(`${OTHER}-preferences`);
    await page.evaluate(() => document.querySelector("dialog").close());
    await page.until("the dialog to be gone", () => !document.querySelector("dialog"));
  }
  if (page.errors.length > 0) throw new Error(`The page reported:\n${page.errors.join("\n")}`);
  console.log(`ok   ${OTHER}`);
} catch (error) {
  console.error(`FAIL ${OTHER}\n${error.stack}`);
  await shot(`${OTHER}-failed`);
  process.exitCode = 1;
}
await close();
