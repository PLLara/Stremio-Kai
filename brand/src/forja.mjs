// node forja.mjs capeta.js saida.json-de-pedidos pasta
import {chromium} from 'playwright';import http from 'node:http';import fs from 'node:fs';
const [,,js,ped,out]=process.argv;const s=http.createServer((q,r)=>q.url==='/'?r.writeHead(200,{'content-type':'text/html'}).end('x'):r.writeHead(200,{'content-type':'text/javascript'}).end(fs.readFileSync(js))).listen(0);await new Promise(r=>s.on('listening',r));
const b=await chromium.launch({headless:false,channel:'chrome',args:['--use-angle=gl']});const p=await b.newPage();p.on('pageerror',e=>console.log(e.message));await p.goto(`http://127.0.0.1:${s.address().port}/`);
const L=JSON.parse(fs.readFileSync(ped,'utf8'));const t=Date.now();
await p.evaluate(async()=>{const m=await import('/p.js');window.k=document.createElement('canvas');window.f=m.criarCapeta(k);});
for(const o of L){const d=await p.evaluate(o=>{k.width=k.height=o.t||400;f(o);return k.toDataURL('image/png')},o);fs.writeFileSync(`${out}/${o.n}.png`,Buffer.from(d.split(',')[1],'base64'))}
console.log(L.length,'em',Date.now()-t,'ms');await Promise.race([b.close(),new Promise(r=>setTimeout(r,3000))]);process.exit(0);
