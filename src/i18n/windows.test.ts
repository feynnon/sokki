import assert from "node:assert/strict";
import { forWindows, pcText } from "./windows";

assert.equal(
  pcText("Everything can run locally on your Mac."),
  "Everything can run locally on your PC.",
);
assert.equal(
  pcText("Auf Wunsch läuft alles lokal auf deinem Mac."),
  "Auf Wunsch läuft alles lokal auf deinem PC.",
);
assert.equal(
  pcText("Sokki can't read your Mac's calendar yet."),
  "Sokki can't read your PC's calendar yet.",
);
assert.equal(
  pcText("Chceš-li, vše běží lokálně na tvém Macu."),
  "Chceš-li, vše běží lokálně na tvém PC.",
);
assert.equal(
  pcText("İstersen her şey Mac'inde yerel çalışır."),
  "İstersen her şey PC'inde yerel çalışır.",
);
assert.equal(
  pcText("ご希望なら、すべて Mac 上で処理できます。"),
  "ご希望なら、すべて PC 上で処理できます。",
);
assert.equal(pcText("Two Macs"), "Two PCs");
// Names that only start with "Mac" stay.
assert.equal(
  pcText("macOS 14, MacBook, Machine"),
  "macOS 14, MacBook, Machine",
);
assert.deepEqual(forWindows({ a: "On this Mac", b: { c: ["Mac", 1] } }), {
  a: "On this PC",
  b: { c: ["PC", 1] },
});

console.log("windows texts: all assertions passed");
