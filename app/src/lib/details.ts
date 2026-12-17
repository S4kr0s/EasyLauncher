import { api, type Details } from "./api";

// Sidebar previews alone may be stale. Play and Update always verify against disk.
const previews = new Map<string, { revision: number; expires: number; result: Promise<Details> }>();

export function preview(url: string, revision: number) {
  const cached = previews.get(url);
  if (cached && cached.revision === revision && cached.expires > Date.now()) return cached.result;
  const result = api.details(url);
  if (previews.size >= 16) previews.clear();
  previews.set(url, { revision, expires: Date.now() + 30_000, result });
  result.catch(() => {
    if (previews.get(url)?.result === result) previews.delete(url);
  });
  return result;
}
