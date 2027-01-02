// Renderiza as deixas da ruido (github.com/AnaArsonist/ruido, licença MIT) em WAV para o app.
// node sons.mjs <pasta packages/ruido> <native/assets/sons>
import {chromium} from 'playwright';import http from 'node:http';import fs from 'node:fs';import path from 'node:path';import {stripTypeScriptTypes} from 'node:module';
const [,,fonte,saida]=process.argv,HZ=48000;fs.mkdirSync(saida,{recursive:true});
// nome, deixa, opções e quantas variações. Deixas repetidas nunca soam iguais, então levam mais de uma.
const PEDIDOS=[
  ['tap','tap',{},3],['tap-leve','tap',{emphasis:'subtle'},3],['tap-forte','tap',{emphasis:'strong'},2],['tap-solta','tap:release',{},2],
  ['type','type',{},4],['type-espaco','type:Space',{},2],['type-apaga','type:Backspace',{},2],['type-enter','type:Enter',{},1],
  ['select','select',{},3],['toggle-liga','toggle',{},2],['toggle-desliga','toggle',{pitch:-4},2],
  ['open','open',{},2],['open-leve','open',{emphasis:'subtle'},2],['close','close',{},2],['close-leve','close',{emphasis:'subtle'},2],
  ['success-leve','success',{emphasis:'subtle'},1],['success','success',{},1],['success-forte','success',{emphasis:'strong'},1],
  ['warning','warning',{},1],['warning-leve','warning',{emphasis:'subtle'},1],['error','error',{},1],['notify','notify',{},1]];
const s=http.createServer((q,r)=>{
  if(q.url==='/')return r.writeHead(200,{'content-type':'text/html'}).end('ruido');
  const f=path.join(fonte,q.url.replace(/\.js$/,'.ts'));
  if(!f.startsWith(path.normalize(fonte))||!fs.existsSync(f))return r.writeHead(404).end();
  r.writeHead(200,{'content-type':'text/javascript'}).end(stripTypeScriptTypes(fs.readFileSync(f,'utf8')));
}).listen(0,'127.0.0.1');await new Promise(r=>s.on('listening',r));
const b=await chromium.launch({channel:'chrome'});const p=await b.newPage();p.on('pageerror',e=>console.log(e.message));
await p.goto(`http://127.0.0.1:${s.address().port}/`);
const render=(cue,o)=>p.evaluate(async([cue,o,HZ])=>{
  const {renderToBuffer}=await import('/src/core/offline.js'),{plastic}=await import('/src/themes/plastic.js');
  const [n,k]=cue.split(':');const q=plastic.cues[n];const a=await renderToBuffer(k==='release'?q.release:k?q.keys[k]:q,{theme:plastic,sampleRate:HZ,...o});
  const l=a.getChannelData(0),r=a.getChannelData(1),m=new Float32Array(l.length);for(let i=0;i<m.length;i++)m[i]=(l[i]+r[i])/2;return Array.from(m);
},[cue,o,HZ]);
function grava(nome,x){
  const d=Buffer.alloc(44+x.length*2);d.write('RIFF',0);d.writeUInt32LE(36+x.length*2,4);d.write('WAVEfmt ',8);d.writeUInt32LE(16,16);d.writeUInt16LE(1,20);d.writeUInt16LE(1,22);
  d.writeUInt32LE(HZ,24);d.writeUInt32LE(HZ*2,28);d.writeUInt16LE(2,32);d.writeUInt16LE(16,34);d.write('data',36);d.writeUInt32LE(x.length*2,40);
  x.forEach((v,i)=>d.writeInt16LE(Math.max(-32768,Math.min(32767,Math.round(v*32767))),44+i*2));fs.writeFileSync(`${saida}/${nome}.wav`,d);
  const pico=x.reduce((a,v)=>Math.max(a,Math.abs(v)),0);console.log(nome.padEnd(18),`${(x.length/HZ*1000).toFixed(0)} ms`.padStart(8),`pico ${(20*Math.log10(pico||1e-9)).toFixed(1)} dB`);
}
let total=0;
for(const [nome,cue,o,n] of PEDIDOS)for(let i=0;i<n;i++){
  let x=await render(cue,{...o,seed:1984+i*7});let f=x.length;while(f>1&&Math.abs(x[f-1])<0.0004)f--;x=x.slice(0,f);
  const k=Math.min(240,f);for(let j=0;j<k;j++)x[f-1-j]*=j/k;grava(n>1?`${nome}-${i+1}`:nome,x);total+=f*2;
}
console.log('total',(total/1024).toFixed(0),'KB');
await Promise.race([b.close(),new Promise(r=>setTimeout(r,3000))]);process.exit(0);
