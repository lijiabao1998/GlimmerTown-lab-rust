// Compare native trials with the private, hash-pinned T793 trace.
// Report observed outcomes and the precision of the underlying inputs separately.
import { readFileSync, writeFileSync } from 'node:fs';
import { strict as check } from 'node:assert';
const path = name => new URL('../target/' + name, import.meta.url);
const read = name => {
  const bytes = readFileSync(path(name));
  const utf16 = bytes[0] === 255 && bytes[1] === 254;
  return bytes.toString(utf16 ? 'utf16le' : 'utf8').replace(/^\uFEFF/, '');
};
const source = JSON.parse(read('reference/district-detail.json'));
const logs = read('district-test.log').split(/\r?\n/);
const series = name => logs.filter(s => s.startsWith(name + ','))
  .map(s => s.split(',').slice(1).map(Number));
const trials = series('TRIAL');
const trips=series('TRIPS'), homes=series('HOME'), payroll=series('PAY'), credit=series('CREDIT');
check.deepEqual(source.map(c=>c.seed),[41021,87263]);
check.equal(credit.length,40);
const table=[['seed','day','draws_lab','trials_lab','trials_rust','same_lot_zone_roll','same_land',
  'same_decision','same_threshold_9dp','max_threshold_delta','od_lab','od_rust','same_od','same_od_3dp',
  'homes','same_mood_4dp','max_mood_delta','firms','same_payroll','credit_lab','credit_rust','risk_lab','risk_rust','npl_lab','npl_rust']];
const purpose=['work','shopping','education','services','leisure'];
// Convert the native 72-tile city centre index to the Lab 8-tile district key.
const block=i=>Math.floor(i/72/8)*10000+Math.floor(i%72/8);
function pairs(rows) {
  const result=new Map();
  for(const [p,a,b,v] of rows) {
    const key=[p,a,b].join('/');
    check(p>=0 && p<purpose.length && Number.isFinite(v));
    result.set(key,(result.get(key)??0)+Math.round(v*1000));
  }
  return result;
}
for(const {seed,detail} of source){
  check.equal(detail.length,21);
  for(const [ix,r] of detail.slice(1).entries()){
    const d=ix+2;
    check.equal(r.day,d);
    const today=([s,day])=>s===seed&&day===d;
    const native=trials.filter(today);
    let matched=0,land=0,decisions=0,thresholds=0,maximum=0;
    r.trials.forEach(([root,kind,lv,prob,idx,u],i)=>{
      check.equal(r.draw[idx-r.startDraw],u);
      const [,,lot,zone,value,,threshold,draw]=native[i]??[];
      if(lot!==root||kind!==zone||u!==draw)return;
      ++matched;
      if(lv===value)++land;
      if((u<prob)===(draw<threshold))++decisions;
      if(prob.toFixed(9)===threshold.toFixed(9))++thresholds;
      maximum=Math.max(maximum,Math.abs(prob-threshold));
    });
    const lab=pairs(r.odCosts.map(([p,a,b,n])=>[purpose.indexOf(p),a,b,n]));
    const rust=pairs(trips.filter(today).map(([,,p,a,b,v])=>[p,block(a),block(b),v]));
    const common=[...lab].filter(([key])=>rust.has(key));
    const exact=common.filter(([key,n])=>rust.get(key)===n);
    const mood=new Map(homes.filter(today).map(([,,i,v])=>[i,v]));
    const jobs=new Map(payroll.filter(today).map(([,,i,n,,v])=>[i,[n,v]]));
    const people=r.roots.filter(x=>x.k===1&&Number.isFinite(x.mood)&&mood.has(x.i));
    const firms=r.roots.filter(x=>x.firm&&jobs.has(x.i));
    const paid=firms.filter(x=>{
      const [n,v]=jobs.get(x.i);
      return x.firm.activePositions===n&&x.firm.employed===v;
    });
    const c=r.finance.city,prior=credit.find(([s,y])=>s===seed&&y===d-1);
    const row=[seed,d,r.draw.length,r.trials.length,native.length,matched,land,decisions,thresholds,
      +maximum.toFixed(12),lab.size,rust.size,common.length,exact.length,people.length,
      people.filter(x=>x.mood.toFixed(4)===mood.get(x.i).toFixed(4)).length,
      +Math.max(0,...people.map(x=>Math.abs(x.mood-mood.get(x.i)))).toFixed(10),firms.length,paid.length,
      c?.creditAccess,prior?.[2],c?.systemicRisk,prior?.[3],c?.npl,prior?.[7]];
    check.equal(row.length,table[0].length);
    check(row.every(x=>x===undefined || Number.isFinite(x)));
    table.push(row);
  }
}
writeFileSync(path('aligned/district-decisions.csv'),table.map(r=>r.join(',')).join('\n')+'\n');
for (const [seed,day,,n,k,matched,land,choices] of table.slice(1)) {
  check.deepEqual([k,matched,land,choices],[n,n,n,n], 'Check the trial trace at '+seed+' D'+day);
}
console.log('Compared',table.length-1,'district settlements');

// Pin the count of comparable addresses and finance reports. A missing
// census could otherwise give a passing comparison with zero pairs.
for (const [seed, expected] of [[41021,[749,130,199,194]],[87263,[853,369,79,359]]]){
  const days=table.slice(1).filter(r=>r[0]===seed);
  check.deepEqual([3,10,14,17].map(i=>days.reduce((n,r)=>n+r[i],0)),expected);
  for(const i of [19,21,23]) check.equal(days.filter(r=>Number.isFinite(r[i])).length,19);
}
for (const r of table.slice(1)){
  const message='Inspect district '+r[0]+' D'+r[1];
  check.equal(r[3],r[8],message);
  check.deepEqual(r.slice(11,14),Array(3).fill(r[10]),message);
  for(const i of [14,17,19,21,23])check.equal(r[i],r[i+1],message);
}
