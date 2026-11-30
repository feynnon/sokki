import assert from "node:assert/strict";
import { HOVER_GRACE_MS, HoverTimer } from "./hoverTimer";

// Runs out after its time.
let t = new HoverTimer(5000, 0);
assert.equal(t.expired(4999), false);
assert.equal(t.expired(5000), true);

// Stands still while held: an hour under the mouse, still 3 s left.
t = new HoverTimer(5000, 0);
t.hold(2000);
assert.equal(t.expired(3_600_000), false);
assert.equal(t.left(3_600_000), 3000);

// Goes on with the time it had left.
t.release(10_000);
assert.equal(t.left(10_000), 3000);
assert.equal(t.expired(12_999), false);
assert.equal(t.expired(13_000), true);

// Leaves at least the grace.
t = new HoverTimer(5000, 0);
t.hold(4800);
t.release(8000);
assert.equal(t.left(8000), HOVER_GRACE_MS);
assert.equal(t.expired(8000 + HOVER_GRACE_MS), true);

// Holding or releasing twice counts once.
t = new HoverTimer(5000, 0);
t.hold(1000);
t.hold(2000);
assert.equal(t.left(2000), 4000);
t.release(3000);
t.release(4000);
assert.equal(t.left(4000), 3000);

// The status a bar draws.
t = new HoverTimer(5000, 0);
t.hold(1500);
assert.deepEqual(t.status(1500), { held: true, left_ms: 3500, total_ms: 5000 });

console.log("hoverTimer: ok");
