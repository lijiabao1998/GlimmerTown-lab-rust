// Compare cumulative stream advances, including trials that never create a
// building. Counts can agree even when the outcomes differ, so also compare
// the actual uniform variates and the chosen lots independently.
import { readFileSync, writeFileSync } from 'node:fs';
import { strict as check } from 'node:assert';
const target = file => new URL('../target/' + file, import.meta.url);
function read(file) {
  const bytes = readFileSync(target(file));
  return bytes.toString(bytes[0] === 255 ? 'utf16le' : 'utf8').replace(/^\uFEFF/, '');
}
const source = JSON.parse(read('reference/quarter-detail.json'));
const logs = read('quarter-test.log').split(/\r?\n/);
const rows = tag => logs.filter(s => s.startsWith(tag + ','))
  .map(s => s.split(',').slice(1).map(Number));
const states = rows('DRAW');
const trials = rows('TRIAL');
const phases = ['beforeStep', 'pre', 'afterGrowth', 'beforeFire', 'beforeSpread',
  'beforeBurn', 'beforeCrime', 'beforeSick', 'beforeDeath', 'draws'];
// Invert the odd increment of the map stream modulo 2^32.
const step = 0x6d2b79f5;
let inverse = 1;
for (let i = 0; i < 6; ++i) inverse = Math.imul(inverse, 2 - Math.imul(step, inverse));
check.equal(Math.imul(step, inverse), 1);
check.deepEqual(source.map(s => s.seed), [777, 22, 41021, 87263]);
const out = ['seed,day,lab_trials,rust_trials,paired,lot_matches,draw_matches,decision_matches,' +
  phases.slice(1).map(name => name + '_draw_delta').join(',')];
for (const {seed, detail} of source) {
  check.equal(detail.length, 91);
  const draws = states.filter(a => a[0] === seed);
  const initial = draws.find(a => a[1] === 1 && a[2] === 0);
  check.ok(initial, 'Missing day one state for ' + seed);
  let first, good = 0, compared = 0;
  for (let day = 2; day <= 91; ++day) {
    const r = detail[day - 1];
    check.equal(r.day, day);
    const deltas = phases.slice(1).map((key, j) => {
      const match = draws.filter(a => a[1] === day && a[2] === j + 1);
      check.equal(match.length, 1, [seed, day, key].join(' '));
      const diff = Math.imul(match[0][3] - initial[3], inverse) + detail[1].beforeStep - r[key];
      check(Number.isInteger(diff));
      if (diff && !first) first = [day, key, diff];
      return diff;
    });
    const native = trials.filter(a => a[0] === seed && a[1] === day);
    const n = Math.min(native.length, r.trials.length);
    let lots = 0, same = 0, decisions = 0;
    for (let i = 0; i < n; ++i) {
      const [lot, , , p, , u] = r.trials[i];
      const [, , other, , , , q, v] = native[i];
      if (other === lot) ++lots;
      if (u === v) ++same;
      if (other === lot && (u < p) === (v < q)) ++decisions;
    }
    const where = [seed, day].join(' D');
    check.equal(native.length, r.trials.length, where);
    check.equal(lots, n, where);
    check.equal(same, n, where);
    check.equal(decisions, n, where);
    check.ok(deltas.every(v => v === 0), where);
    good += same;
    compared += Math.max(native.length, r.trials.length);
    out.push([seed, day, r.trials.length, native.length, n, lots, same, decisions, ...deltas].join(','));
  }
  console.log(seed, 'matched growth draws', good, '/', compared, 'first stream difference', first ?? 'none');
}
writeFileSync(target('aligned/quarter-draws.csv'), out.join('\n') + '\n');

// T510's evening ledger is visible at the opening of the following
// day. Never infer a match from a missing employer or missing district.
const finances = ['seed,day,risk_lab,risk_rust,risk_delta,firm_count_lab,visible_firms_lab,firm_count_rust,' +
  'paired_firms,cash_matches,debt_matches,employment_matches,productivity_pairs,productivity_matches,' +
  'district_count_lab,district_count_rust,paired_districts,deposit_matches'];
const differences = ['seed,day,field,site,lab,rust,rust_minus_lab'];
function record(seed, day, field, site, lab, rust, places) {
  check.ok(Number.isFinite(lab) && Number.isFinite(rust), 'invalid ' + [seed, day, field, site]);
  if (lab !== rust) {
    differences.push([seed, day, field, site, lab, rust, (rust - lab).toFixed(places)].join(','));
  }
}
const risk = rows('RISK');
const firms = rows('BUSINESS');
const districts = rows('MORTGAGE');
function entries(list, seed, day) {
  const selected = list.filter(row => row[0] === seed && row[1] === day);
  const indexed = new Map(selected.map(row => [row[2], row]));
  check.equal(selected.length, indexed.size, 'duplicate site at ' + [seed, day]);
  return indexed;
}
for (const {seed, detail} of source) {
  for (let day = 2; day <= 90; ++day) {
    const {city, deposits, firms: prior} = detail[day].finance;
    check.equal(detail[day].day, day + 1);
    const bank = risk.filter(row => row[0] === seed && row[1] === day);
    check.equal(bank.length, 1, 'missing or duplicate ledger at ' + [seed, day]);
    const riskLab = city.systemicRisk, riskRust = bank[0].at(-1);
    check.ok([riskLab, riskRust].every(v => v >= 0 && v <= 1));
    const local = entries(firms, seed, day), homes = entries(districts, seed, day);
    const available = prior.filter(f => f.cash != null);
    check.equal(new Set(available.map(f => f.i)).size, available.length);
    const paired = available.filter(f => local.has(f.i));
    const equal = (key, column) => paired.filter(f => f[key] === local.get(f.i)[column]).length;
    const surveyed = paired.filter(f => f.innovation?.productivity != null);
    const production = surveyed.filter(f => f.innovation.productivity === local.get(f.i)[13]).length;
    record(seed, day, 'systemic_risk', '', riskLab, riskRust, 4);
    for (const f of paired) {
      const account = local.get(f.i);
      record(seed, day, 'cash', f.i, f.cash, account[7], 2);
      if (f.innovation?.productivity != null) {
        record(seed, day, 'productivity', f.i, f.innovation.productivity, account[13], 4);
      }
    }
    const districtsHere = deposits.filter(([key]) => homes.has(Number(key)));
    const savings = districtsHere.filter(([key, cash]) => homes.get(Number(key))[6] === cash).length;
    finances.push([seed, day, riskLab, riskRust, (riskRust - riskLab).toFixed(4),
      city.firms, available.length, local.size, paired.length,
      equal('cash', 7), equal('debt', 6), equal('employment', 4), surveyed.length, production,
      deposits.length, homes.size, districtsHere.length, savings].join(','));
  }
}
writeFileSync(target('aligned/quarter-finance.csv'), finances.join('\n') + '\n');
writeFileSync(target('aligned/quarter-differences.csv'), differences.join('\n') + '\n');
check.equal(finances.length, 357);
let unmatched = 0;
for (const row of finances.slice(1)) {
  const [seed, day, , , , lab, visible, rust, paired, , debt, employed, , , homeLab, homeRust, homePairs, saved] =
    row.split(',').map(Number);
  const at = [seed, day].join(' D');
  const columns = row.split(',').map(Number);
  unmatched += Number(columns[4] !== 0) + paired - columns[9] + columns[12] - columns[13];
  check.equal(lab, rust, at + ' firm count');
  check.equal(visible, paired, at + ' matched sites');
  check.equal(debt, paired, at + ' firm debt');
  check.equal(employed, paired, at + ' hired staff');
  check.equal(homeLab, homeRust, at + ' residential district count');
  check.equal(homePairs, homeLab, at + ' paired districts');
  check.equal(saved, homePairs, at + ' household deposits');
}
check.equal(differences.length, unmatched + 1, 'missing financial discrepancies');
