// Run from the project root: node qa/mayor-probe.mjs target/reference/lab-XXXXXX
// Use an unmodified private QA copy made by qa/lab-reference.mjs. Seven new
// towns are left to the Web version's mayor for 180 days and nobody else
// builds. Only the daily totals leave the copy. Then compare with
// cargo test --locked the_mayor_beside_the_web_version -- --ignored --nocapture
import { readFileSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';

const base = fileURLToPath(new URL('../target/reference', import.meta.url));
if (!process.argv[2]) throw Error('Pass an unmodified target/reference/lab-* directory');
const root = realpathSync(resolve(process.argv[2]));
// The harness keeps its browser profile next to itself, so never run it
// inside the source checkout.
assert.equal(dirname(root), realpathSync(base));
assert.match(basename(root), /^lab-[a-zA-Z0-9]+$/);
for (const [file, sha] of Object.entries({
  'index.html':'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f',
  'harness.js':'3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6'
})) {
  assert.equal(createHash('sha256').update(readFileSync(join(root, file))).digest('hex'), sha);
}
const { withGame } = createRequire(import.meta.url)(join(root, 'harness.js'));
const DAYS = 180, SEEDS = [777, 301, 22, 7, 1001, 20261104, 87];

function open(seed) {
  GV.setSpeed(0);
  GV.setDiff(1);
  GV.setMapSize(72);
  GV.newWorldSeeded(seed);
  GV.setSpeed(0);
  if (GV.N() !== 72 || GV.diff() !== 1 || GV.stats().day !== 1) throw Error('Unexpected start');
  // The button of the mayor: with Shift it switches the mayor on.
  document.getElementById('bAI').dispatchEvent(new MouseEvent('click', { bubbles:true, shiftKey:true }));
}
// GV.step only settles days. The fire engines, police cars and ambulances
// move with the frames, so let frames of 50 milliseconds pass as in play.
function run(days) {
  const rows = [];
  GV.setSpeed(1);
  while (rows.length < days) {
    const day = GV.stats().day;
    for (let i = 0; i < 20 && GV.stats().day === day; i++) GV.advanceN(0.05, 1);
    const s = GV.stats();
    if (s.day !== day + 1) throw Error('Unexpected date ' + s.day);
    rows.push([s.day, s.pop, s.money, s.buildings, s.roads, s.zones, s.jobs, s.happy]);
  }
  GV.setSpeed(0);
  return rows;
}

// One town for each browser profile, so that nothing of the last town stays.
if (process.argv[3] === '--worker') {
  const seed = Number(process.argv[4]);
  const probe = await withGame({ port:8283, fresh:true, log:() => {} }, async ({ cdp }) => {
    await cdp.evalJs('(' + open + ')(' + seed + ')');
    const rows = [];
    while (rows.length < DAYS) rows.push(...await cdp.evalJs('(' + run + ')(10)'));
    return rows;
  });
  assert(probe.ok, probe.fails.join(' / '));
  process.stdout.write(JSON.stringify(probe.result));
} else {
  const cases = SEEDS.map(seed => {
    const rows = JSON.parse(execFileSync(process.execPath, [
      fileURLToPath(import.meta.url), root, '--worker', String(seed),
    ], { encoding:'utf8', maxBuffer:16 * 1024 * 1024, windowsHide:true }));
    assert.deepEqual(rows.map(r => r[0]), Array.from({ length:DAYS }, (_, i) => i + 2));
    assert(rows.flat().every(Number.isFinite));
    assert(rows[0][4] > 0, 'The mayor laid no street on the first day');
    console.log(seed, 'people and money on days 61, 91, 121, 181:',
      [59, 89, 119, 179].map(i => rows[i].slice(1, 3).join(' / ')).join(', '));
    return { seed, rows };
  });
  const tmp = join(base, '.mayor-' + process.pid + '.tmp');
  writeFileSync(tmp, JSON.stringify({ schema:1, days:DAYS, cases }) + '\n', { flag:'wx' });
  renameSync(tmp, join(base, 'mayor.json'));
  console.log('Wrote target/reference/mayor.json');
}
