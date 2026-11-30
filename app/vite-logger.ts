import { createLogger, type Logger } from "vite";

// Every Vite warning (resolver externalizations, Rollup warnings, chunk sizes) is printed with a
// "warning: vite:" prefix, so scripts/build-warnings.mjs counts it in the packaged-build gate.
export function taggedLogger(base: Logger = createLogger()): Logger {
  // Vite often starts a warning with a blank line: tag the first line that has text.
  const tag = (msg: string) => msg.replace(/^(\s*)(\S)/, (_, space, first) => `${space}warning: vite: ${first}`);
  return { ...base, warn: (msg, opts) => base.warn(tag(msg), opts), warnOnce: (msg, opts) => base.warnOnce(tag(msg), opts) };
}
