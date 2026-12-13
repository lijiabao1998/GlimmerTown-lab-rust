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
    const html=bytes.toString('utf8');
    if(html.split(mark).length!==2)throw Error('Unexpected QA export point');
    // Wrap only the isolated test world's random stream. Read the count,
    // keeping the draw order, values and all player data untouched.
    data=html.replace(mark,mark+`queryLot:(x,y)=>rciBlockOrigin547(x,y),
      bill:()=>[fin.upR,fin.upW,fin.upE,fin.commodityImportCost482,fin.commodityExportGold482,fin.nightOpsCost487,fin.parkingRevenue491],
      flows:()=>Object.values(economy482?.commodities||{}).map(q=>[q.imports,q.demand,q.importCost]),
      countDraws:()=>{const source=R;let draws=0,first=[];
        R=()=>{const v=source();if(first.length<9) first.push(v);draws++;return v;};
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
const r=await withGame({port:8199, fresh:true,log:console.log},async ({cdp})=>{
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
        const rows=[];
        for(let d=0;d<=30;d++){
          if(d)GV.step(1);
          const {pop,jobs,day,money,roads,zones,buildings,poweredBld,happy,dem}=GV.stats();
          const {economy,fin,goods}=GV.t481();
          const movement=GV.t491().mobility;
          const lots=[];
            for(let v=-2;v<=2;v++)for(let u=1;u<=22;u++){
              const b=GV.tile(x+u,y+v).bld;
              if(b&&b.k<=3)lots.push([(y+v)*72+x+u,b.k,b.den??0,b.we??0]);
            }
            rows.push({day,money,pop,jobs,roads,zones,buildings,poweredBld,happy,dem,fin,goods,lots,bill:GV.bill(),flows:GV.flows(),...meter(),
            labor:economy.labor,retail:economy.consumption?.retailCapacity,
            trips:movement?.totalTrips,served:movement?.servedTrips});
        }
        cases.push({seed,x,y,start,failures,rows});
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
    save('market.json',JSON.stringify(facts.cases));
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