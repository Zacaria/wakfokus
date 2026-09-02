import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const config = JSON.parse(
  readFileSync(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);
const mainSource = readFileSync(
  new URL("../../src-tauri/src/main.rs", import.meta.url),
  "utf8",
);

test("the shell scope only permits supported permission-settings links", () => {
  const openScope = config.tauri.allowlist.shell.open;
  assert.equal(typeof openScope, "string");

  const allowed = new RegExp(openScope);
  assert.match(
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenRecording",
    allowed,
  );
  assert.match(
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
    allowed,
  );
  assert.doesNotMatch("x-apple.systempreferences:com.apple.Terminal", allowed);
});

test("startup checks permissions without requesting another macOS prompt", () => {
  const startupPermissionSection = mainSource.slice(
    0,
    mainSource.indexOf("let args: Vec<String>"),
  );
  assert.doesNotMatch(
    startupPermissionSection,
    /ensure_screen_capture_permission\(\);/,
  );
  assert.doesNotMatch(
    startupPermissionSection,
    /ensure_accessibility_permission\(\);/,
  );
});

test("the permission button requests access before opening System Settings", () => {
  assert.match(mainSource, /ensure_screen_capture_permission\(\);/);
  assert.match(mainSource, /ensure_accessibility_permission\(\);/);
});

test("release bundles use a stable macOS signing identity", () => {
  assert.match(
    config.tauri.bundle.macOS.signingIdentity,
    /^Developer ID Application:/,
  );
});
