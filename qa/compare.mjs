// Local comparison tool. No web fonts, uploads or outside image URLs.
import {readFileSync as read,writeFileSync as write} from 'node:fs';
import {inflateSync} from 'node:zlib';

const pairs=[
 ['mid_day','都心正午','36,36 · 0.75× · .50'],
 ['mid_night','都心深夜','36,36 · 0.75× · .02'],
 ['near_day','港區正午','36,36 · 1.50× · .50'],
 ['near_night','港區深夜','36,36 · 1.50× · .02'],
 ['home_day','住宅正午','12,12 · 2.00× · .50'],
 ['home_dusk','住宅日落','12,12 · 2.00× · .73'],
 ['home_night','住宅深夜','12,12 · 2.00× · .02'],
 ['far_day','全景正午','22,44 · 0.45× · .50'],
 ['new-city','桌面新城','43,40 · 1.00× · .38','desktop-new'],
 ['mobile','直式新城','43,40 · 1.00× · .38','phone-new']
];
function rgb(path){
 const data=read(path),w=data.readUInt32BE(16),h=data.readUInt32BE(20),n=({2:3,6:4})[data[25]];
 if(!n||data[24]!==8||data[28]!==0||w>4096||h>4096)throw Error('Unsupported PNG '+path);
 const chunks=[];
 for(let i=8;i<data.length;){
   const len=data.readUInt32BE(i);
   if(data.toString('ascii',i+4,i+8)==='IDAT')chunks.push(data.subarray(i+8,i+8+len));
   i+=12+len;
 }
 const stride=n*w,buf=inflateSync(Buffer.concat(chunks),{maxOutputLength:(stride+1)*h});
 const pixels=Buffer.alloc(w*h*3);
 let j=0;
 for(let y=0;y<h;y++){
   const start=y*(stride+1)+1,filter=buf[start-1];
   for(let i=0;i<stride;i++){
     const k=start+i,a=i>=n?buf[k-n]:0,b=y?buf[k-stride-1]:0,c=i>=n&&y?buf[k-stride-1-n]:0;
     let pred=0;
     if(filter===1)pred=a;
     if(filter===2)pred=b;
     if(filter===3)pred=(a+b)>>1;
     if(filter===4){
       const s=a+b-c,da=Math.abs(s-a),db=Math.abs(s-b),dc=Math.abs(s-c);
       pred=da<=db&&da<=dc?a:db<=dc?b:c;
     }
     if(filter>4)throw Error('Invalid row filter');
     buf[k]+=pred;
     if(i%n<3)pixels[j++]=buf[k];
   }
 }
 return {w,h,pixels};
}
let metrics='capture,width,height,mae_rgb_0_to_255\n';
const sections=pairs.map(([key,name,view,right])=>{
 const a='reference/'+key+'.png',b='aligned/'+(right??key)+'.png';
 const A=rgb('target/'+a),B=rgb('target/'+b);
 if(A.w!==B.w||A.h!==B.h)throw Error('Wrong dimensions '+key+' '+A.w+'x'+A.h+' / '+B.w+'x'+B.h);
 let sum=0;
 for(let i=0;i<A.pixels.length;i++)sum+=Math.abs(A.pixels[i]-B.pixels[i]);
 const mae=(sum/A.pixels.length).toFixed(2);
 metrics+=[key,A.w,A.h,mae].join(',')+'\n';
 return '<section id="'+key+'"><h2>'+name+' <span>'+view+'　'+A.w+' × '+A.h+'　MAE '+mae+'</span></h2><div>'+
 [a,b].map((url,i)=>'<figure><figcaption>'+(i?'Rust · Bevy':'Lab · T793')+'</figcaption><a href="'+url+'"><img src="'+url+'" alt="'+name+'"></a></figure>').join('')+'</div></section>';
});
write('target/compare.html','<!doctype html><html lang="zh-Hant"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>微光小鎮 · 畫面驗收</title>'+
 '<style>body{max-width:2700px;margin:auto;padding:3vw;background:#10192a;color:#f1f6ff;font:16px system-ui}div{display:flex;gap:1%}figure{width:49.5%;margin:0}h1{color:#ffde8a}span,figcaption,p{color:#acc2df;font-size:15px}a{color:#83e7d7;margin-right:1em}img{display:block;max-width:100%;margin:.5em auto;image-rendering:pixelated}section{margin-top:2em}h2 span{display:inline-block}</style>'+
 '<h1>微光小鎮　畫面驗收</h1><p>前八組取自 5162026 展示地圖，沒有介面。最後兩組為種子 777 新城，保留操作介面。點圖看原始大小。MAE 為每個 RGB 通道絕對誤差的平均值，範圍 0 到 255。</p>'+
 pairs.map(([k,s])=>'<a href="#'+k+'">'+s+'</a>').join('')+sections.join('')+'</html>');
write('target/metrics.csv',metrics);
console.log(metrics);