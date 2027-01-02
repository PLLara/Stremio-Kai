"use strict";
// Use the torrent modules from Kai 4.8.0 without starting its desktop shell,
// remote-control endpoints, network discovery services or update mechanism.
const fs = require("fs"), crypto = require("crypto"), vm = require("vm");
const path = require("path"), http = require("http");
const lines = require("readline").createInterface({input:process.stdin});
const output = v => process.stdout.write(JSON.stringify(v) + "\n");
const code = fs.readFileSync(path.join(path.dirname(process.execPath),"server.js"));
if (crypto.createHash("sha256").update(code).digest("hex") !==
    "fcc4c5e620effda04c9e1d29a76aa087ec86fd08a747cdcbdccc5bb8f0ec4818") {
    throw Error("Kai 4.8.0 server required");
}
let load;
const bundle = code.toString().replace("__webpack_require__(__webpack_require__.s = 564)", "capture(__webpack_require__)");
vm.compileFunction(bundle, ["require","capture","__dirname","__filename"])(
    require, value => load=value, __dirname, __filename);
const engine = load(172);
engine.engine = load(816);
lines.on("close",()=>process.exit(0));
lines.once("line", input => {
    const {hash, index, trackers} = JSON.parse(input);
    if (!/^[0-9a-f]{40}$/.test(hash)) process.exit(1);
    const timeout = setTimeout(()=>process.exit(2),60000);
    const sources = trackers.map(t=>"tracker:"+t).concat("dht:"+hash);
    engine.getDefaults = () => ({
        path:process.cwd(), peerSearch:{min:10,max:45,sources},
        dht:false, tracker:false, connections:35, virtual:true
    });
    engine.create(hash, {}, (err, active) => {
        if (err) process.exit(3);
        const files=active.torrent.files;
        const videos=files.map((f,i)=>({name:f.name,length:f.length,index:i}))
            .filter(f=>/\.(mkv|mp4|webm|m4v|avi|mov|m2ts|ts|mpeg|mpg|wmv|flv|ogv)$/i.test(f.name) && f.length>0 &&
                       (index==null || index===f.index)).sort((a,b)=>b.length-a.length);
        if (!videos.length) process.exit(4);
        const app = engine.app(), key=crypto.randomBytes(20).toString("hex");
        let playing=videos[0];
        const server=http.createServer((req,res)=>{
            const video=videos.find(v=>req.url==="/"+key+"/"+v.index);
            if(!video || req.headers.origin || !["GET","HEAD"].includes(req.method)) {
                res.writeHead(404).end();return;
            }
            playing=video;
            req.url="/"+hash+"/"+video.index;
            app(req,res);
        });
        server.listen(0,"127.0.0.1",()=>{
            clearTimeout(timeout);
            output({base:"http://127.0.0.1:"+server.address().port+"/"+key,files:videos});
            // Velocidade, pares e trechos prontos do vídeo aberto, de 0 a 1.
            setInterval(()=>{
                const {offset,length}=files[playing.index], size=active.torrent.pieceLength, have=[];
                const last=Math.floor((offset+length-1)/size);
                for(let i=Math.floor(offset/size);i<=last;i++) {
                    if(!active.bitfield.get(i)) continue;
                    const from=Math.max(0,(i*size-offset)/length), to=Math.min(1,((i+1)*size-offset)/length);
                    const before=have[have.length-1];
                    if(before && from-before[1]<1e-9) before[1]=to; else have.push([from,to]);
                }
                output({speed:active.swarm.downloadSpeed(),peers:active.swarm.wires.length,have:have.slice(0,400)});
            },1000);
        });
    });
});
