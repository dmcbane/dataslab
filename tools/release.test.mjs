// What only a release would find otherwise. See docs/dev-journal and .github/workflows/release.yml.
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { licenceOf, notesFor, versionIn, writeLicences } from "./release.mjs";

const at = (path) => new URL(`../${path}`, import.meta.url);
const read = (path) => readFileSync(at(path), "utf8");
const config = JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json"));
const minor = (version) => version.split(".").slice(0, 2).join(".");

test("the version has notes in the changelog", () => {
  const version = versionIn(read("Cargo.toml"));
  assert.match(version, /^\d+\.\d+\.\d+$/);
  assert.match(notesFor(read("CHANGELOG.md"), version), /^### /);
});

test("the notes are those of one version, and there have to be some", () => {
  const log = "# Changelog\n\n## [1.10.0] - 2027-01-02\n\n### Added\n\n- New\n\n## [1.1.0] - 2027-01-01\n\n- Old\n\n## [1.0.0] - 2027-01-01\n";
  assert.equal(notesFor(log, "1.10.0"), "### Added\n\n- New");
  assert.equal(notesFor(log, "1.1.0"), "- Old");
  assert.throws(() => notesFor(log, "1.1"), /1\.1 /);
  assert.throws(() => notesFor(log, "1.0.0"), /nothing/);
});

// `tauri build` refuses packages that don't fit each other.
test("the Tauri packages of npm and Rust have the same major and minor version", () => {
  const { packages } = JSON.parse(read("apps/desktop/package-lock.json"));
  const crates = Object.fromEntries(
    [...read("Cargo.lock").matchAll(/^name = "(tauri[\w-]*)"\nversion = "([^"]+)"/gm)].map(([, name, version]) => [name, version]),
  );
  const pairs = Object.keys(packages)
    .map((path) => /^node_modules\/@tauri-apps\/(api|plugin-.+)$/.exec(path)?.[1])
    .filter(Boolean)
    .map((name) => [name, name === "api" ? "tauri" : `tauri-${name}`]);
  assert.ok(pairs.length >= 2, `only ${pairs.length} found`);
  for (const [npm, crate] of pairs) {
    const ours = packages[`node_modules/@tauri-apps/${npm}`].version;
    assert.ok(crates[crate], `${crate} isn't in Cargo.lock`);
    assert.equal(minor(ours), minor(crates[crate]), `@tauri-apps/${npm} ${ours} and ${crate} ${crates[crate]}`);
  }
});

// For macOS the app needs icons of known sizes, and only a build there tells.
test("the icons are square, and there is one for each system", () => {
  const { icon } = config.bundle;
  const bytes = (name) => readFileSync(at(`apps/desktop/src-tauri/${name}`));
  assert.equal(bytes(icon.find((name) => name.endsWith(".icns"))).toString("latin1", 0, 4), "icns");
  assert.equal(bytes(icon.find((name) => name.endsWith(".ico"))).readUInt32LE(0), 0x10000);
  const pictures = icon.filter((name) => name.endsWith(".png"));
  assert.ok(pictures.length >= 3, `only ${pictures.length} found`);
  for (const name of pictures) {
    const [width, height] = [16, 20].map((offset) => bytes(name).readUInt32BE(offset));
    assert.equal(width, height, name);
    const said = /(\d+)x\d+(@2x)?\.png$/.exec(name);
    if (said) assert.equal(width, said[1] * (said[2] ? 2 : 1), name);
  }
});

test("a Mac gets a signature without a certificate", () => {
  // With none at all, macOS calls the app damaged, and offers no way to open it.
  assert.equal(config.bundle.macOS.signingIdentity, "-");
});

test("the installers hold the licences", () => {
  const { resources } = JSON.parse(read("apps/desktop/src-tauri/tauri.installers.conf.json")).bundle;
  assert.deepEqual(resources, { "../../../target/licences/": "licences/" });
  const folder = mkdtempSync(join(tmpdir(), "licences-"));
  try {
    writeLicences(folder);
    const text = (name) => readFileSync(join(folder, name), "utf8");
    assert.deepEqual(readdirSync(folder).sort(), [
      "Dataslab-Apache-2.0.txt", "Dataslab-MIT.txt", "Font-Noto-Sans.txt", "Font-OpenDyslexic.txt", "Game-content.md", "Libraries.txt", "Pictures.md", "READ-ME.txt",
    ]);
    assert.match(text("Game-content.md"), /Kevin Crawford/);
    assert.match(text("Font-Noto-Sans.txt"), /SIL OPEN FONT LICENSE/i);
    assert.match(text("Font-OpenDyslexic.txt"), /SIL OPEN FONT LICENSE/i);
    const libraries = text("Libraries.txt");
    // One of Rust, one only for Windows, one only for macOS, one of the screens, and one without a file of its own.
    for (const name of ["typst", "webview2-com", "objc2", "react-dom", "dlopen2"]) assert.match(libraries, new RegExp(`^${name} \\d`, "m"), name);
    // Not those that only build or test it, and not its own parts.
    for (const name of ["typescript", "vite", "ts-rs", "dataslab-core"]) assert.doesNotMatch(libraries, new RegExp(`^${name} \\d`, "m"), name);
    assert.match(libraries, /Mozilla Public License/);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("a library without a licence isn't passed over", () => {
  const plain = { name: "odd", version: "1.0.0", authors: ["Somebody"], texts: [] };
  const standard = { apache: "Apache text", mozilla: "Mozilla text" };
  assert.throws(() => licenceOf({ ...plain, licence: null }, standard), /odd 1\.0\.0/);
  assert.throws(() => licenceOf({ ...plain, licence: "BSD-3-Clause" }, standard), /odd 1\.0\.0/);
  assert.deepEqual(licenceOf({ ...plain, licence: "BSD-3-Clause", texts: ["Its own"] }, standard), ["Its own"]);
  assert.deepEqual(licenceOf({ ...plain, licence: "MIT OR Apache-2.0" }, standard), ["Apache text"]);
  assert.deepEqual(licenceOf({ ...plain, licence: "MPL-2.0" }, standard), ["Mozilla text"]);
  assert.match(licenceOf({ ...plain, licence: "MIT" }, standard)[0], /Copyright \(c\) Somebody/);
  // Both count, so one text isn't enough.
  assert.throws(() => licenceOf({ ...plain, licence: "Apache-2.0 AND BSD-3-Clause" }, standard), /odd 1\.0\.0/);
});

test("only GitHub's own actions touch what people download", () => {
  const used = [...read(".github/workflows/release.yml").matchAll(/uses: (\S+)/g)].map(([, name]) => name);
  assert.ok(used.length >= 5);
  for (const name of used) assert.match(name, /^actions\//);
});

test("nobody but the last job can write, and it only makes drafts", () => {
  const workflow = read(".github/workflows/release.yml");
  assert.equal(workflow.match(/contents: write/g).length, 1);
  assert.match(workflow, /gh release create .*--draft/);
  assert.ok(existsSync(at("apps/desktop/src-tauri/tauri.installers.conf.json")));
});
