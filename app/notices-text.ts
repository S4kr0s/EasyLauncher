// The license text About shows for an npm package. Some packages (Tauri's plugins) ship only an SPDX
// metadata file as their "license", with an older copyright than their code: for those, the copyright
// from the bundled code itself and the MIT text, which their MIT OR Apache-2.0 license lets us use.
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// The app's own node_modules (Tauri's plugins don't export their package.json, so no require.resolve).
const modules = join(dirname(fileURLToPath(import.meta.url)), "node_modules");

export const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

type Dep = { name?: string | null; license?: string | null; licenseText?: string | null };

/** The copyright lines in a package's bundled JavaScript (dist-js, dist or the package root). */
export function codeCopyrights(dir: string): string[] {
  const found = new Set<string>();
  for (const sub of ["dist-js", "dist", "."]) {
    let files: string[] = [];
    try {
      files = readdirSync(join(dir, sub)).filter((f) => /\.(m?js|cjs)$/.test(f));
    } catch {
      continue;
    }
    for (const f of files)
      for (const m of readFileSync(join(dir, sub, f), "utf8").matchAll(/^\s*(?:\/\/|\*)\s*(Copyright\b.+?)\s*$/gm)) found.add(m[1]);
  }
  return [...found];
}

export function licenseText(d: Dep, packageDir?: (name: string) => string): string {
  const text = (d.licenseText ?? "").trim();
  if (!text.startsWith("SPDXVersion:")) return text;
  if (!/\bMIT\b/.test(d.license ?? "")) throw new Error(`${d.name}: only SPDX metadata and no MIT option (${d.license})`);
  const dir = (packageDir ?? ((n) => join(modules, n)))(String(d.name));
  const copyright = codeCopyrights(dir);
  if (!copyright.length) throw new Error(`${d.name}: no copyright line in its code`);
  return `${copyright.join("\n")}\n\nUsed under the MIT license (the package is MIT OR Apache-2.0):\n\n${MIT}`;
}
