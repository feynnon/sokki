import assert from "node:assert/strict";
import { screenChoiceText } from "./choice";

// A stand-in for i18next's t: the key, and the name where one is given.
const t = ((key: string, opts?: { name?: string }) =>
  opts?.name ? `${key}(${opts.name})` : key) as never;

// macOS's picker is open: the pill asks for the choice.
assert.equal(
  screenChoiceText({ picking: true, kind: null, name: null }, t),
  "meetingPill.choosing",
);
// A window, with its app's name (macOS 15.2+) and without (macOS 14).
assert.equal(
  screenChoiceText({ picking: false, kind: "window", name: "Chrome" }, t),
  "meetingPill.choiceWindowOf(Chrome)",
);
assert.equal(
  screenChoiceText({ picking: false, kind: "window", name: null }, t),
  "meetingPill.choiceWindow",
);
// An app shows its name, or "App".
assert.equal(
  screenChoiceText({ picking: false, kind: "application", name: "Zoom" }, t),
  "Zoom",
);
assert.equal(
  screenChoiceText({ picking: false, kind: "application", name: null }, t),
  "meetingPill.choiceApp",
);
assert.equal(
  screenChoiceText({ picking: false, kind: "display", name: null }, t),
  "meetingPill.choiceDisplay",
);
// The main display recorded without asking (macOS 13 and older): nothing.
assert.equal(
  screenChoiceText({ picking: false, kind: null, name: null }, t),
  null,
);
console.log("choice: ok");
