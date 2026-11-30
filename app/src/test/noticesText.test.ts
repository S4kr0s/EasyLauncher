// @vitest-environment node
import { describe, expect, it } from "vitest";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { licenseText } from "../../notices-text";

const spdx = "SPDXVersion: SPDX-2.1\nPackageName: tauri\nPackageCopyrightText: 2019-2022, The Tauri Programme in the Commons Conservancy";

describe("npm license texts", () => {
  it("a package with only SPDX metadata gets its code's copyright and the MIT text", () => {
    const dir = mkdtempSync(join(tmpdir(), "notices "));
    mkdirSync(join(dir, "dist-js"));
    writeFileSync(join(dir, "dist-js", "index.js"), "// Copyright 2019-2023 Tauri Programme within The Commons Conservancy\n// SPDX-License-Identifier: MIT\n");
    const text = licenseText({ name: "@tauri-apps/plugin-x", license: "MIT OR Apache-2.0", licenseText: spdx }, () => dir);
    expect(text).toContain("Copyright 2019-2023 Tauri Programme within The Commons Conservancy");
    expect(text).toContain("Permission is hereby granted, free of charge");
    expect(text).not.toContain("SPDXVersion");
  });

  it("a real license text stays as it is", () => {
    expect(licenseText({ name: "x", license: "MIT", licenseText: "  Copyright (c) X\n\nPermission ...  " })).toBe("Copyright (c) X\n\nPermission ...");
  });

  it("the committed notices carry no SPDX metadata in place of a license", () => {
    const notices = readFileSync(join(__dirname, "..", "..", "..", "THIRD_PARTY_NOTICES.md"), "utf8");
    expect(notices.length).toBeGreaterThan(1000);
    expect(notices).not.toContain("SPDXVersion:");
  });
});
