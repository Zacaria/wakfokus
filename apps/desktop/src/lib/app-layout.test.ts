import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");

test("configuration tabs scroll inside the fixed-height window", () => {
  assert.match(
    appSource,
    /className="min-h-0 flex-1 overflow-hidden"/,
    "the tab shell must be allowed to shrink inside the 620px window",
  );

  for (const value of ["settings", "profiles", "aux"]) {
    const content = new RegExp(
      `value="${value}"[\\s\\S]*?className="[^"]*min-h-0[^"]*flex-1[^"]*overflow-y-auto[^"]*"`,
    );
    assert.match(appSource, content, `${value} must own vertical scrolling`);
  }
});
