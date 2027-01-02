// What a release needs besides the app:
//   node tools/release.mjs check v1.2.3      Fails unless the tag is the version in Cargo.toml
//   node tools/release.mjs notes             Prints the changelog of this version
//   node tools/release.mjs licences FOLDER   Writes the licences that go into the installers
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (path) => readFileSync(join(root, path), "utf8");

export function versionIn(cargo) {
  const version = /^\[workspace\.package\]\r?\nversion = "([^"]+)"/m.exec(cargo)?.[1];
  if (!version) throw new Error("Cargo.toml has no version");
  return version;
}

export function notesFor(changelog, version) {
  const part = changelog.split(/^## /m).find((part) => part.startsWith(`[${version}]`));
  if (part === undefined) throw new Error(`${version} isn't in the changelog`);
  const notes = part.slice(part.indexOf("\n")).trim();
  if (notes === "") throw new Error(`The changelog says nothing about ${version}`);
  return notes;
}

const isLicence = (name) => /^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(name) && !/\.(rs|js|json|toml)$/i.test(name);
const textsIn = (folder) =>
  readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && isLicence(entry.name))
    .map((entry) => readFileSync(join(folder, entry.name), "utf8").replaceAll("\r\n", "\n").trim())
    .filter(Boolean);

const mit = (holder) => `MIT License\n\nCopyright (c) ${holder}\n\n${read("LICENSE-MIT").replaceAll("\r\n", "\n").split("\n\n").slice(2).join("\n\n").trim()}`;

/** The texts that go with a library. Some come without a file, and only name their licence. */
export function licenceOf({ name, version, licence, authors, texts }, standard) {
  if (texts.length > 0) return texts;
  const one = !/\bAND\b/.test(licence ?? "");
  const choices = (licence ?? "").split(/\s+OR\s+|\s*\/\s*/).map((choice) => choice.replace(/[()]/g, "").trim());
  if (one && choices.includes("Apache-2.0")) return [standard.apache];
  if (one && choices.includes("MIT")) return [mit(authors.join(", ") || `the authors of ${name}`)];
  if (one && choices.includes("MPL-2.0")) return [standard.mozilla];
  if (one && choices.includes("0BSD")) return [`${name} is under ${licence}, which asks for no notice.`];
  throw new Error(`${name} ${version} has no text for its licence: ${licence}`);
}

/** Everything that ends up in the app on any system, without what only builds or tests it. */
function crates() {
  const { packages, resolve } = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 }),
  );
  const byId = new Map(packages.map((crate) => [crate.id, crate]));
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const used = new Set();
  const open = [packages.find((crate) => crate.name === "dataslab-desktop").id];
  while (open.length > 0) {
    const id = open.pop();
    if (used.has(id)) continue;
    used.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps) if (dep_kinds.some(({ kind }) => kind === null)) open.push(pkg);
  }
  const found = [...used].map((id) => byId.get(id)).filter((crate) => crate.source !== null);
  const texts = new Map(found.map((crate) => [crate, textsIn(dirname(crate.manifest_path))]));
  return found.map((crate) => ({
    name: crate.name,
    version: crate.version,
    licence: crate.license,
    authors: crate.authors,
    source: crate.repository ?? `https://crates.io/crates/${crate.name}`,
    // Parts of one project often leave the file to another part.
    texts: texts.get(crate).length > 0 || !crate.repository
      ? texts.get(crate)
      : (texts.get(found.find((other) => other.repository === crate.repository && other.license === crate.license && texts.get(other).length > 0)) ?? []),
  }));
}

function packages() {
  const { packages } = JSON.parse(read("apps/desktop/package-lock.json"));
  return Object.entries(packages)
    .filter(([path, { dev, optional }]) => path !== "" && !dev && !optional)
    .map(([path, { version, license }]) => {
      const name = path.split("node_modules/").at(-1);
      return { name, version, licence: license, authors: [], source: `https://www.npmjs.com/package/${name}`, texts: textsIn(join(root, "apps/desktop", path)) };
    });
}

function libraries() {
  const all = [...crates(), ...packages()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.version < b.version ? -1 : 1));
  const mozilla = all.filter(({ licence }) => licence === "MPL-2.0").flatMap(({ texts }) => texts)[0];
  const standard = { apache: read("LICENSE-APACHE").trim(), mozilla };
  const users = new Map();
  for (const library of all) {
    for (const text of licenceOf(library, standard)) users.set(text, [...(users.get(text) ?? []), library]);
  }
  const list = all.map(({ name, version, licence, source }) => `${name} ${version}\n    ${licence}, ${source}`);
  const texts = [...users].map(([text, by]) => `${"=".repeat(80)}\n${by.map(({ name, version }) => `${name} ${version}`).join(", ")}\n${"=".repeat(80)}\n\n${text}`);
  return `Libraries in Dataslab, for all systems. Each has its source where the list says.\n\n${list.join("\n")}\n\n${texts.join("\n\n")}\n`;
}

export function writeLicences(folder) {
  mkdirSync(folder, { recursive: true });
  for (const [from, to] of [
    ["LICENSE-MIT", "Dataslab-MIT.txt"],
    ["LICENSE-APACHE", "Dataslab-Apache-2.0.txt"],
    ["content/LICENSE.md", "Game-content.md"],
    ["docs/images/LICENSE.md", "Pictures.md"],
    ["apps/desktop/src-tauri/fonts/OFL.txt", "Font-Noto-Sans.txt"],
    ["apps/desktop/src/fonts/OFL.txt", "Font-OpenDyslexic.txt"],
  ]) copyFileSync(join(root, from), join(folder, to));
  writeFileSync(
    join(folder, "READ-ME.txt"),
    "Dataslab's own code is under the MIT or the Apache 2.0 licence, whichever you like.\nThe game content, the pictures, the fonts and the libraries have their own, each in a file here.\n",
  );
  writeFileSync(join(folder, "Libraries.txt"), libraries());
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [command, argument] = process.argv.slice(2);
  const version = versionIn(read("Cargo.toml"));
  if (command === "check" && argument) {
    if (argument !== `v${version}`) throw new Error(`The tag is ${argument}, but Cargo.toml says ${version}`);
    notesFor(read("CHANGELOG.md"), version);
  } else if (command === "notes") console.log(notesFor(read("CHANGELOG.md"), version));
  else if (command === "licences" && argument) writeLicences(argument);
  else throw new Error("Use it with: check TAG, notes, or licences FOLDER");
}
