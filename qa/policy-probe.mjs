// Run from the project root with node qa/policy-probe.mjs <private-lab-copy>.
// Only uses the QA methods of the original local game in a fresh browser profile.
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const root = resolve(process.argv[2]);
for (const [file, sha] of Object.entries({
  'index.html':'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f',
  'harness.js':'3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6'
})) {
  assert.equal(createHash('sha256').update(readFileSync(resolve(root, file))).digest('hex'), sha);
}
const { withGame } = createRequire(import.meta.url)(resolve(root, 'harness.js'));
function measure() {
  GV.setSpeed(0);
  GV.setDiff(1);
  GV.setMapSize(72);
  GV.newWorldSeeded(777);
  GV.setSpeed(0);
  const initial = GV.policyPackage504('visionZero');
  let roads = 0;
  for (let x=24; x<48; x++) {
    if (GV.place('road',x,37)) roads++;
    if (x%2===1 && x<47 && GV.place('road',x,38)) roads++;
  }
  const ineligible = ['nightFreight','safeRoutes','trafficCalming'].map(k => GV.policyPackage504(k));
  const before = GV.stats().money;
  const id = GV.policyPackage504('visionZero');
  const duplicate = GV.policyPackage504('visionZero');
  const transit = GV.policyPackage504('transitPriority');
  const state = () => GV.policy504().state.programs;
  const count = () => [id,transit].map(k => state()[k]?.applied);
  const base = GV.policy504().summary;
  const daily = [base.dailyCost];
  const timeline = [[1,...count()]];
  for (let day=2;day<=18;day++) {
    GV.setDay(day);
    const info = GV.policyStep504(false);
    const same = count();
    GV.policyStep504(false);
    if (String(count())!==String(same)) throw Error('duplicate day');
    if (day%4===0 || day===18) {
      timeline.push([day,...same]);
      daily.push(info.dailyCost);
    }
  }
  const paid = before-GV.stats().money;
  const targets = [id,transit].map(k => state()[k]?.targets.map(q=>q.i));
  const controls = [id,transit].map(k=>state()[k]?.controls);
  const cancelled = GV.policyDecision504(transit,'cancel');
  const repeated = GV.policyDecision504(transit,'rollback');
  const remaining = GV.policy504().summary.dailyCost;
  for(let day=19;day<=60;day++) {
    GV.setDay(day);
    GV.policyStep504(false);
  }
  const p=state()[id];
  const latest=GV.policy504().summary.latestReview;
  const closure=[];
  for(const action of ['retain','extend','sunset','rollback']) {
    const ok=GV.policyDecision504(id,action);
    closure.push([action,ok,state()[id]?.nextReview,GV.policy504().summary.dailyCost]);
  }
  return {roads,initial,ineligible,duplicate,paid,targets,controls,admin:base.admin,
    timeline,daily,cancelled,repeated,remaining,activated:p?.activated,
    review:latest&&[latest.d,latest.confidence,latest.score,latest.verdict],closure};
}
const probe = await withGame({port:8274, fresh:true}, async ({cdp}) =>
  cdp.evalJs('('+measure.toString()+')()'));
assert(probe.ok, probe.fails.join(' / '));
const r=probe.result;
console.log(JSON.stringify(r));
assert.equal(r.initial,false);
assert.equal(r.duplicate,false);
assert.deepEqual(r.ineligible,[false,false,false]);
assert.equal(r.paid,1150);
assert.deepEqual(r.targets.map(a=>a.length),[10,8]);
assert.equal(r.cancelled,true);
assert.equal(r.repeated,false);
assert.equal(r.closure.at(-1)[1],false);
assert.equal(r.roads,35);
assert.deepEqual(r.controls,[[2709],[2705,2707,2709]]);
assert.deepEqual(r.timeline,[[1,0,0],[4,0,0],[8,2,2],[12,3,3],[16,4,4],[18,5,5]]);
assert.deepEqual(r.daily,[5,6,8,9,10,11]);
assert.equal(r.remaining,5);
assert.equal(r.activated,34);
assert.deepEqual(r.review,[48,0.793,1.183,'success']);
assert.deepEqual(r.closure,[['retain',true,0,8],['extend',true,90,8],['sunset',true,0,0],['rollback',false,0,0]]);
