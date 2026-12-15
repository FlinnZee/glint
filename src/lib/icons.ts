import { backend } from "./backend";

// One request per icon source for the life of the page. The backend caches too, this
// just keeps forty tiles from asking for the same picture at once.
const loaded = new Map<string, Promise<string | null>>();

export function iconFor(source: string): Promise<string | null> {
  let pending = loaded.get(source);
  if (!pending) {
    pending = backend.icon(source).catch(() => null);
    loaded.set(source, pending);
  }
  return pending;
}
