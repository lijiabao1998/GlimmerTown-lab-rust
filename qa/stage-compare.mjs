// Compare native trials with the private, hash-pinned T793 trace.
// Only aggregates and the first divergent decision per day are published.
import { readFileSync, writeFileSync } from 'node:fs';
import { strict as check } from 'node:assert';
const path = name => new URL('../target/' + name, import.meta.url);
const read = name => {
  const bytes = readFileSync(path(name));
  const utf16 = bytes[0] === 255 && bytes[1] === 254;
  return bytes.toString(utf16 ? 'utf16le' : 'utf8').replace(/^\uFEFF/, '');
};
const source = JSON.parse(read('reference/causal.json'));
const logs = read('market-rust.log').split(/\r?\n/);
const series = name => logs.filter(s => s.startsWith(name + ','))
  .map(s => s.split(',').slice(1).map(Number));
const trials = series('TRIAL');
const ledger = series('LEDGER');
const random = series('RANDOM');
check.equal(ledger.length, 60);
check.equal(random.length, 60);
check.deepEqual(source.map(s => s.seed), [777,22]);
const header = ['seed','day','lab_trials','rust_trials','same_draws_at_close',
  'same_choices','matched_rolls','matching_land','net_lab','net_rust',
  'tax_r_lab','tax_r_rust','tax_c_lab','tax_c_rust','tax_i_lab','tax_i_rust',
  'happiness_lab','happiness_rust','trial','lot_lab','lot_rust','land_lab','land_rust',
  'probability_lab','probability_rust','roll_lab','roll_rust','max_probability_delta'];
const results = [header];
const summary = JSON.parse(read('reference/market.json'));
for (const {seed,detail} of source) {
  check.equal(detail.length,31);
  let previous = 0, firstChoice, firstStream;
  const origin = seed === 777 ? 3408212946 : 842988011;
  const rows = summary.find(s => s.seed === seed).rows;
  for (let day = 2; day <= 31; day++) {
    const ref = detail[day - 1];
    check.equal(ref.day,day);
    const selected = ([s,d]) => s === seed && d === day;
    const choices = trials.filter(selected);
    const [, ,r,c,i,net,carry,h] = ledger.find(selected);
    const [, ,state] = random.find(selected);
    const sameDraws = ((origin + Math.imul(rows[day-1].draws + 3,0x6d2b79f5)) >>> 0) === state;
    if (!sameDraws) firstStream ??= day;
    const a = ref.trials;
    check(a.every(t => t.length === 6 && t.every(Number.isFinite)));
    check(choices.every(t => t.length === 9 && t.every(Number.isFinite)));
    const same = (v,j) => choices[j]?.[2] === v[0] && choices[j]?.[7] === v[5];
    const count = a.filter(same).length;
    const land = a.filter((v,j) => same(v,j) && choices[j][4] === v[2]).length;
    let at = a.findIndex((v,j) => !same(v,j) || (v[5]<v[3]) !== (choices[j][7]<choices[j][6]));
    if (at < 0 && choices.length !== a.length) at = a.length;
    if (at >= 0) firstChoice ??= day;
    const l = a[at] || [], b = choices[at] || [];
    const money = net + (carry-previous)/100;
    previous = carry;
    const maxDelta = Math.max(0, ...a.map((v,j) => same(v,j) ? Math.abs(v[3] - choices[j][6]) : 0));
    const row = [seed,day,a.length,choices.length,+sameDraws,+(at<0),count,land,
      ref.income-ref.upkeep,money,ref.taxR,r,ref.taxC,c,ref.taxI,i,
      ref.cityHappy,h,at<0?undefined:at+1,l[0],b[2],l[2],b[4],l[3],b[6],l[5],b[7],maxDelta];
    check(row.every(x=>x===undefined || Number.isFinite(x)));
    results.push(row.map(x=>x===undefined?'':+x.toFixed(9)));
  }
  console.log({seed,firstChoice,firstStream});
}
writeFileSync(path('aligned/decisions.csv'), results.map(r=>r.join(',')).join('\n')+'\n');
for (const [seed,day,lab,rust,state,choices,rolls,land] of results.slice(1)) {
  check.deepEqual([rust,state,choices,rolls,land], [lab,1,1,lab,lab],
    'Inspect the decision trace for seed ' + seed + ', day ' + day);
}
// Per-lot payroll and last night's credit exposures. Compare only lots
// observed in both censuses. New and demolished roots have separate timing.
const payroll = series('PAY'), positions=series('SITE'), buyers=series('BUY'), credit=series('CREDIT');
const houses = series('HOME'), nights = series('NIGHT');
check.equal(nights.length, 60);
const sectors = [['seed','day','comparable_firms','same_openings','same_employment',
  'home_profiles','same_density_wealth','purchase_lab','purchase_rust',
  'prior_credit_lab','prior_credit_rust','prior_risk_lab','prior_risk_rust',
  'first_pay_gap_root','employed_lab','employed_rust','night_lab','night_rust',
  'comparable_moods','same_mood_4dp','max_mood_delta']];
check.equal(credit.length, 60);
check.equal(buyers.length, 60);
for (const {seed,detail} of source) {
  for (const r of detail.slice(1)) {
    const day = r.day;
    const isToday = v => v[0]===seed && v[1]===day;
    const sites = new Map(positions.filter(isToday).map(v=>[v[2],v]));
    const paid = new Map(payroll.filter(isToday).map(v=>[v[2],v]));
    const companies = r.roots.filter(t=> t.firm && paid.has(t.i));
    const homes = r.roots.filter(t=> t.k===1 && sites.has(t.i));
    const open = companies.filter(t=>t.firm.activePositions===paid.get(t.i)[3]);
    const diffs = companies.filter(t=>t.firm.employed!==paid.get(t.i)[5]);
    const gap=diffs[0], city=r.finance.city;
    const prior = credit.find(([s,d])=>s===seed && d===day-1);
    const sameProfile = homes.filter(t=>sites.get(t.i)[4]===t.den && sites.get(t.i)[5]===t.we);
    const night=nights.find(isToday)[2];
    const sameHome=new Map(houses.filter(isToday).map(v=>[v[2],v[3]]));
    const comparable=homes.filter(t=>Number.isFinite(t.mood)&&sameHome.has(t.i));
    const sameMood=comparable.filter(t=>t.mood.toFixed(4)===sameHome.get(t.i).toFixed(4));
    const maximum=Math.max(0,...comparable.map(t=>Math.abs(t.mood-sameHome.get(t.i))));
    const row=[seed,day,companies.length,open.length,companies.length-diffs.length,homes.length,
      sameProfile.length,r.purchase,buyers.find(isToday)[2],city?.creditAccess,prior?.[2],
      city?.systemicRisk,prior?.[3],gap?.i,gap?.firm.employed,gap?paid.get(gap.i)[5]:undefined,
      r.night,night,comparable.length,sameMood.length,+maximum.toFixed(8)];
    check(row.every(v=>v===undefined || Number.isFinite(v)));
    sectors.push(row);
  }
}
writeFileSync(path('aligned/payroll.csv'), sectors.map(r=>r.join(',')).join('\n')+'\n');
for (const [seed,day,n,slots,paid,homes,profiles,lab,rust,,,,,,,,sunset,night] of sectors.slice(1)) {
  check.deepEqual([slots,paid,profiles,rust,night===0?0:night], [n,n,homes,lab,sunset],
    'Inspect payroll and housing at ' + seed + ', day ' + day);
}

// Compare by purpose + origin + destination. Sorting by demand conceals
// missing routes, and split allocations may produce more than one row per pair.
const purposes=['work','shopping','education','services','leisure'];
const od=series('OD');
const odTable=[['seed','day','purpose','pairs_lab','pairs_rust','same_pairs','same_trips','same_mode_split','max_trip_delta','max_mode_delta']];
const totals=(rows)=>{
  const buckets=new Map();
  for(const [key,...values] of rows){
    check(values.length===6 && values.every(x=>Number.isFinite(x)&&x>=0));
    const sum=buckets.get(key)??Array(6).fill(0);
    buckets.set(key,sum.map((v,i)=>v+values[i]));
  }
  return buckets;
};
for(const {seed,detail} of source){
  for(const {day,movement} of detail.slice(1)){
    check.equal(movement.blockSize,8);
    const rows=od.filter(v=>v[0]===seed && v[1]===day);
    for(const [p,purpose] of purposes.entries()){
      const from=totals(movement.od.filter(q=>q.purpose===purpose).map(q=>[
        q.origin+'>'+q.destination,q.trips,q.walk,q.car,q.transit,q.bike||0,q.unserved]));
      const actual=totals(rows.filter(v=>v[2]===p).map(v=>[v[3]+','+v[4]+'>'+v[5]+','+v[6],...v.slice(7)]));
      if(!from.size&&!actual.size)continue;
      let pairs=0, trips=0, modes=0, maxTrips=0, maxMode=0;
      for(const [key,v] of from){
        const b=actual.get(key);
        if(!b)continue;
        pairs++;
        const diff=v.map((x,i)=>Math.abs(Math.round(x*10)-Math.round(b[i]*10))/10);
        if(!diff[0])trips++;
        if(!diff.slice(1).some(Boolean))modes++;
        maxTrips=Math.max(maxTrips,diff[0]);
        maxMode=Math.max(maxMode,...diff.slice(1));
      }
      odTable.push([seed,day,purpose,from.size,actual.size,pairs,trips,modes,maxTrips,maxMode]);
    }
  }
}
check(od.length>0);
writeFileSync(path('aligned/od.csv'),odTable.map(r=>r.join(',')).join('\n')+'\n');
check.equal(odTable.slice(1).reduce((n,row)=>n+row[3],0),388);
for(const [seed,day,purpose,lab,rust,pairs,trips,modes] of odTable.slice(1)){
  check.deepEqual([rust,pairs,trips,modes],[lab,lab,lab,lab],
    'Inspect origin, destination and mode at '+seed+', day '+day+', '+purpose);
}

// Keep raw thresholds distinct from the observed result of each draw.
// A city with the same new homes can still have a different growth model.
const factors=series('GROWTH');
check.equal(factors.length,60);
const sensitivity=[['seed','day','growth_lab','growth_rust','demand_r_lab','demand_r_rust',
  'demand_c_lab','demand_c_rust','demand_i_lab','demand_i_rust',
  'attempts_r','equal_r_9dp','attempts_c','equal_c_9dp','attempts_i','equal_i_9dp',
  'max_delta_r','max_delta_c','max_delta_i','prior_mortgage_lab','prior_mortgage_rust',
  'prior_housing_lab','prior_housing_rust','prior_first_buyer_lab','prior_first_buyer_rust','npl_lab','npl_rust']];
for(const {seed,detail} of source){
  for(const ref of detail.slice(1)){
    const day=ref.day, today=([s,d])=>s===seed && d===day;
    const [, ,growth,...p]=factors.find(today);
    const actual=trials.filter(today);
    const gaps=[[],[],[]];
    check.equal(actual.length,ref.trials.length);
    ref.trials.forEach(([i,k,land,prob,,roll],j)=>{
      const [, ,root,zone,value,,threshold,draw]=actual[j];
      check.deepEqual([root,zone,value,draw],[i,k,land,roll]);
      gaps[k-1].push([prob,threshold]);
    });
    const prev=credit.find(([s,d])=>s===seed && d===day-1);
    const c=ref.finance.city;
    const row=[seed,day,ref.finance.growth,growth,...p.flatMap((x,i)=>[ref.dem[i+1],x]),
      ...gaps.flatMap(a=>[a.length,a.filter(([x,y])=>x.toFixed(9)===y.toFixed(9)).length]),
      ...gaps.map(a=>Math.max(0,...a.map(([x,y])=>Math.abs(x-y)))),
      c?.mortgageBurden,prev?.[4],c?.housingPressure,prev?.[5],c?.firstBuyerAccess,prev?.[6],c?.npl,prev?.[7]];
    check.equal(row.length,sensitivity[0].length);
    check(row.every(x=>x===undefined || Number.isFinite(x)));
    sensitivity.push(row.map(x=>x===undefined?'':+x.toFixed(9)));
  }
}
writeFileSync(path('aligned/feedback.csv'),sensitivity.map(r=>r.join(',')).join('\n')+'\n');

// Missing overlapping addresses must fail too, even if every surviving row agrees.
const sum = (rows, index) => rows.slice(1).reduce((n,r)=>n+r[index],0);
check.equal(sum(sectors,2),1019);
check.equal(sum(sectors,18),603);
for (const i of [9,11]) check.equal(sectors.slice(1).filter(r=>Number.isFinite(r[i])).length,58);
check.equal(sensitivity.slice(1).filter(r=>Number.isFinite(r[25])).length,58);
for (const r of sensitivity.slice(1)){
  for(const i of [2,4,6,8,10,12,14,19,21,23,25]){
    check.equal(r[i],r[i+1], sensitivity[0][i]+' at '+r[0]+' D'+r[1]);
  }
}
for (const r of results.slice(1)){
  for(const i of [8,10,12,14,16])check.equal(r[i],r[i+1], header[i]+' at '+r[0]+' D'+r[1]);
}
for (const r of sectors.slice(1)){
  for(const i of [9,11,18])check.equal(r[i],r[i+1], sectors[0][i]+' at '+r[0]+' D'+r[1]);
}
