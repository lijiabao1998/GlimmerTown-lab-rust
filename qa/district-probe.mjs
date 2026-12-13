// Run from the Rust checkout with node qa/district-probe.mjs target/reference/lab-XXXXXX
// Add --quarter to compare four cities through day 91.
// Use an unmodified private QA copy made by qa/lab-reference.mjs. Only
// numerical observations and construction actions are published.
import fs from 'node:fs';
import { readFileSync, realpathSync, writeFileSync, renameSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';

const base = fileURLToPath(new URL('../target/reference', import.meta.url));
if (!process.argv[2]) throw Error('Pass an unmodified target/reference/lab-* directory');
const root = realpathSync(resolve(process.argv[2]));
// The harness keeps its ephemeral profile next to itself. Never execute
// it inside the source checkout or an arbitrary browser profile.
assert.equal(dirname(root), realpathSync(base));
assert.match(basename(root), /^lab-[a-zA-Z0-9]+$/);
for (const [name, digest] of [
  ['index.html', 'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f'],
  ['harness.js', '3e86ecaa828fe32a61ffe88a89f420868a6911dc194c6e6a627efdcb1ac28cf6'],
]) {
  const file = join(root, name);
  assert.equal(realpathSync(file), file);
  assert.equal(createHash('sha256').update(readFileSync(file)).digest('hex'), digest,
    'Expected an unmodified Lab v14.79 private QA copy');
}

const { withGame } = createRequire(import.meta.url)(join(root, 'harness.js'));
// Optional long run in separate files so the 21-day baseline stays intact.
const quarter = process.argv.includes('--quarter');
const tag = quarter ? 'quarter' : 'district';
const days = quarter ? 90 : 20;
const designs = [
  ...(quarter ? [777,22].map((seed,k)=>({
    seed, origin:k===0?[24,37]:[20,42], vertical:false, frontage:'R'.repeat(10)+'C'.repeat(5)+'I'.repeat(7)
  })) : []),
  { seed: 41021, origin: [11, 36], vertical: false, frontage: 'RRRRRRRRRRCCCIII' },
  { seed: 87263, origin: [47, 33], vertical: true, frontage: 'IIIIIICCCCRRRRRRII' },
];

// Read the same pinned document as the uninstrumented probe. Insert
// observation statements only into the local worker's HTTP response.
// Neither source file nor the private QA copy is rewritten.
function instrument(bytes) {
  assert.equal(createHash('sha256').update(bytes).digest('hex'),
    'fceccbb2751b18755e0ed5ddbad08abcb69f1c306ba10ac812c0a8ffe2dffa0f');
  const lines = bytes.toString('utf8').split('\n');
  const before = (n, body) => {
    lines[n - 1] = 'if (window.districtDay) {' + body + ';}' + lines[n - 1];
  };
  // Identify exactly which service day sees a wet site and which dispatch
  // first reflects the lost generation. Keep only numeric observations.
  if (quarter) {
    before(92622, 'districtDay.dispatch=[day,weather,rainDays,power471.available,incidents493.map(v=>[v.root,v.severity,v.createdDay,v.stage])]');
    before(93062, 'districtDay.runoff=[day,weather,rainDays,tickBld.filter(i=>tiles[i].flood),incidents493.map(v=>[v.root,v.severity,v.createdDay,v.stage])]');
    before(93073, 'districtDay.afterDrain=districtMeter()');
  }
  before(92859, 'districtDay.happiness.push([ci,housingCostAt488(ci,b),opportunityAccessAt491(ci).all,...happyParts.map(item=>item.val)])');
  before(92962, 'districtDay.purchaseMood=cityHappy');
  before(93230, 'Object.assign(districtDay,{pre:districtMeter(),demoMul,cityHappy,dem:{...dem},why:demWhy})');
  before(93238, 'districtDay.shuffled=districtMeter();districtDay.candidates=cands.length');
  before(93250, 'districtDay.trials.push([idx(x,y),z,LAND[idx(x,y)],p,districtMeter()])');
  before(93256, 'districtDay.spawned.push([idx(x,y),kk,cell.bld.v,den,we])');
  for (const [n, label] of [
    [93261, 'afterGrowth'], [93393, 'beforeFire'], [93412, 'beforeSpread'],
    [93425, 'beforeBurn'], [93445, 'beforeCrime'], [93473, 'beforeSick'],
    [93491, 'beforeDeath'],
  ]) before(n, 'districtDay.' + label + '=districtMeter()');
  before(93606, 'if(b.k===1)districtDay.taxable.push([i,b.lv,b.we,LAND[i],residentPopulation488(i,b)])');
  before(93675, 'Object.assign(districtDay,{income,upkeep,money,taxR,taxC,taxI,purchasingPowerNow481,retailPressure481,goodsMul284,commerceSalesMul481,industrialMarketMul481,indSupplyMul,steelTaxMul,fuelTaxMul,civicMul})');
  before(103340, 'districtDay.odCosts.push([q.purpose,q.o.key,q.d.key,trips,pair.walkCost,pair.carCost,pair.roadLoad,pair.parkingPressure,walkTake])');

  // This callback is installed in the game closure, not in the Rust build.
  // It runs once, after map generation, before the first construction action.
  function install(indices) {
    const source = R;
    let count = 0, draw = [];
    window.districtMeter = () => count;
    R = () => {
      const value = source();
      const pending = window.districtDay?.trials.at(-1);
      if (pending?.length === 5 && pending[4] === count) pending.push(value);
      draw.push(value);
      ++count;
      return value;
    };
    const copy = value => JSON.parse(JSON.stringify(value));
    const roots = () => indices.flatMap(i => {
      const b = tiles[i].bld;
      if (!b || b.ref || b.k < 1 || b.k > 3) return [];
      const housing = b.k === 1;
      const firm = housing ? null : enterpriseRootInfo489(i);
      const credit = housing ? null : balanceFirmByRoot510.get(i);
      return [{
        i, x:i%72, y:Math.floor(i/72), k:b.k, lv:b.lv, v:b.v, den:b.den, we:b.we,
        pw:!!b.pw, wa:!!b.wa, mood:b.h, age:b.age,
        pop:housing ? residentPopulation488(i,b) : 0, land:LAND[i],
        cost:housing ? housingCostAt488(i,b) : 0, commute:commutePenalty[i],
        fire:b.fire||0, crime:b.crime||0, sick:b.sick||0,
        ill:b.sickDays||0, leak:leakDays[i]||0, death:b.death||0,
        access:spatialLaborRoot491.get(i), op:opportunityAccessAt491(i), firm:firm??null,
        finance:housing ? null : {
          credit:credit?.creditAccess, gap:credit?.financingGap, risk:credit?.defaultRisk,
          cash:credit?.cash, debt:credit?.debt, employment:credit?.employed, utilization:credit?.utilization,
          innovation:innovationFirm507(i) ?? null,
          multiplier:financialFirmMultiplier510(i)
        }
      }];
    });
    const power = () => {
      const { day, periods, available, demand, dispatched, operatingCost, unserved,
        curtailed, reserveMargin, publicLighting, quality, sources, districts, loads } = power471;
      return {day, periods, available, demand, dispatched, operatingCost,
        unserved, curtailed, reserveMargin, publicLighting, quality, sources, districts, loads};
    };
    window.openDistrictDay = () => {
      const start = count;
      const prior = roots();
      window.districtDay = {
        trials:[], spawned:[], odCosts:[], happiness:[], taxable:[],
        startDraw:start - draw.length, beforeStep:start, pre:start, shuffled:start,
        afterGrowth:start, prior:copy(prior),
        finance:copy({
          city:balance510.ready ? balance510.city : null,
          lenders:balance510.ready ? balance510.intermediaries : null, cycle:businessCycle490,
          deposits:(balance510.households || []).map(({key,liquid}) => [key,liquid]),
          mobility:mobility509.ready ? mobility509.city : null,
          growth:mobilityGrowthModifier509(), purchasing:financialConsumptionMultiplier510(),
          context:[innovation507.city, gpn508.city],
          firms:prior.filter(q => q.finance).map(q => ({i:q.i, ...q.finance})),
          survey:[social505, capability506, innovation507, gpn508, mobility509].map(q => q.districts || [])
        })
      };
      if (count !== start) throw Error('Opening observation consumed a draw');
    };
    window.closeDistrictDay = () => {
      const end = count;
      const record = copy({
        ...window.districtDay,
        roots:roots(), power:power(), grid:power471.periods, operating:power471.operatingCost,
        housing:housingSnapshot488(), market:economy482, trade:logistics485,
        purchase:economy481?.consumption?.purchasingPower, night:nightCity487.happinessDelta,
        bill:[fin.upR,fin.upW,fin.upE,fin.commodityImportCost482,fin.commodityExportGold482,
          fin.nightOpsCost487,fin.parkingRevenue491],
        draws:end, draw,
      });
      if (count !== end) throw Error('Closing observation consumed a draw');
      draw = [];
      window.districtDay = null;
      return record;
    };
  }
  const html = lines.join('\n'), marker = 'window.GV={';
  assert.equal(html.split(marker).length, 2);
  return Buffer.from(html.replace(marker, () =>
    'window.installDistrictMeter=' + install.toString() + ';' + marker));
}

async function traceInWorker(call) {
  // The version-pinned harness reads index.html with fs.readFile. Limit
  // the observer to this one response in this dedicated worker process.
  const read = fs.readFile;
  fs.readFile = function (file, ...args) {
    if (file !== join(root, 'index.html') || args.length !== 1) return read(file, ...args);
    const callback = args[0];
    return read(file, (error, bytes) => {
      if (error) return callback(error);
      callback(null, instrument(bytes));
    });
  };
  try {
    return await withGame({port:quarter ? 8256 : 8247, fresh:true, log:() => {}}, async ({cdp}) => {
      if (!quarter) return cdp.evalJs(call);
      // Keep game stepping synchronous. Retrieve the completed observations
      // in bounded messages rather than a single multi-megabyte CDP reply.
      const n = await cdp.evalJs('window.quarterHistory=' + call + ';quarterHistory.rows.length');
      assert.equal(n, days + 1);
      const rows = await cdp.evalJs('quarterHistory.rows');
      const detail = [];
      for (let i = 0; i < n; i += 3) {
        detail.push(...await cdp.evalJs('quarterHistory.detail.slice(' + i + ',' + (i + 3) + ')'));
      }
      return {rows, detail};
    });
  } finally {
    fs.readFile = read;
  }
}

function layOut({origin: [x, y], vertical, frontage}) {
  const actions = [];
  const add = (tool, distance, side = 0) => actions.push([
    tool, x + (vertical ? side : distance), y + (vertical ? distance : side),
  ]);
  const length = frontage.length + 2;
  add('plant', length);
  for (let i = 0; i < length; i++) add('road', i);
  for (const side of [-2, -1, 1, 2]) {
    for (let i = 0; i < frontage.length; i++) {
      add({R:'zr', C:'zc', I:'zi'}[frontage[i]], i + 1, side);
    }
  }
  add('water', -1);
  return actions;
}

// Run synchronously inside a paused QA world. No render calls, time travel,
// money edits or helper placements are allowed between daily settlements.
function sample(seed, actions, days) {
  GV.setSpeed(0);
  GV.setDiff(1);
  GV.setMapSize(72);
  GV.newWorldSeeded(seed);
  GV.setSpeed(0);
  if (GV.N() !== 72 || GV.diff() !== 1 || GV.stats().day !== 1) throw Error('Unexpected start');
  const sites = actions.filter(([tool]) => tool.startsWith('z')).map(([,x,y]) => y*72+x);
  window.installDistrictMeter(sites.sort((a,b) => a-b));
  for (const [tool, x, y] of actions) {
    if (!GV.place(tool, x, y)) throw Error([seed, tool, x, y].join(' ') + ' could not be placed');
  }

  const opening = GV.stats();
  const expected = name => actions.filter(([tool]) => tool === name).length;
  const plots = actions.filter(([tool]) => tool.startsWith('z'));
  if (opening.roads !== expected('road') || opening.zones !== plots.length || opening.buildings !== 2) {
    throw Error('Wrong construction counts for seed ' + seed);
  }
  const rows = [], detail = [];
  for (let day = 1; day <= days + 1; ++day) {
    window.openDistrictDay();
    if (day > 1) GV.step(1);
    const stats = GV.stats();
    if (stats.day !== day) throw Error('Unexpected date for seed ' + seed);
    const { economy, fin } = GV.t481();
    const labor = economy.labor;
    const developed = [0, 0, 0];
    for (const [, x, y] of plots) {
      const b = GV.tile(x, y).bld;
      if (b && b.k >= 1 && b.k <= 3 && b.lv > 0) developed[b.k - 1]++;
    }
    const row = {
      day, money: stats.money, population: stats.pop, jobs: stats.jobs,
      workers: labor.workers, employed: labor.employed, vacancies: labor.vacancies,
      employment_rate: labor.employmentRate, wage_index: labor.wageIndex,
      retail_capacity: economy.consumption.retailCapacity,
      total_trips: GV.t491().mobility.totalTrips,
      developed_r: developed[0], developed_c: developed[1], developed_i: developed[2],
      tax_r: fin.taxR, tax_c: fin.taxC, tax_i: fin.taxI,
    };
    for (const key of Object.keys(row)) {
      if (!Number.isFinite(row[key])) throw Error([seed, day, key].join(' ') + ' is missing');
    }
    rows.push(row);
    const trace = window.closeDistrictDay();
    detail.push(JSON.parse(JSON.stringify({
      day, pop:stats.pop, jobs:stats.jobs, cash:stats.money,
      happy:stats.happy, buildings:stats.buildings, poweredBld:stats.poweredBld,
      dem:stats.dem, labor, fin, movement:GV.t491().mobility, ...trace,
    })));
  }
  return { rows, detail };
}

// A reset inside one page can retain the previous city's tax ledger on
// opening day. The harness derives its private profile from the PID, so run
// each city in a fresh worker. The workers take turns on the same port.
if (process.argv[3] === '--worker') {
  const design = designs.find(item => item.seed === Number(process.argv[4]));
  assert(design, 'Unknown district');
  const actions = layOut(design);
  const call = '(' + sample.toString() + ')(...' + JSON.stringify([design.seed, actions, days]) + ')';
  const capture = await traceInWorker(call);
  assert(capture.ok, capture.fails.join(' / '));
  const { rows, detail } = capture.result;
  assert.equal(detail.length, days + 1);
  for (const d of detail) {
    assert.equal(d.draws - d.startDraw, d.draw.length);
    for (const trial of d.trials) {
      assert.equal(trial.length, 6);
      assert.equal(trial[5], d.draw[trial[4]-d.startDraw]);
    }
  }
  assert.equal(rows.length, days + 1);
  assert.deepEqual([rows[0].tax_r, rows[0].tax_c, rows[0].tax_i], [0, 0, 0]);
  // Keep the opening growth guard on its original date. Unattended
  // cities can lose all residents or jobs later due to disasters.
  assert(rows[20].population > 0 && rows[20].jobs > 0);
  assert(rows.every(r=>r.population >= 0 && r.jobs >= 0));
  process.stdout.write(JSON.stringify({seed: design.seed, actions, rows, detail}));
} else {
  const cases = [], traces = [];
  for (const design of designs) {
    const output = execFileSync(process.execPath, [
      fileURLToPath(import.meta.url), root, '--worker', String(design.seed), ...(quarter ? ['--quarter'] : []),
    ], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, windowsHide: true });
    const record = JSON.parse(output);
    assert.equal(record.seed, design.seed);
    const {seed, actions, rows, detail} = record;
    cases.push({seed, actions, rows});
    traces.push({seed, detail});
    console.log(record.seed, record.actions.length, 'placements', JSON.stringify(record.rows.at(-1)));
  }
  const tmpDetail = join(base, '.'+tag+'-detail-' + process.pid + '.tmp');
  writeFileSync(tmpDetail, JSON.stringify(traces) + '\n', {flag:'wx'});
  renameSync(tmpDetail, join(base, tag+'-detail.json'));
  console.log('Wrote target/reference/'+tag+'-detail.json');
  const tmp = join(base, '.'+tag+'-' + process.pid + '.tmp');
  writeFileSync(tmp, JSON.stringify({schema: 2, days, cases}) + '\n', {flag: 'wx'});
  renameSync(tmp, join(base, tag+'.json'));
  console.log('Wrote target/reference/'+tag+'.json');
}
