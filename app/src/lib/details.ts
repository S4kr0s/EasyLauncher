import { api, type Details } from "./api";

const previews = new Map<string, { revision: number; expires: number; result: Promise<Details> }>();

export function preview(url: string, revision: number) {
  const c = previews.get(url);
  if (c && c.revision === revision && c.expires > Date.now()) return c.result;
  const result = api.details(url);
  if (previews.size >= 16) previews.clear();
  previews.set(url, { revision, expires: Date.now() + 30_000, result });
  result.catch(() => { if (previews.get(url)?.result === result) previews.delete(url); });
  return result;
}
