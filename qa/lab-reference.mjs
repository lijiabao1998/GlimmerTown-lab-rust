// Standalone QA only. A local Lab checkout is required. No Lab game code or
// graphics are bundled into the Rust build, and reference captures stay ignored.
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';

const src=process.argv[2];
if (!src) throw Error('Pass the Lab v14.79 checkout path');
const out=path.resolve('target/reference');
fs.mkdirSync(out,{recursive:true});
const root=fs.mkdtempSync(path.join(out,'lab-'));
for(const [file,want] of Object.entries({
  'index.html':'e4129584f8794b9a68b33fd480197c500dcdd369',
  'harness.js':'e036a12ab44f4735316febaa0f077f15728fe036'
})){
  const bytes=fs.readFileSync(path.join(src,file));
  const sha=createHash('sha1').update('blob '+bytes.length+'\0').update(bytes).digest('hex');
  if(sha!==want) throw Error('Wrong reference: '+file);
  // The display partition is local to the game closure. Expose just its
  // read-only query on the private QA copy when collecting numerical facts.
  let data=bytes;
  if(file==='index.html'&&process.argv.includes('--facts')){
    const mark='window.GV={';
    const lines=bytes.toString('utf8').split('\n');
    // The blob check above pins these instrumentation points. Observe
    // inputs immediately before a draw. Never advance the random stream.
    const point=(line,code)=>{lines[line-1]=code+';'+lines[line-1];};
    // Separate the previous settlement's published multipliers from the
    // current payroll. Read-only observations, taken before today's tick.
    point(92859,'if(window.qaDay)(window.qaDay.happiness??=[]).push([ci,housingCostAt488(ci,b),opportunityAccessAt491(ci).all,...happyParts.map(p=>p.val)])');
    point(92859,'if(window.qaDay&&!window.qaDay.dwelling)window.qaDay.dwelling=[ci,...happyParts.map(p=>p.val)]');
    point(92912,'if(window.qaDay&&window.qaDay.dwelling)window.qaDay.collected=tiles[window.qaDay.dwelling[0]].bld.h');
    point(103340,'if(window.qaDay)(window.qaDay.odCosts??=[]).push([q.purpose,q.o.key,q.d.key,trips,pair.walkCost,pair.carCost,pair.roadLoad,pair.parkingPressure,walkTake])');
    point(92962,'if(window.qaDay)window.qaDay.purchaseMood=cityHappy');
    point(93230,'if(window.qaDay)Object.assign(window.qaDay,{demoMul,cityHappy,dem:{...dem},why:demWhy,pre:window.qaCount()})');
    point(93238,'if(window.qaDay)window.qaDay.shuffled=window.qaCount()');
    point(93250,'if(window.qaDay)window.qaDay.trials.push([idx(x,y),z,LAND[idx(x,y)],p,window.qaCount()])');
    point(93261,'if(window.qaDay)window.qaDay.afterGrowth=window.qaCount()');
    for(const [line,key] of [[93393,'beforeFire'],[93412,'beforeSpread'],[93425,'beforeBurn'],[93445,'beforeCrime'],[93473,'beforeSick'],[93491,'beforeDeath']]){
      point(line,'if(window.qaDay)window.qaDay.'+key+'=window.qaCount()');
    }
    point(93606,'if(window.qaDay&&b?.k===1)(window.qaDay.taxable??=[]).push([i,b.lv,b.we,LAND[i],residentPopulation488(i,b)])');
    point(93675,'if(window.qaDay)Object.assign(window.qaDay,{purchasingPowerNow481,retailPressure481,income,upkeep,taxR,taxC,taxI,money,goodsMul284,commerceSalesMul481,industrialMarketMul481,indSupplyMul,steelTaxMul,fuelTaxMul,civicMul})');
    const html=lines.join('\n');
    if(html.split(mark).length!==2)throw Error('Unexpected QA export point');
    // Wrap only the isolated test world's random stream. Read the count,
    // keeping the draw order, values and all player data untouched.
    data=html.replace(mark,mark+`details:(i)=>({mood:tiles[i].bld?.h,commute:commutePenalty[i],land:LAND[i],cost:tiles[i].bld?.k===1?housingCostAt488(i,tiles[i].bld):0,fire:tiles[i].bld?.fire||0,crime:tiles[i].bld?.crime||0,sick:tiles[i].bld?.sick||0,leak:leakDays[i]||0,ill:tiles[i].bld?.sickDays||0,access:spatialLaborRoot491.get(i),op:opportunityAccessAt491(i),firm:enterpriseRootInfo489(i)}),
      ledger:()=>({night:nightCity487.happinessDelta,nightEvidence:nightCity487,purchase:economy481?.consumption?.purchasingPower,cash:money,grid:power471.periods,operating:power471.operatingCost,housing:housingSnapshot488(),market:economy482,trade:logistics485}),
      priorFinance:()=>({
        mobility:mobility509.ready?mobility509.city:null,
        growth:mobilityGrowthModifier509(),
        intermediaries:balance510.intermediaries, households:balance510.households, accounts:balance510.firms,
        context:[innovation507.city,gpn508.city],
        survey:[social505,capability506,innovation507,gpn508,mobility509].map(k=>k.districts||[]),
        city:balance510.ready?balance510.city:null,
        districts:(mobility509.districts||[]).map(q=>({key:q.key,n:q.pop,share:q.newcomerShare,integration:q.integration,flows:[q.arrivals,q.departures]})),
        homes:(social505.districts||[]).map(q=>[q.key,q.pop,q.housing.cost,q.housing.displacementRisk,q.stocks.bonding]),
        purchasing:financialConsumptionMultiplier510(),
        firms:tickBld.filter(i=>tiles[i].bld?.k===3).map(i=>{
          const q=balanceFirmByRoot510.get(i);
          return {i,credit:q?.creditAccess,gap:q?.financingGap,risk:q?.defaultRisk,
            multiplier:financialFirmMultiplier510(i)};
        })
      }),
      queryLot:(x,y)=>rciBlockOrigin547(x,y),
      bill:()=>[fin.upR,fin.upW,fin.upE,fin.commodityImportCost482,fin.commodityExportGold482,fin.nightOpsCost487,fin.parkingRevenue491],
      flows:()=>Object.values(economy482?.commodities||{}).map(q=>[q.imports,q.demand,q.importCost]),
      countDraws:()=>{const source=R;let draws=0,first=[];
        R=()=>{
          const v=source(),trial=window.qaDay?.trials.at(-1);
          if(trial && trial[4]===draws && trial.length===5) trial.push(v);
          if(first.length<9) first.push(v);
          draws++;
          return v;
        };
        window.qaCount=()=>draws;
        return ()=>({draws,first:[...first]});},`);
  }
  fs.writeFileSync(path.join(root,file),data,{flag:'wx'});
}
const {withGame,sleep}=createRequire(import.meta.url)(path.join(root,'harness.js'));
const views=[['mid_day',36,36,.75,.5],['mid_night',36,36,.75,.02],
  ['near_day',36,36,1.5,.5],['near_night',36,36,1.5,.02],
  ['home_day',12,12,2,.5],['home_dusk',12,12,2,.73],
  ['home_night',12,12,2,.02],['far_day',22,44,.45,.5]];
const save=(file,data)=>fs.writeFileSync(path.join(out,file),data);
const r=await withGame({port:process.argv.includes('--facts')?8213:8199, fresh:true,log:console.log},async ({cdp})=>{
  const run=async(fn,...args)=>cdp.evalJs('('+fn.toString()+')(...'+JSON.stringify(args)+')');
  const resize=async(width,height,mobile=false)=>{
    await cdp.send('Emulation.setDeviceMetricsOverride',{width,height,mobile,deviceScaleFactor:1});
    await sleep(500);
  };
  const shot=async(name)=>save(name+'.png',Buffer.from((await cdp.send('Page.captureScreenshot',{format:'png'})).data,'base64'));
  await resize(1280,800);
  if(process.argv.includes('--facts')){
    const facts=await run(()=>{
      const cases=[];
      for(const [seed,x,y] of [[777,24,37],[22,20,42]]){
        GV.setSpeed(0);GV.setDiff(1);GV.setMapSize(72);GV.newWorldSeeded(seed);GV.setSpeed(0);
        if(GV.diff()!==1) throw Error("Expected standard difficulty");
        const start=GV.stats(),failures=[],meter=GV.countDraws();
        function put(tool,u,v){
          if(!GV.place(tool,x+u,y+v))failures.push([tool,u,v]);
        }
        put('plant',24,0);
        for(let i=0;i<24;i++)put('road',i,0);
        for(const v of [-2,-1,1,2])for(let u=1;u<=22;u++)put(u<11?'zr':u<16?'zc':'zi',u,v);
        put('water',-1,0);
        const rows=[],detail=[];
        for(let d=0;d<=30;d++){
          window.qaDay={trials:[],finance:GV.priorFinance()};
          if(d)GV.step(1);
          const {pop,jobs,day,money,roads,zones,buildings,poweredBld,happy,dem}=GV.stats();
          const {economy,fin,goods}=GV.t481();
          const movement=GV.t491().mobility;
          const lots=[];
            for(let v=-2;v<=2;v++)for(let u=1;u<=22;u++){
              const b=GV.tile(x+u,y+v).bld;
              if(b&&b.k<=3)lots.push([(y+v)*72+x+u,b.k,b.den??0,b.we??0]);
            }
            const roots=lots.map(([i])=>{
              const x=i%72,y=Math.floor(i/72),b=GV.tile(x,y).bld;
              return {i,x,y,k:b.k,lv:b.lv,pw:b.pw,wa:b.wa,den:b.den,we:b.we,...GV.details(i)};
            });
            detail.push(JSON.parse(JSON.stringify({day,roots,movement,...GV.ledger(),...window.qaDay})));
            rows.push({day,money,pop,jobs,roads,zones,buildings,poweredBld,happy,dem,fin,goods,lots,bill:GV.bill(),flows:GV.flows(),...meter(),
            labor:economy.labor,retail:economy.consumption?.retailCapacity,
            trips:movement?.totalTrips,served:movement?.servedTrips});
        }
        cases.push({seed,x,y,start,failures,rows,detail});
        window.qaDay=null;
      }
      GV.metroArtSeedWorld516(5162026);GV.setSpeed(0);GV.forceDraw();
      const styles=[],blocks=[];
      for(let y=0;y<72;y++)for(let x=0;x<72;x++){
        const b=GV.tile(x,y).bld;
        if(!b||b.ref)continue;
        styles.push([y*72+x,b.v||0]);
        if(b.k<=3){
          const g=GV.queryLot(x,y);
          if(g)blocks.push([y*72+x,g.w,g.h,g.lv,g.v]);
        }
      }
      return {styles,blocks,cases};
    });
    save('styles.json',JSON.stringify(facts.styles));
    save('blocks.json',JSON.stringify(facts.blocks));
    save('causal.json',JSON.stringify(facts.cases.map(({seed,detail})=>({seed,detail}))));
    save('market.json',JSON.stringify(facts.cases.map(({detail,...summary})=>summary)));
    console.log('styles',facts.styles.length,'blocks',facts.blocks.length);
    for(const c of facts.cases)console.log(c.seed,c.start.money,'failed actions',c.failures.length,JSON.stringify(c.rows[30]));
    return true;
  }
  const info=await run(()=>{
    GV.setSpeed(0); GV.setMapSize(72); GV.newWorldSeeded(777); GV.forceDraw();
    const counts={};
    for(let y=0;y<72;y++)for(let x=0;x<72;x++){
      const q=GV.tile(x,y); const k=[q.t,!!q.tree,q.el].join(':');
      counts[k]=(counts[k]||0)+1;
    }
    return {counts,center:GV.center(),n:GV.N(),tile:GV.tile(36,36)};
  });
  save('terrain.json',JSON.stringify(info));console.log('terrain', JSON.stringify(info).slice(0,1200));
  const phase=()=>run(()=>{GV.lookAt(43,40);GV.art574.zoom574(1);GV.setVisT(GV.art574.cycle574()*.38);GV.forceDraw();return GV.center()});
  console.log('desktop',await phase());
  await shot('new-city');
  await resize(390,844,true);console.log("portrait",await phase());await shot('mobile');
  await resize(1280,800);
  const cells=await run(()=>{
    GV.metroArtSeedWorld516(5162026);GV.setSpeed(0);
    const cells=[];
    for(let y=0;y<72;y++)for(let x=0;x<72;x++){
      const t=GV.tile(x,y);
      cells.push([t.t,Number(!!t.tree),t.el||0,t.road?t.rc+1:0,t.rail||0,t.bld?.k||0,t.bld?.lv||0,t.bld?.sz||0,Number(!!t.water)]);
    }
    return cells;
  });
  save('tiles.json',JSON.stringify(cells));
  console.log('buildings',...new Set(cells.map(c=>c[5])));
  await sleep(1200);
  for(const [name,x,y,z,ph] of views) {
    const im=await run((x,y,z,ph)=>{
      GV.lookAt(x,y);GV.art574.zoom574(z);GV.setVisT(GV.art574.cycle574()*ph);GV.forceDraw();
      const canvas=document.querySelector('#game');
      return {png:canvas.toDataURL('image/png').split(',')[1],width:canvas.width,height:canvas.height};
    },x,y,z,ph);
    save(name+'.png',Buffer.from(im.png,'base64'));console.log(name,im.width,im.height);
  }
  return true;
});
if (!r.ok||!r.result) throw Error(r.fails.join(', '));