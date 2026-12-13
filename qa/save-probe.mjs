// Run against the verified T793 checkout. A disposable browser profile
// owns slot 3. Retain one raw D7 payload and a compact D7–60 trace in
// the ignored reference directory. Never print the localStorage value.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { existsSync, lstatSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const output = resolve('target/reference/lab-t793-seed777-day7.json');
const traceOutput = resolve('target/reference/lab-t793-seed777-closes.json');
assert(readFileSync('.gitignore', 'utf8').split(/\r?\n/).includes('/target/'));
assert.equal(realpathSync('target/reference'), resolve(realpathSync('.'), 'target/reference'));
for (const path of [output, traceOutput]) {
  if (!existsSync(path)) continue;
  const old = lstatSync(path);
  assert(old.isFile() && old.nlink === 1);
}
const base = resolve(process.argv[2] || 'target/reference/lab-bCzJ63');
for (const [name, expected] of [
  ['index.html', 'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f'],
  ['harness.js', '3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6']
]) {
  assert.equal(createHash('sha256').update(readFileSync(resolve(base, name))).digest('hex'), expected);
}
const { withGame } = createRequire(import.meta.url)(resolve(base, 'harness.js'));
function probe() {
  if (localStorage.getItem('glimmerville.v1.slot') !== '3') throw Error('Wrong QA slot');
  GV.setSpeed(0);
  GV.setDiff(1);
  GV.setMapSize(72);
  GV.newWorldSeeded(777);
  GV.setSpeed(0);
  for (let x = 24; x <= 36; ++x) GV.place('road', x, 37);
  for (const x of [25, 35]) GV.place('bus', x, 37);
  GV.setBusRoute(1, [[25,37],[35,37]]);
  GV.step(4);
  GV.policyApply504('insurance', true);
  GV.step(2);
  function check() {
    GV.save();
    const data = JSON.parse(localStorage.getItem('glimmerville.v1.s3'));
    const p = data.p504?.programs.find(q => q.key === 'insurance');
    return {
      v: data.v, z: data.z, n: data.n, day: data.day, money: data.money,
      bus: data.bus_rt?.[1], policy: [p?.status, p?.created, p?.work, data.pol?.insurance],
      lastChange: GV.t470a().policy.last.insurance ?? 0,
      activated: p?.activated, review: p?.reviewIndex, next: p?.nextReview,
      verdict: p?.verdict, required: p?.implementationDays,
      ledger: data.p504?.ledger.length, first: data.hi?.d0, days: data.hi?.m.length,
      history: ['m','p','n','h'].map(k => data.hi?.[k].at(-1)),
      occupancy: data.h488, cycle: data.c490?.s
    };
  }
  const a = check();
  const raw = localStorage.getItem('glimmerville.v1.s3');
  GV.load();
  GV.setSpeed(0);
  const b = check();
  // Load only once. Saving a snapshot does not round the cash in memory.
  const trace = [b];
  for (let day = 8; day <= 60; ++day) {
    GV.step(1);
    trace.push(check());
  }
  return [a, trace, raw];
}
const run = await withGame({port: 8312, fresh: true}, async ({cdp}) =>
  cdp.evalJs('(' + probe.toString() + ')()'));
assert(run.ok, run.fails.join(' / '));
const [a,trace,raw] = run.result;
const [b,c] = trace;
console.log(JSON.stringify({saved:a,reloaded:b,continued:c}));
assert.equal(a.v, 1);
assert.equal(a.z, 1);
assert.equal(a.day, 7);
assert.equal(a.days, 6);
assert.deepEqual(a.bus, [2689,2699]);
assert.equal(JSON.parse(raw).seed, 777);
assert.equal(a.n, 72);
assert.equal(a.money, 2598);
assert.equal(a.first, 2);
assert.equal(a.ledger, 1);
assert.deepEqual(a.history, [2598,0,-1.4,0.6]);
assert.deepEqual(a.policy, ['implementing',5,1.618,false]);
assert.deepEqual(b, a);
assert.equal(c.day, b.day+1);
assert.equal(c.days, b.days+1);
assert.equal(c.money, 2597);
assert.equal(c.first, a.first);
assert.equal(c.ledger, a.ledger);
assert.deepEqual(c.bus, a.bus);
assert.deepEqual(c.history, [2597,0,-1.4,0.6]);
assert.deepEqual(c.policy, ['implementing',5,2.427,false]);

assert.equal(trace.length, 54);
for (const [index, row] of trace.entries()) {
  assert.equal(row.day, 7 + index);
  assert.equal(row.first, 2);
  assert.equal(row.days, row.day - 1);
  assert.equal(row.history[0], row.money);
  assert.deepEqual(row.bus, a.bus);
  assert.equal(row.required, 10);
  assert.equal(row.lastChange, row.activated);
  assert.equal(row.policy[1], 5);
  assert(Number.isFinite(row.policy[2]));
  if (row.day % 10 === 0 || row.activated === row.day || row.day === row.activated + 30) {
    console.log(JSON.stringify(row));
  }
}
assert.equal(trace[18 - 7].activated, 18);
assert.equal(trace[18 - 7].policy[3], true);
assert.equal(trace[48 - 7].verdict, 'indeterminate');
assert(trace.at(-1).review >= 1);

// Capture before GV.load, publish only after all JS snapshots pass.
writeFileSync(output, raw, { encoding: 'utf8', mode: 0o600, flag: existsSync(output) ? 'w' : 'wx' });
writeFileSync(traceOutput, JSON.stringify(trace), {
  encoding: 'utf8', mode: 0o600, flag: existsSync(traceOutput) ? 'w' : 'wx'
});
console.log('Local D7 fixture SHA-256 ' + createHash('sha256').update(raw).digest('hex'));
