// node qa/rescue-probe.mjs [path to private T793 reference]
// Only the isolated local QA harness and public GV hooks are used.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';

const root = resolve(process.argv[2] ?? 'target/reference/lab-bCzJ63');
for (const [file, digest] of Object.entries({
  'index.html': 'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f',
  'harness.js': '3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6'
})) {
  assert.equal(createHash('sha256').update(readFileSync(resolve(root, file))).digest('hex'), digest);
}
const { withGame } = createRequire(import.meta.url)(resolve(root, 'harness.js'));

function exercise() {
  const rows = [];
  for (const [station, type, fleet, trigger, flag, target, ty, staffed] of [
    ['fire', 'fire', 'ladder', 'ignite', 'fire', 29, 38, true],
    ['police', 'police', 'police', 'igniteCrime', 'crime', 29, 38, true],
    ['ambulance', 'amb', 'ambulance', 'igniteSick', 'sick', 32, 36, true],
    ['fire', 'fire', 'ladder', 'ignite', 'fire', 28, 38, false]
  ]) {
    // Flush the real-time accumulator with the original eight-tick limit
    // before creating each fresh city (T411 L106218–21).
    GV.setSpeed(1);
    GV.advanceN(8, 1);
    GV.setSpeed(0);
    GV.setDiff(3);
    GV.setMapSize(72);
    GV.newWorldSeeded(777);
    GV.setSpeed(0);
    const street = 37;
    const base = 33;
    const y = street - 1;
    const failed = [];
    function build(id, x, row) {
      if (!GV.place(id, x, row)) failed.push([id, x, row]);
    }
    for (let x = 24; x <= 47; x++) {
      build('road', x, street);
      build('wpipe', x, street);
    }
    build('plant', 28, y);
    build('water', 29, y);
    build(station, base, y);
    // T495 scales all public occupations to the legacy public job pool.
    // Plain fire and police stations by themselves add no positions (L92875).
    const schools = staffed ? [25, 26, 27] : [];
    for (const x of schools) build('school', x, y);
    for (let x = 24; x <= 47; x++) {
      if (![...schools, 28, 29, base].includes(x)) build('zr', x, y);
      build('zr', x, street + 1);
    }
    GV.step(staffed ? 23 : 12);
    const kind = GV.tile(target, ty)?.bld?.k ?? 0;
    const route = GV.emergencyRoute455(type, target, ty);
    const traffic = () => GV.svcTrucks()[fleet].map(q => [
      q.x, q.y, q.tx, q.ty, q.pi, Math.round(q.p * 100), q.pathLen, q.caseIdx
    ]);
    GV.svcResponseReset();
    const lit = GV[trigger](target, ty);
    const active = () => !!GV.tile(target, ty)?.bld?.[flag];
    const step = (speed, n) => {
      GV.setSpeed(speed);
      GV.advanceN(0.05, n);
      GV.setSpeed(0);
      return traffic();
    };
    const report = {
      type, failed, kind, lit, staffed,
      crew: GV.t495().civic[station].staffedCrews,
      dist: route?.dist, start: route?.path?.[0], end: route?.path?.at(-1),
      dispatched: step(0, 1), quarter: step(1, 5), paused: step(0, 9),
      half: step(5, 1)
    };
    // Time in equivalent 50 ms game intervals. The 5x call is one actual
    // frame, so native service sample counts are recorded separately.
    let frame = 10;
    while (frame < 45 && active() && staffed) {
      step(1, 1);
      frame++;
      if (frame === 18) report.day = traffic();
    }
    report.finish = [frame, active(), traffic().length];
    report.sample = GV.svcResponseSample();
    report.dayEnd = GV.stats().day;
    rows.push(report);
  }
  return rows;
}
const probe = await withGame({ port: 8248, fresh: true }, ({ cdp }) =>
  cdp.evalJs('(' + exercise.toString() + ')()'));
assert(probe.ok, probe.fails.join(' / '));
console.log(JSON.stringify(probe.result));

const expected = [
  ['fire', 2765, 4, 65, 30, 34, 31, 37],
  ['police', 2765, 4, 60, 20, 16, 34, 0],
  ['amb', 2624, 1, 55, 0, 0, 10, 16],
];
assert.equal(probe.result.length, 4);
for (const [i, [type, target, dist, quarter, half, day, elapsed, samples]] of expected.entries()) {
  const r = probe.result[i];
  const vehicle = (step, pct) =>
    [[33-step, 37, 32-step, 37, step, pct, dist+1, target]];
  assert.equal(r.type, type);
  assert.deepEqual(r.failed, []);
  assert.equal(r.kind, 1);
  assert(r.lit && r.crew >= 1);
  assert.equal(r.dist, dist);
  assert.deepEqual(r.start, [33, 37]);
  assert.deepEqual(r.end, [33-dist, 37]);
  assert.deepEqual(r.dispatched, vehicle(0, 0));
  assert.deepEqual(r.quarter, vehicle(0, quarter));
  assert.deepEqual(r.paused, r.quarter);
  assert.deepEqual(r.half, dist === 1 ? [] : vehicle(1, half));
  if (dist > 1) assert.deepEqual(r.day, vehicle(2, day));
  assert.deepEqual(r.finish, [elapsed, false, 0]);
  if (samples) assert.deepEqual(r.sample[type], [samples]);
}
const empty = probe.result[3];
assert.deepEqual(empty.failed, []);
assert.equal(empty.crew, 0);
assert.equal(empty.dist, 5);
assert.deepEqual(empty.dispatched, []);
assert.deepEqual(empty.half, []);
assert.deepEqual(empty.finish, [10, true, 0]);
