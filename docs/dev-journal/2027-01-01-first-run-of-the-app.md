# An effect that returned a promise emptied the window

**Symptom.** After a campaign was made, the page was blank: "b is not a function".

**Root cause.** `useEffect(() => window.scrollTo(0, 0), …)` returns what `scrollTo` returns. In new versions of Chrome that's a promise, and React calls
whatever an effect returns as its clean-up. TypeScript still says it returns nothing.

**Fix.** Braces around the body. An error boundary (`Guard` in `main.tsx`) now shows such mistakes instead of an empty window, and the browser test prints
the page's errors when it gives up waiting.

# Looking at the real window without a screen

The browser test replaces the window by Chrome. To see the app in WebKit without a display, run it with `GDK_BACKEND=broadway` under `broadwayd`, and open
that in a browser. Four things there aren't the app's fault:

- All text is tiny, as the display has no resolution (`devicePixelRatio` is below 0, in WebKit's own MiniBrowser too).
- `a` selects everything and `c` copies, as if Ctrl were held. Personafix does the same there and types normally on a real screen, while MiniBrowser
  doesn't, so it comes from Tauri on this display.
- Background pictures of CSS stay blank, in MiniBrowser too. `<img>` works.
- `broadwayd` ends when its app is killed, so start it anew each time.

# A test that fills a field at once doesn't type

**Symptom.** Found in review: the number of a bought item couldn't be changed from 1 to 2, only to 12, though the browser test did it.

**Root cause.** The field refused to be empty, so Backspace did nothing. The test set the whole value in one go, which no person can do.

**Fix.** The field keeps what's typed until the cursor leaves. `page.type` in `e2e/browser.mjs` presses real keys; use it for fields that check their input.
