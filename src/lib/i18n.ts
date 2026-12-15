// Every string the interface shows goes through `t`. The English text is the key, so
// the components stay readable and a missing translation falls back to something sane.

type Values = Record<string, string | number>;

function fill(text: string, values?: Values): string {
  if (!values) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => (name in values ? String(values[name]) : whole));
}

export function t(text: string, values?: Values): string {
  return fill(text, values);
}
