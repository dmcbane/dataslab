// The app in Chrome, with the real commands behind it. For the tests, which are started by src-tauri/tests/e2e.rs.
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { launch } from "./browser.mjs";
import { watchMarks } from "./marks.mjs";

export const [url, temp] = process.argv.slice(2);
export const { page, close } = await launch(join(temp, "chrome"));
/** The campaign that the dialogs choose. */
export const file = join(temp, "Long Haul.slab");
/** In the made-up language, every text that can't be translated is found. The marks are taken off for the rest. */
export const isMarked = process.env.E2E_LANGUAGE === "x-marked";

if (isMarked) {
  const language = `localStorage.getItem("dataslab-preferences") ?? localStorage.setItem("dataslab-preferences", '{"language":"x-marked"}');`;
  await page.send("Page.addScriptToEvaluateOnNewDocument", { source: `${language}\n${watchMarks}` });
}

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
          return isSheet ? window.sheet : (window.campaign ?? ${JSON.stringify(file)});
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
export const chooseSheet = (name) => page.evaluate((path) => void (window.sheet = path), name && join(temp, name));

export const shot = async (name) => {
  if (!process.env.E2E_SHOTS) return;
  mkdirSync(process.env.E2E_SHOTS, { recursive: true });
  // What a changed window size uncovers has to be drawn first.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 100))));
  await page.screenshot(join(process.env.E2E_SHOTS, `${name}.png`));
};

export const call = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);

/** Opens a step, unless it is open already. */
export const step = (name) =>
  page.until(`step ${name}`, (n) => {
    const button = document.querySelector(`[data-step=${n}] h2 button`);
    if (button?.getAttribute("aria-expanded") === "false") button.click();
    return button?.getAttribute("aria-expanded") === "true";
  }, name);
export const status = (name, wanted) =>
  page.until(`${name} to be ${wanted}`, (n, w) => document.querySelector(`[data-step=${n}]`)?.dataset.status === w, name, wanted);
