// Compares the language files with what the components actually ask for.
// Run with `npm run locales`. Exits with 1 when a language is missing a string.

import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../src", import.meta.url));
const localeFolder = join(root, "locales");

function walk(folder) {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) return path === localeFolder ? [] : walk(path);
    return /\.(svelte|ts)$/.test(name) ? [path] : [];
  });
}

const literal = String.raw`"((?:[^"\\]|\\.)*)"|'((?:[^'\\]|\\.)*)'`;
const called = new RegExp(String.raw`\bt\(\s*(?:${literal})`, "g");
// Lists of things whose text reaches `t` through a variable: `t(widget.name)` and the like.
const listed = {
  "widgets/registry.ts": /\b(?:name|hint): "([^"]+)"/g,
  "lib/weather.ts": /\blabel: "([^"]+)"/g,
  "panels/PowerRow.svelte": /\blabel: "([^"]+)"/g,
  "panels/ControlCenter.svelte": /\blabel: "([^"]+)"/g,
  "settings/Settings.svelte": /\b(?:label|name): "([^"]+)"/g,
};
// the name of the default accent colour is the name of the app
const untranslated = new Set(["Glint"]);

const wanted = new Map();
let everything = "";
for (const path of walk(root)) {
  const text = readFileSync(path, "utf8");
  const file = relative(root, path).replaceAll("\\", "/");
  everything += text;
  for (const match of text.matchAll(called)) wanted.set(match[1] ?? match[2], file);
  for (const match of text.matchAll(listed[file] ?? /$^/g)) {
    if (!untranslated.has(match[1])) wanted.set(match[1], file);
  }
}

let missing = 0;
for (const name of readdirSync(localeFolder)) {
  const text = readFileSync(join(localeFolder, name), "utf8");
  const have = new Set([...text.matchAll(/^\s*"((?:[^"\\]|\\.)*)":/gm)].map((match) => match[1]));

  for (const [key, file] of wanted) {
    if (have.has(key)) continue;
    missing += 1;
    console.log(`${name}: missing "${key}" (${file})`);
  }
  for (const key of have) {
    if (!everything.includes(`"${key}"`) && !everything.includes(`'${key}'`)) console.log(`${name}: nothing uses "${key}"`);
  }
}

console.log(missing === 0 ? `${wanted.size} strings, every language has them all.` : `${missing} missing.`);
process.exit(missing === 0 ? 0 : 1);
