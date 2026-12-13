// Run with node qa/market-compare.mjs. Only the numeric columns below leave
// the input files. D1 means after construction and before the first day tick.
import { mkdirSync, readFileSync, renameSync, statSync, unlinkSync, writeFileSync } from 'node:fs';
import { TextDecoder } from 'node:util';

const target = new URL('../target/', import.meta.url);
const seeds = [777, 22];
const days = 31;

// Order and precision match the TRACE formatter in src/regression.rs.
// Lab's labor rates are fractions, not percentages. Trips include unmet demand
// on both sides. Recreate old logs with the total-trip version of od_count.
const metrics = [
  ['money',            0, r => r.money],
  ['population',       0, r => r.pop],
  ['jobs',             0, r => r.jobs],
  ['workers',          0, r => r.labor?.workers],
  ['employed',         2, r => r.labor?.employed],
  ['vacancies',        2, r => r.labor?.vacancies],
  ['employment_rate',  4, r => r.labor?.employmentRate],
  ['wage_index',       4, r => r.labor?.wageIndex],
  ['retail_capacity',  2, r => r.retail],
  ['total_trips',      1, r => r.trips],
];

class InputError extends Error {}
function check(ok, message) {
  if (!ok) throw new InputError(message);
}

function read(relative, label) {
  const file = new URL(relative, target);
  try {
    const info = statSync(file);
    check(info.isFile() && info.size > 0 && info.size <= 32 * 1024 * 1024,
      label + ' 必須是非空且不超過 32 MiB 的檔案');
    const bytes = readFileSync(file);
    // Windows PowerShell may redirect the test harness as UTF-16LE.
    const encoding = bytes[0] === 0xff && bytes[1] === 0xfe ? 'utf-16le' : 'utf-8';
    return new TextDecoder(encoding, { fatal: true }).decode(bytes);
  } catch (error) {
    if (error instanceof InputError) throw error;
    throw new InputError(label + ' 無法讀取，請確認檔案存在且編碼正確');
  }
}

function add(table, seed, day, values, where) {
  check(seeds.includes(seed), where + ' 種子錯誤');
  check(Number.isInteger(day) && day >= 1 && day <= days, where + ' 日期超出第 1 到 31 天');
  const key = seed + '/' + day;
  check(!table.has(key), where + ' 重複記錄 ' + key);
  // Store integer units at trace precision so differences have no binary tails.
  const units = metrics.map(([name, precision], index) => {
    const value = values[index];
    check(typeof value === 'number' && Number.isFinite(value), where + ' 缺少有效數字 ' + name);
    check(name === 'money' || value >= 0, where + ' 不可為負值 ' + name);
    check(name !== 'employment_rate' || value <= 1, where + ' 就業率不在 0 到 1 之間');
    const scaled = value * 10 ** precision;
    const integer = Math.round(scaled);
    check(Number.isSafeInteger(2 * integer) && Math.abs(integer - scaled) < 1e-6,
      where + ' 數字超出精度或範圍 ' + name);
    return integer;
  });
  table.set(key, units);
}

function reference(text) {
  let cases;
  try {
    cases = JSON.parse(text);
  } catch {
    throw new InputError('Lab 參考資料無法解析為 JSON');
  }
  check(Array.isArray(cases) && cases.length === seeds.length, 'Lab 需要兩組種子資料');
  const table = new Map();
  for (const sample of cases) {
    check(seeds.includes(sample?.seed) && Array.isArray(sample.rows), 'Lab 缺少指定種子或每日資料');
    check(sample.failures === undefined || (Array.isArray(sample.failures) && !sample.failures.length),
      'Lab 參考城建設未成功，無法進行相同開局比較');
    const opening = sample.rows[1];
    const first = sample.seed === 777
      ? [130, 954, 2560, 2772, 2834]
      : [136, 957, 2906, 2919, 3195];
    check(sample.rows.length === days && opening?.day === 2 && opening.draws === first[0]
      && opening.money === first[1] && opening.lots?.length === 3
      && opening.lots.every((lot, i) => lot[0] === first[i + 2]),
      'Lab ' + sample.seed + ' 第一次結算的地塊、抽樣次數或現金有變動');
    check(opening.flows?.[3]?.[0] === 3 && opening.flows[3][2] === 9,
      'Lab ' + sample.seed + ' 首日鋼材進口量或支出有變動');
    for (const [i, row] of sample.rows.entries()) {
      const where = 'Lab ' + sample.seed + ' 第 ' + (i + 1) + ' 筆';
      check(row && typeof row === 'object', where + ' 格式錯誤');
      add(table, sample.seed, row.day, metrics.map(([, , pick]) => pick(row)), where);
    }
  }
  return table;
}

function native(text) {
  const table = new Map();
  const lines = text.split(/\r\n?|\n/);
  for (const [i, line] of lines.entries()) {
    // The test runner may put "test ... " before the first record.
    const marker = line.search(/\bTRACE\b/);
    if (marker < 0) continue;
    const fields = line.slice(marker).trim().split(',');
    const where = 'Rust TRACE 第 ' + (i + 1) + ' 行';
    check(fields.length === metrics.length + 3 && fields[0] === 'TRACE', where + ' 欄數或標記錯誤');
    const numbers = fields.slice(1).map(field => {
      check(/^-?\d+(?:\.\d+)?$/.test(field), where + ' 有空白或非數字欄位');
      return Number(field);
    });
    const [seed, day, ...values] = numbers;
    add(table, seed, day, values, where);
  }
  return table;
}

function format(units, digits) {
  return (units / 10 ** digits).toFixed(digits);
}

function compare(lab, rust) {
  const names = metrics.map(([name]) => name);
  const rows = [['seed', 'day', ...names.flatMap(name =>
    [name + '_lab', name + '_rust', name + '_delta'])].join(',')];
  const summary = [['seed', 'day', ...names].join('\t')];
  for (const seed of seeds) {
    for (let day = 1; day <= days; day++) {
      const key = seed + '/' + day;
      const left = lab.get(key);
      const right = rust.get(key);
      check(left, 'Lab 缺少種子及日期 ' + key);
      check(right, 'Rust TRACE 缺少種子及日期 ' + key);
      const values = [seed, day];
      const differences = [seed, day];
      metrics.forEach(([, digits], i) => {
        const delta = format(right[i] - left[i], digits);
        values.push(format(left[i], digits), format(right[i], digits), delta);
        differences.push(delta);
      });
      rows.push(values.join(','));
      if (day === 1 || day === 6 || day === 31) summary.push(differences.join('\t'));
    }
  }
  return { csv: rows.join('\n') + '\n', summary: summary.join('\n') };
}

function publish(csv) {
  const dir = new URL('aligned/', target);
  mkdirSync(dir, { recursive: true });
  const temporary = new URL('.market-' + process.pid + '.tmp', dir);
  writeFileSync(temporary, csv, { flag: 'wx' });
  try {
    renameSync(temporary, new URL('market.csv', dir));
  } catch (error) {
    unlinkSync(temporary);
    throw error;
  }
}

try {
  const lab = reference(read('reference/market.json', 'Lab'));
  const rust = native(read('market-rust.log', 'Rust TRACE'));
  const { csv, summary } = compare(lab, rust);
  publish(csv);
  for (const row of csv.trim().split('\n').slice(1)) {
    const fields = row.split(',');
    if (fields.length !== 32 || fields.some((v,i) => i >= 4 && i % 3 === 1 && Number(v) !== 0)) {
      throw new InputError('十項統計有差異，請檢查 market.csv 的種子 ' + fields[0] + ' 第 ' + fields[1] + ' 天。');
    }
  }
  console.log('已寫入 62 筆逐日比較。以下各欄為 Rust 減 Lab，就業率以 0 到 1 表示。');
  console.log(summary);
} catch (error) {
  console.error(error instanceof InputError ? error.message : '比較檔寫入失敗');
  process.exitCode = 1;
}
