// Every string the interface shows goes through `t`. The English text is the key, so
// the components stay readable and a missing translation falls back to something sane.
//
// Adding a language is one file in src/locales and one line in `languages` below.

import ar from "../locales/ar";
import de from "../locales/de";
import es from "../locales/es";
import fr from "../locales/fr";
import { dock } from "./state.svelte";

export interface Language {
  id: string;
  /** In the language itself, so it can be found by somebody who reads nothing else. */
  name: string;
  /** Written from right to left: the whole interface is mirrored. */
  rtl?: boolean;
}

export const languages: Language[] = [
  { id: "en", name: "English" },
  { id: "ar", name: "العربية", rtl: true },
  { id: "de", name: "Deutsch" },
  { id: "es", name: "Español" },
  { id: "fr", name: "Français" },
];

const tables: Record<string, Record<string, string>> = { ar, de, es, fr };

function primary(tag: string): string {
  return tag.split("-")[0].toLowerCase();
}

/** The language in use: the one picked in settings, or the one Windows runs in. */
export function language(): Language {
  const wanted = dock.settings.language;
  const id = wanted === "system" ? primary(navigator.language) : wanted;
  return languages.find((entry) => entry.id === id) ?? languages[0];
}

/**
 * What dates and numbers are formatted with. The region Windows is set to is kept
 * where it fits the language, so a German speaker in Austria still gets Austrian dates.
 */
export function locale(): string {
  const system = navigator.language;
  const wanted = dock.settings.language;
  const base = wanted === "system" || primary(system) === wanted ? system : wanted;
  try {
    // The month grid is built on the Gregorian calendar and the clock on western
    // digits, so both are pinned whatever the region would pick by itself.
    return new Intl.Locale(base, { calendar: "gregory", numberingSystem: "latn" }).toString();
  } catch {
    return base;
  }
}

type Values = Record<string, string | number>;

function fill(text: string, values?: Values): string {
  if (!values) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in values ? String(values[name]) : whole));
}

export function t(text: string, values?: Values): string {
  return fill(tables[language().id]?.[text] ?? text, values);
}
