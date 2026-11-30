#!/usr/bin/env node
// Verifies Tauri updater signatures (minisign, Ed25519) without extra tools, so
// every CI runner can check what it built. Both the signature and the public key
// may be given as Tauri writes them (base64 of the minisign file) or as plain files.
//
//   node scripts/verify-minisign.mjs --pubkey key.pub file [file ...]   (expects file.sig)
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** The minisign file text, whether given directly or base64-encoded. */
function minisignText(raw) {
  const t = raw.trim();
  if (t.startsWith("untrusted comment:")) return t;
  const d = Buffer.from(t, "base64").toString("utf8");
  if (!d.startsWith("untrusted comment:")) throw new Error("not a minisign file");
  return d.trim();
}

export function parsePubkey(raw) {
  const lines = minisignText(raw).split("\n");
  const b = Buffer.from(lines[1].trim(), "base64");
  if (b.length !== 42 || b.subarray(0, 2).toString() !== "Ed") throw new Error("not an Ed25519 minisign public key");
  return { keyId: b.subarray(2, 10), key: b.subarray(10) };
}

export function parseSignature(raw) {
  const lines = minisignText(raw).split("\n").map((l) => l.trim());
  const b = Buffer.from(lines[1], "base64");
  const alg = b.subarray(0, 2).toString();
  if (b.length !== 74 || (alg !== "Ed" && alg !== "ED")) throw new Error("not an Ed25519 minisign signature");
  const trusted = lines[2]?.startsWith("trusted comment: ") ? lines[2].slice("trusted comment: ".length) : null;
  const global = lines[3] ? Buffer.from(lines[3], "base64") : null;
  return { prehashed: alg === "ED", keyId: b.subarray(2, 10), sig: b.subarray(10), trusted, global };
}

function ed25519(pk) {
  // SPKI wrapper for a raw 32-byte Ed25519 key.
  const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), pk]);
  return createPublicKey({ key: der, format: "der", type: "spki" });
}

/** Throws unless `data` is signed by `pubkeyRaw`, including the trusted comment. */
export function verifyData(data, sigRaw, pubkeyRaw) {
  const pub = parsePubkey(pubkeyRaw);
  const s = parseSignature(sigRaw);
  if (!s.keyId.equals(pub.keyId)) throw new Error("signed with a different key");
  const key = ed25519(pub.key);
  const msg = s.prehashed ? createHash("blake2b512").update(data).digest() : data;
  if (!verify(null, msg, key, s.sig)) throw new Error("signature does not match the file");
  if (s.trusted === null || !s.global) throw new Error("signature has no trusted comment");
  if (!verify(null, Buffer.concat([s.sig, Buffer.from(s.trusted)]), key, s.global)) throw new Error("trusted comment signature does not match");
  return s.trusted;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const a = process.argv.slice(2);
  const i = a.indexOf("--pubkey");
  if (i < 0 || a.length < i + 3) {
    console.error("usage: verify-minisign.mjs --pubkey key.pub file [file ...]");
    process.exit(2);
  }
  const pub = readFileSync(a[i + 1], "utf8");
  const files = a.filter((_, j) => j !== i && j !== i + 1);
  let bad = 0;
  for (const f of files) {
    try {
      verifyData(readFileSync(f), readFileSync(`${f}.sig`, "utf8"), pub);
      console.log(`ok ${f}`);
    } catch (e) {
      console.error(`BAD ${f}: ${e.message}`);
      bad++;
    }
  }
  process.exit(bad ? 1 : 0);
}
