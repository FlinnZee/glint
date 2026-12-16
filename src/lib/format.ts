import { locale, t } from "./i18n";

export function clock(now: Date, twentyFour: boolean, seconds: boolean): string {
  return new Intl.DateTimeFormat(locale(), {
    hour: "2-digit",
    minute: "2-digit",
    second: seconds ? "2-digit" : undefined,
    hour12: !twentyFour,
  }).format(now);
}

export function shortDate(now: Date): string {
  return new Intl.DateTimeFormat(locale(), { weekday: "short", day: "numeric", month: "short" }).format(now);
}

export function longDate(now: Date): string {
  return new Intl.DateTimeFormat(locale(), { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(now);
}

export function monthTitle(month: Date): string {
  return new Intl.DateTimeFormat(locale(), { month: "long", year: "numeric" }).format(month);
}

/** 0 = Sunday. Most of the world starts the week on Monday, so that is the fallback. */
export function firstWeekday(): number {
  try {
    const info = new Intl.Locale(locale()) as Intl.Locale & {
      weekInfo?: { firstDay: number };
      getWeekInfo?: () => { firstDay: number };
    };
    const first = (info.getWeekInfo?.() ?? info.weekInfo)?.firstDay;
    if (typeof first === "number") return first % 7;
  } catch {
    // older runtimes
  }
  return 1;
}

export function weekdayNames(first: number): string[] {
  const format = new Intl.DateTimeFormat(locale(), { weekday: "short" });
  // 2023-01-01 was a Sunday
  return Array.from({ length: 7 }, (_, i) => format.format(new Date(2023, 0, 1 + ((first + i) % 7))));
}

export function uptime(minutes: number): string {
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  const mins = minutes % 60;
  if (days > 0) return t("{days} d {hours} h", { days, hours });
  if (hours > 0) return t("{hours} h {minutes} min", { hours, minutes: mins });
  return t("{minutes} min", { minutes: mins });
}

/**
 * Ranks `name` against what was typed. Higher is better, 0 means no match.
 * Start of the name beats start of a word, which beats anywhere, which beats letters
 * merely appearing in order.
 */
export function match(name: string, query: string): number {
  const text = name.toLowerCase();
  const q = query.trim().toLowerCase();
  if (!q) return 1;
  if (text.startsWith(q)) return 100 - text.length * 0.01;
  const at = text.indexOf(q);
  if (at > 0) return (/[\s\-_.]/.test(text[at - 1]) ? 80 : 60) - at * 0.1;

  let from = 0;
  for (const letter of q.replace(/\s+/g, "")) {
    from = text.indexOf(letter, from);
    if (from < 0) return 0;
    from += 1;
  }
  return 20 - text.length * 0.01;
}

/** `3 h 12 min` from a number of seconds. */
export function span(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  if (hours > 0) return t("{hours} h {minutes} min", { hours, minutes: minutes % 60 });
  return t("{minutes} min", { minutes });
}

export function bytes(count: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = count;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 100 || unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

export function weekday(isoDate: string): string {
  const [year, month, day] = isoDate.split("-").map(Number);
  return new Intl.DateTimeFormat(locale(), { weekday: "short" }).format(new Date(year, month - 1, day));
}

/** `2026-03-09` in local time. `toISOString` would give the UTC date, a day off near midnight. */
export function isoDate(date: Date): string {
  const two = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}
