// Run from the project root with node qa/transfer-probe.mjs <private-lab-copy>.
// Exercise the pinned local game in its own headless profile. No files are copied.
import fs, { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { resolve } from 'node:path';
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const root = resolve(process.argv[2] || 'target/reference/lab-bCzJ63');
for (const [file, sha] of Object.entries({
  'index.html':'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f',
  'harness.js':'3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6'
})) {
  assert.equal(createHash('sha256').update(readFileSync(resolve(root, file))).digest('hex'), sha);
}
const { withGame } = createRequire(import.meta.url)(resolve(root, 'harness.js'));

// The lab closure's private helpers have no QA export. Supply an in-memory
// entry point to our own local harness, without changing the pinned file.
function transferProbe() {
  const at = x => idx(x,15);
  for (let x=4;x<=56;x++) {
    Object.assign(tiles[at(x)],{t:2,tree:0,road:x!==31,rc:2,bus:[6,30,32,56].includes(x)});
  }
  for (const r of busRoutes) r.stops=[];
  busRoutes[0].stops=[at(6),at(30)];
  busRoutes[1].stops=[at(32),at(56)];
  for (const op of busOpsCfg468) op.fleet=1;
  markMobilityDirty462();
  activeMobilityMarkDirty502();
  const block=(gx,pop,jobs)=>({key:10000+gx,gx,gy:1,cx:gx*8+4,cy:12,pop,
    workers:pop*0.6,jobs,enterpriseJobs:jobs,publicJobs:0,hub:0,
    shopping:0,education:0,services:0,leisure:0,roadTiles:0,parkingSupply:5,
    enterpriseRoots:[],publicRoots:[],resRoots:[]});
  // Inject only the OD census, headways and service capacities. Disable
  // schedule and depot rescaling so a six-seat service really has six seats.
  window.__noTransitOps501=true;
  const run=(capacity,workX=55)=>{
    const origin=block(0,100,0), destination=block(Math.floor(workX/8),0,100);
    const blocks=[origin,destination];
    const complexes=railBuildComplexes463([]);
    const bus=[0,1].map(i=>busRouteMetric468(i,blocks));
    bus[0].capacity=40;
    bus[1].capacity=capacity;
    bus[0].headway=10;
    bus[1].headway=12;
    const direct=bus.map(s=>!!transitCandidate468(s,origin,destination));
    const transfer=transitTransferCandidate468(...bus,origin,destination,complexes);
    const cost=transfer?.cost??null;
    const result=applyTransitAssignment468({day,bus,rail:[],tram:[],metro:[],complexes},blocks,bus);
    return {direct,cost,state:bus.map(s=>s.state),board:bus.map(s=>s.riders),
      totals:[result.totalTrips,result.transitTrips,result.unservedTrips],
      credit:result.modeShare.multimodal};
  };
  const far=run(6,56), limited=run(6), full=run(40), zero=run(0);
  const passage=idx(31,14);
  tiles[passage].am502=12;
  tiles[passage].amx502={stations:[30,32].map(x=>'bus|bus:'+at(x))};
  activeMobilityMarkDirty502();
  const linked=run(6);
  pol={...pol,integratedTransit:true};
  const integrated=run(6);
  pol.integratedTransit=false;
  tiles[passage].amx502.stations[1]='bus|bus:'+at(33);
  const wrong=run(6);
  tiles[at(18)].road=false;
  markMobilityDirty462();
  activeMobilityMarkDirty502();
  const cut=run(6);
  tiles[at(18)].road=true;
  markMobilityDirty462();
  activeMobilityMarkDirty502();
  const restored=run(6);
  return {far,limited,full,zero,linked,integrated,wrong,cut,restored};
}
function measure() {
  GV.setSpeed(0);
  GV.setDiff(1);
  GV.setMapSize(72);
  GV.newWorldSeeded(777);
  GV.setSpeed(0);
  return GV.transferProbe();
}
const index=resolve(root,'index.html');
const html=readFileSync(index,'utf8');
const mark='window.GV={';
assert.equal(html.split(mark).length,2);
const page=Buffer.from(html.replace(mark,()=>mark+'transferProbe:'+transferProbe.toString()+','));
const read=fs.readFile;
let probe;
try {
  fs.readFile = (file,...args) => file===index
    ? queueMicrotask(()=>args.at(-1)(null,page))
    : read(file,...args);
  probe=await withGame({port:8249,fresh:true},async ({cdp})=>
    cdp.evalJs('('+measure.toString()+')()'));
} finally {
  fs.readFile=read;
}
assert(probe.ok,probe.fails.join(' / '));
const r=probe.result;
console.log(JSON.stringify(r));
assert.deepEqual(r.limited.direct,[false,false]);
assert.deepEqual(r.limited.totals,[18,6,12]);
assert.deepEqual(r.limited.board,[6,6]);
assert.equal(r.limited.credit,6);
assert.deepEqual(r.full.totals,[18,18,0]);
for (const row of [r.far,r.cut,r.zero]) assert.deepEqual(row.totals,[0,0,0]);
assert.equal(r.cut.state[0],'broken');
assert.deepEqual(r.restored,r.limited);
assert.equal(r.limited.cost,86.84);
assert.equal(r.linked.cost,83.84);
assert.equal(r.integrated.cost,82.84);
assert.equal(r.wrong.cost,r.limited.cost);
assert.equal(r.linked.cost,r.limited.cost-3);
assert.equal(r.integrated.cost,r.limited.cost-4);
