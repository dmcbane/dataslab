// Every text that can be translated, from the code of the app: what's given to `t` and its like in TypeScript, to
// `say!`, `k` and its like in Rust, and to `word` in the printed sheet. See docs/translations.md
import { readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

export const root = join(dirname(fileURLToPath(import.meta.url)), "../..");
export const frontend = join(root, "apps/desktop/src");
/** The compiler that the frontend has already. */
export const ts = createRequire(join(root, "apps/desktop/package.json"))("typescript");

export function files(folder, wanted) {
  return readdirSync(folder, { withFileTypes: true })
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .flatMap((f) => {
      const path = join(folder, f.name);
      if (f.isDirectory()) return files(path, wanted);
      return wanted(path) ? [path] : [];
    });
}

export const isCode = (path) => /(?<!\.test|\.d)\.tsx?$/.test(path) && !path.includes(`${sep}lang${sep}`);

/** Whether there's anything to translate: not in "{name}-{level}", but in what stands between the parts of a list. */
export const isKey = (key) => /\p{L}/u.test(key.replace(/\{\w+\}/g, "")) || !key.includes("{");

export const parse = (path, code = readFileSync(path, "utf8")) =>
  ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, path.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);

/** Keys that have a text for each form a number asks for. */
export const counted = new Set();
export function countedKey(one, many) {
  counted.add(`${one} | ${many}`);
  return `${one} | ${many}`;
}
export const placesIn = (text) => [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort();

/** The texts an argument can be. null: it is put together, so no list can have it. */
function literals(node) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node.text];
  if (ts.isParenthesizedExpression(node) || ts.isAsExpression(node)) return literals(node.expression);
  if (ts.isConditionalExpression(node)) return both(node.whenTrue, node.whenFalse);
  if (ts.isBinaryExpression(node)) {
    const kind = node.operatorToken.kind;
    if (kind === ts.SyntaxKind.PlusToken) return null;
    if (kind === ts.SyntaxKind.BarBarToken || kind === ts.SyntaxKind.QuestionQuestionToken) return both(node.left, node.right);
  }
  return ts.isTemplateExpression(node) ? null : [];
}

function both(a, b) {
  const [first, second] = [literals(a), literals(b)];
  return first && second && [...first, ...second];
}

/** What people see or hear of an element, besides what's in it. */
const SHOWN = ["aria-label", "title", "placeholder", "alt", "label", "hint", "empty", "group"];
/** The same in every language. */
const NAMES = ["Dataslab"];
const isShown = (text) => /\p{L}{2}/u.test(text) && !NAMES.includes(text.trim());

/** The first text in an expression that's shown as it is. */
function bare(node) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return isShown(node.text) ? node.text : null;
  if (ts.isTemplateExpression(node)) {
    const text = [node.head, ...node.templateSpans.map((span) => span.literal)].map((part) => part.text).join(" ");
    return isShown(text) ? text : null;
  }
  if (ts.isParenthesizedExpression(node)) return bare(node.expression);
  if (ts.isConditionalExpression(node)) return bare(node.whenTrue) ?? bare(node.whenFalse);
  if (ts.isBinaryExpression(node)) {
    const isChoice = [ts.SyntaxKind.BarBarToken, ts.SyntaxKind.QuestionQuestionToken, ts.SyntaxKind.PlusToken];
    return (isChoice.includes(node.operatorToken.kind) ? bare(node.left) : null) ?? bare(node.right);
  }
  return null;
}

/** Where the text is among the arguments. */
const FRONTEND = { t: 0, rich: 0, k: 0, tIn: 1, tn: 1 };

export function fromTypeScript(path, code) {
  const source = parse(path, code);
  const out = { keys: [], problems: [] };
  const at = (node) => source.getLineAndCharacterOfPosition(node.getStart()).line + 1;
  const wrong = (node, text) => out.problems.push(`${path}:${at(node)}: ${text}`);
  const given = (node) => {
    if (!node) return [];
    if (!ts.isObjectLiteralExpression(node) || node.properties.some(ts.isSpreadAssignment)) return null;
    return node.properties.map((p) => p.name.text);
  };
  const add = (node, key, texts, values) => {
    out.keys.push({ key, path, line: at(node) });
    const there = given(values);
    for (const place of there ? texts.flatMap(placesIn) : [])
      if (!there.includes(place)) wrong(node, `nothing is given for {${place}} in "${key}"`);
  };
  const look = (node, text) => text !== null && wrong(node, `"${text.trim()}" can't be translated`);
  const visit = (node) => {
    if (ts.isJsxText(node)) look(node, isShown(node.text) ? node.text : null);
    if (ts.isJsxExpression(node) && node.expression && !ts.isJsxAttribute(node.parent)) look(node, bare(node.expression));
    if (ts.isJsxAttribute(node) && SHOWN.includes(node.name.getText()) && node.initializer)
      look(node, bare(ts.isJsxExpression(node.initializer) ? node.initializer.expression : node.initializer));
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && Object.hasOwn(FRONTEND, node.expression.text)) {
      const call = node.expression.text;
      const args = node.arguments;
      const texts = args[FRONTEND[call]] && literals(args[FRONTEND[call]]);
      if (!texts) wrong(node, `${call}() needs one whole text, with {places} for what changes`);
      else if (call === "tn") {
        const many = args[2] && literals(args[2]);
        if (texts.length !== 1 || many?.length !== 1) wrong(node, "tn() needs both texts written out");
        else {
          const values = args[3];
          const there = given(values);
          add(node, countedKey(texts[0], many[0]), [], undefined);
          for (const place of there ? placesIn(texts[0] + many[0]) : [])
            if (place !== "n" && !there.includes(place)) wrong(node, `nothing is given for {${place}}`);
        }
      } else if (call === "tIn") {
        const context = literals(args[0]);
        if (context?.length !== 1) wrong(node, "tIn() needs its context written out");
        else for (const text of texts) add(node, `${text} @${context[0]}`, [text], args[2]);
      } else for (const text of texts) add(node, text, call === "k" ? [] : [text], args[1]);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return out;
}

/** The code without comments and without the module with its tests, and each string by its place. */
function rust(code) {
  const tests = code.search(/^#\[cfg\(test\)\]\n(pub(\([a-z]+\))? )?mod \w+ \{/m);
  const own = tests < 0 ? code : code.slice(0, tests);
  const strings = new Map();
  let out = "";
  for (let i = 0; i < own.length; ) {
    const rest = own.slice(i, i + 12);
    const raw = /^r(#*)"/.exec(rest);
    let end = i + 1;
    if (rest.startsWith("//")) {
      end = own.indexOf("\n", i);
      end = end < 0 ? own.length : end;
      i = end;
      continue;
    }
    if (raw && !/\w/.test(own[i - 1] ?? "")) {
      end = own.indexOf(`"${raw[1]}`, i + raw[0].length) + 1 + raw[1].length;
      strings.set(out.length, own.slice(i + raw[0].length, end - 1 - raw[1].length));
      out += `"${" ".repeat(end - i - 2)}"`;
    } else if (own[i] === '"') {
      while (own[end] !== '"') end += own[end] === "\\" ? 2 : 1;
      end += 1;
      strings.set(out.length, unescaped(own.slice(i + 1, end - 1)));
      out += `"${" ".repeat(end - i - 2)}"`;
    } else if (/^'(\\.[^']*|[^\\'])'/.test(rest)) {
      end = i + /^'(\\.[^']*|[^\\'])'/.exec(rest)[0].length;
      out += "' '".padEnd(end - i, " ");
    } else out += own[i];
    i = end;
  }
  return { code: out, strings };
}

const unescaped = (text) =>
  text
    .replace(/\\\r?\n\s*/g, "")
    .replace(/\\(u\{([0-9a-f]+)\}|.)/gi, (_, all, hex) =>
      hex ? String.fromCodePoint(parseInt(hex, 16)) : { n: "\n", t: "\t", r: "\r", 0: "\0" }[all] ?? all,
    );

/** What takes a text in Rust, and which of the arguments it is. */
const BACKEND = [
  [/\bsay!\(/g, 0],
  [/\bsay_n!\(/g, 1, "counted"],
  [/(?<![\w.])(?:k|word)\(/g, 0],
  [/\.t\(/g, 0],
];

export function fromRust(path, text) {
  const { code, strings } = rust(text);
  const out = { keys: [] };
  for (const [call, at, how] of BACKEND)
    for (const found of code.matchAll(call)) {
      const args = [];
      // The arguments, as the places where they start.
      let depth = 0;
      let i = found.index + found[0].length;
      let start = i;
      for (; depth >= 0 && i < code.length; i++) {
        if (code[i] === '"') i = code.indexOf('"', i + 1);
        else if ("([{".includes(code[i])) depth += 1;
        else if (")]}".includes(code[i])) depth -= 1;
        if ((depth === 0 && code[i] === ",") || depth < 0) {
          args.push(start + code.slice(start, i).search(/\S|$/));
          start = i + 1;
        }
      }
      const text = strings.get(args[at]);
      if (text === undefined || text === "") continue;
      const line = code.slice(0, found.index).split("\n").length;
      const key = how === "counted" ? countedKey(text, strings.get(args[2])) : text;
      out.keys.push({ key, path, line });
    }
  return out;
}

export function fromTypst(path, text) {
  const keys = text.split("\n").flatMap((line, at) => {
    const code = line.replace(/^\s*\/\/.*/, "");
    return [...code.matchAll(/\bword\("((?:[^"\\]|\\.)*)"\)/g)].map((found) => ({ key: unescaped(found[1]), path, line: at + 1 }));
  });
  return { keys };
}

/** All keys with where they're used, and what's wrong with the code. */
export function collect() {
  const keys = new Map();
  const problems = [];
  const take = (path, from) => {
    const found = from(relative(root, path).split(sep).join("/"), readFileSync(path, "utf8"));
    for (const { key, path, line } of found.keys.filter(({ key }) => isKey(key))) {
      if (!keys.has(key)) keys.set(key, []);
      keys.get(key).push(`${path}:${line}`);
    }
    problems.push(...(found.problems ?? []));
  };
  for (const path of files(frontend, isCode)) take(path, fromTypeScript);
  const app = join(root, "apps/desktop/src-tauri/src");
  for (const folder of [...["core", "data", "import"].map((crate) => join(root, "crates", crate, "src")), app]) {
    for (const path of files(folder, (path) => path.endsWith(".rs"))) take(path, fromRust);
  }
  for (const path of files(app, (path) => path.endsWith(".typ"))) take(path, fromTypst);
  return { keys, problems };
}
