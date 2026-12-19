import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const appSource = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");

test("configuration tabs keep bounded scrolling in the resizable window", () => {
  assert.match(
    appSource,
    /className="min-h-0 flex-1 overflow-hidden !gap-0"/,
    "the tab shell must be allowed to shrink at the minimum window height",
  );

  for (const value of ["parametres", "profils", "diagnostic"]) {
    const content = new RegExp(
      `value="${value}"[\\s\\S]*?className="[^"]*min-h-0[^"]*flex-1[^"]*overflow-y-auto[^"]*"`,
    );
    assert.match(appSource, content, `${value} must own vertical scrolling`);
  }

  assert.match(
    appSource,
    /value="statistiques"[\s\S]*?grid h-full min-h-0[\s\S]*?overflow-y-auto[\s\S]*?overflow-y-auto/,
    "the Statistics roster and comparison canvas must scroll independently",
  );
});
