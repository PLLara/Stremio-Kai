"use strict";
// Test-only hook in an isolated copy. Reuse the suite's synthetic BitTorrent
// wire peer and disable UDP and external connections before creating an engine.
module.exports = (load, engine) => {
    const fs=require("fs"), net=require("net"), crypto=require("crypto");
    const path=require("path"), assert=require("assert"), host="127.0.0.1";
    const data=fs.readFileSync(path.join(__dirname,"test.mkv"));
    const block=262144, pieces=[];
    for(let i=0;i<data.length;i+=block)
        pieces.push(crypto.createHash("sha1").update(data.subarray(i,i+block)).digest());
    const torrent=load(303)(load(195).encode({info:{
        name:"Cena de ação.mkv",length:data.length,private:1,"piece length":block,pieces:Buffer.concat(pieces)
    }}));
    const hash=torrent.infoHash, Wire=load(824);
    let sent=0;
    // INJECT_SEED
    const create=engine.create.bind(engine);
    engine.create=(_,opts,cb)=>seed.listen(0,host,()=>{
        engine.getDefaults=()=>({path:process.cwd(),dht:false,tracker:false,peerSearch:false,virtual:true});
        create(hash,{torrent},(err,active)=>{
            assert.ifError(err);
            active.swarm.add(host+":"+seed.address().port);
            cb(null,active);
        });
    });
    const app=engine.app.bind(engine);
    engine.app=()=>{
        const handle=app();
        return (req,res)=>{
            req.url=req.url.replace(/^\/[a-f0-9]{40}\//,"/"+hash+"/");
            handle(req,res);
        };
    };
};
