// A minimal Chrome driver over the DevTools protocol, so the tests need no extra packages.
import { spawn } from "node:child_process";
import { existsSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { delimiter, join } from "node:path";

const NAMES = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "chrome"];

const FLATPAKS = ["com.google.Chrome", "org.chromium.Chromium"];

const PROFILE = "dataslab-e2e-";

/** Deletes the profiles of tests that have ended. The sandbox's /tmp is in memory, and keeps them. */
function removeOldProfiles(tmp) {
  if (!existsSync(tmp)) return;
  for (const name of readdirSync(tmp)) {
    const pid = Number(name.startsWith(PROFILE) && name.slice(PROFILE.length));
    if (!pid) continue;
    try {
      process.kill(pid, 0); // Only asks whether it runs.
    } catch (error) {
      if (error.code !== "ESRCH") throw error;
      rmSync(join(tmp, name), { recursive: true, force: true });
    }
  }
}

/** The command that starts Chrome, and a profile directory it can write to. */
function findChrome(profile) {
  if (process.env.CHROME) return { command: process.env.CHROME, before: [], profile };
  for (const dir of (process.env.PATH ?? "").split(delimiter)) {
    for (const name of NAMES) {
      if (existsSync(join(dir, name))) return { command: join(dir, name), before: [], profile };
    }
  }
  for (const app of FLATPAKS) {
    if (existsSync(`/var/lib/flatpak/app/${app}`)) {
      // Its /tmp is private to the sandbox, so the test's own directory isn't visible there.
      const tmp = join(process.env.XDG_RUNTIME_DIR ?? `/run/user/${process.getuid()}`, ".flatpak", app, "tmp");
      removeOldProfiles(tmp);
      const name = `${PROFILE}${process.pid}`;
      return {
        command: "flatpak", before: ["run", "--die-with-parent", app],
        profile: `/tmp/${name}`, outside: join(tmp, name),
      };
    }
  }
  throw new Error("Chrome not found; set CHROME to its path");
}

/** Now and then Chrome never answers. Without a limit the tests would wait for it forever. */
const ANSWER = 60_000;
/** It sometimes hangs before it is there at all; nothing has been tested then, so it is started again. */
const START = 15_000;
const STARTS = 3;
function within(what, work, limit = ANSWER) {
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`Chrome didn't answer within ${limit / 1000} s: ${what}`)), limit);
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

async function start(found) {
  const chrome = spawn(found.command, [
    ...found.before,
    "--headless=new", "--remote-debugging-port=0", `--user-data-dir=${found.profile}`,
    "--no-first-run", "--window-size=1280,900", "about:blank",
  ], { stdio: ["ignore", "ignore", "pipe"] });
  const there = new Promise((resolve, reject) => {
    let text = "";
    chrome.stderr.on("data", (d) => {
      text += d;
      const found = text.match(/ws:\/\/\S+/);
      if (found) resolve(found[0]);
    });
    chrome.on("exit", () => reject(new Error(`Chrome didn't start:\n${text}`)));
  });
  try {
    return { chrome, endpoint: await within("start", there, START) };
  } catch (error) {
    const gone = chrome.exitCode !== null || new Promise((resolve) => chrome.on("exit", resolve));
    chrome.kill("SIGKILL");
    await gone;
    throw error;
  }
}

export async function launch(profile) {
  const found = findChrome(profile);
  let started;
  for (let i = 1; !started; i++) {
    try {
      started = await start(found);
    } catch (error) {
      if (i === STARTS) throw error;
      console.log(`Starting Chrome again: ${error.message}`);
    }
  }
  const { chrome, endpoint } = started;
  const { port } = new URL(endpoint);
  const pages = async () => (await fetch(`http://127.0.0.1:${port}/json`)).json();
  const targets = await within("its pages", pages());
  const socket = new WebSocket(targets.find((t) => t.type === "page").webSocketDebuggerUrl);
  await within("connection", new Promise((resolve) => (socket.onopen = resolve)));

  let id = 0;
  const waiting = new Map();
  const errors = [];
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) waiting.get(message.id)(message);
    if (message.method === "Runtime.exceptionThrown") {
      const { exceptionDetails: e } = message.params;
      errors.push(e.exception?.description ?? e.text);
    }
    if (message.method === "Log.entryAdded" && message.params.entry.level === "error") {
      const { text, url = "" } = message.params.entry;
      // Refused commands are answered with 500, and the page shows them.
      if (!url.endsWith("/invoke")) errors.push(`${text} ${url}`);
    }
    if (message.method === "Runtime.consoleAPICalled" && message.params.type === "error") {
      errors.push(message.params.args.map((a) => a.value ?? a.description).join(" "));
    }
  };
  const send = (method, params = {}) =>
    within(method, new Promise((resolve, reject) => {
      waiting.set(++id, (m) => (m.error ? reject(new Error(m.error.message)) : resolve(m.result)));
      socket.send(JSON.stringify({ id, method, params }));
    }));
  await send("Runtime.enable");
  // Also what the content security policy refuses.
  await send("Log.enable");
  await send("Page.enable");

  const page = {
    errors,
    send,
    /** Seconds to wait for something. A new campaign writes a file, which takes long on a busy disk. */
    patience: 20,
    async evaluate(fn, ...args) {
      const { result, exceptionDetails } = await send("Runtime.evaluate", {
        expression: `(${fn})(...${JSON.stringify(args)})`, awaitPromise: true, returnByValue: true,
      });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
      return result.value;
    },
    /** Wait until fn is truthy in the page. */
    async until(what, fn, ...args) {
      for (let i = 0; i < page.patience * 20; i++) {
        const value = await page.evaluate(fn, ...args);
        if (value) return value;
        await new Promise((r) => setTimeout(r, 50));
      }
      const text = await page.evaluate(() => {
        const copy = document.body.cloneNode(true);
        copy.querySelectorAll("select, script, style").forEach((e) => e.remove());
        return copy.textContent.replace(/\s+/g, " ").slice(-1500);
      });
      throw new Error(`Timed out waiting for ${what}. The page shows:\n${text}\nErrors:\n${errors.join("\n")}`);
    },
    text: (wanted) =>
      page.until(`"${wanted}"`, (w) => (document.body?.innerText ?? "").replace(/\s+/g, " ").includes(w.replace(/\s+/g, " ")), wanted),
    /** Click the button whose text or label is, or starts with, the given text. */
    click: (label, nth = 0) =>
      page.until(`button "${label}"`, (l, n) => {
        const buttons = [...document.querySelectorAll("button")].filter((b) => !b.disabled);
        const plain = (text) => text?.replace(/\s+/g, " ");
        const name = (b) => plain(b.innerText).trim();
        l = plain(l);
        const exact = buttons.filter((b) => name(b) === l || plain(b.ariaLabel) === l);
        const found = (exact.length ? exact : buttons.filter((b) => name(b).startsWith(l)))[n];
        found?.click();
        return !!found;
      }, label, nth),
    /** Choose an option by its text, or how it begins, in the select with that label. */
    select: (label, option) =>
      page.until(`option "${option}" of "${label}"`, (l, o) => {
        const select = [...document.querySelectorAll("select")].find((s) => s.labels[0]?.textContent === l);
        const options = [...(select?.options ?? [])].filter((x) => !x.disabled);
        const found = options.find((x) => x.text === o) ?? options.find((x) => x.text.startsWith(o));
        if (!found) return false;
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      }, label, option),
    /** Fill in the field with that label. */
    fill: (label, value) =>
      page.until(`field "${label}"`, (l, v) => {
        const input = [...document.querySelectorAll("input")].find((i) => i.labels?.[0]?.textContent === l);
        if (!input) return false;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      }, label, String(value)),
    /** Click the radio button or box whose label begins with that. */
    tick: (label) =>
      page.until(`choice "${label}"`, (l) => {
        const boxes = [...document.querySelectorAll("input[type=radio], input[type=checkbox]")];
        const found = boxes.find((b) => b.labels[0]?.textContent.startsWith(l));
        found?.click();
        return !!found;
      }, label),
    /** Press keys as a person does, with the cursor in the field with that label. */
    async type(label, ...keys) {
      await page.until(`field "${label}"`, (l) => {
        const input = [...document.querySelectorAll("input")].find((i) => i.labels?.[0]?.textContent === l);
        input?.focus();
        input?.setSelectionRange(input.value.length, input.value.length);
        return !!input;
      }, label);
      for (const key of keys) {
        const code = key === "Backspace" ? 8 : key.toUpperCase().charCodeAt(0);
        const text = key.length === 1 ? { text: key } : {};
        await send("Input.dispatchKeyEvent", { type: "keyDown", key, windowsVirtualKeyCode: code, ...text });
        await send("Input.dispatchKeyEvent", { type: "keyUp", key, windowsVirtualKeyCode: code });
      }
    },
    /** Without the marks of the made-up language, which are only taken off where nobody types. */
    valueOf: (label) =>
      page.evaluate((l) => {
        const input = [...document.querySelectorAll("input")].find((i) => i.labels?.[0]?.textContent === l);
        return input?.value.replace(/[⟦⟧]/g, "");
      }, label),
    async screenshot(file) {
      const { data } = await send("Page.captureScreenshot");
      writeFileSync(file, Buffer.from(data, "base64"));
    },
  };
  const close = async () => {
    const gone = new Promise((resolve) => chrome.on("exit", resolve));
    await send("Browser.close").catch(() => {});
    await gone;
    if (found.outside) rmSync(found.outside, { recursive: true, force: true, maxRetries: 5 });
  };
  return { page, close };
}
