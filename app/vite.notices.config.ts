// Only for scripts/notices.sh: builds the UI once more into a temp dir and
// writes the licenses of the npm packages that end up in the bundle.
import { defineConfig, mergeConfig } from "vite";
import license from "rollup-plugin-license";
import base from "./vite.config.ts";
import { licenseText } from "./notices-text.ts";

const out = process.env.NOTICES_OUT;
if (!out) throw new Error("NOTICES_OUT is not set");

export default defineConfig((env) =>
  mergeConfig(typeof base === "function" ? base(env) : base, {
    plugins: [
      license({
        thirdParty: {
          includePrivate: false,
          output: {
            file: out,
            template(deps) {
              const rows = [...deps].sort((a, b) => String(a.name).localeCompare(String(b.name)));
              return (
                "## npm packages\n\n" +
                rows
                  .map((d) => `### ${d.name} ${d.version}\n\nLicense: ${d.license ?? "unknown"}\n\n\`\`\`\n${licenseText(d)}\n\`\`\`\n`)
                  .join("\n")
              );
            },
          },
        },
      }),
    ],
  }),
);
