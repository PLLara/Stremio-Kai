"use strict";
// Run with Kai 4.8.0's stremio-runtime in a fresh temp directory containing only test.mkv.
const fs = require("fs");
const net = require("net");
const http = require("http");
const vm = require("vm");
const path = require("path");
const crypto = require("crypto");
const assert = require("assert");
const host = "127.0.0.1";
const source = fs.readFileSync(path.join(path.dirname(process.execPath), "server.js"));
assert.equal(crypto.createHash("sha256").update(source).digest("hex"),
    "fcc4c5e620effda04c9e1d29a76aa087ec86fd08a747cdcbdccc5bb8f0ec4818");
const data = fs.readFileSync("test.mkv");
const block = 262144;
const pieces = [];
for (let i = 0; i < data.length; i += block)
    pieces.push(crypto.createHash("sha1").update(data.subarray(i, i + block)).digest());
const info = {name:"Filme local.mkv", length:data.length, private:1, "piece length":block,
              pieces:Buffer.concat(pieces)};

// Never launch the product entry point or its update, discovery or network services.
let modules;
const script = source.toString().replace("__webpack_require__(__webpack_require__.s = 564)",
                                          "capture(__webpack_require__)");
const seed = net.createServer();
const original = net.Socket.prototype.connect;
net.Socket.prototype.connect = function(...args) {
    const [options] = Array.isArray(args[0]) ? args[0] : net._normalizeArgs(args);
    assert.equal(options.host, host);
    assert.equal(Number(options.port), seed.address().port);
    return original.apply(this, args);
};
require("dgram").createSocket = () => { throw Error("UDP not allowed"); };
vm.compileFunction(script, ["require", "capture", "__dirname", "__filename"])(
    require, load => modules = load, __dirname, __filename);
const engineFS = modules(172), Wire = modules(824);
const torrent = modules(303)(modules(195).encode({info}));
assert.equal(torrent.announce.length, 0);
const hash = torrent.infoHash;
engineFS.engine = modules(816);
engineFS.getDefaults = () => ({dht:false, tracker:false, peerSearch:false, path:process.cwd()});
const app = engineFS.app();
let sent = 0;
const requests = [];
const server = http.createServer((req, res) => {
    if (!["HEAD","GET"].includes(req.method) ||
        !["/" + hash + "/0","/" + hash + "/stats.json"].includes(req.url)) {
        res.writeHead(404).end();
        return;
    }
    res.once("close", () => {
        if (!req.headers["user-agent"] && req.url.endsWith("/0")) {
            requests.push([req.headers.range || "", res.statusCode]);
        }
        fs.writeFileSync("stats.json", JSON.stringify({sent, requests}));
    });
    app(req, res);
});
seed.on("connection", socket => {
    const wire = new Wire();
    socket.pipe(wire).pipe(socket);
    wire.on("handshake", id => {
        assert.equal(id.toString("hex"), hash);
        wire.handshake(hash, Buffer.alloc(20, 42));
        const available = Buffer.alloc(Math.ceil(pieces.length/8), 255);
        if (pieces.length % 8) available[available.length - 1] <<= (8 - pieces.length % 8);
        wire.bitfield({buffer:available});
        wire.unchoke();
    });
    let due = 0;
    wire.on("request", (i, offset, length, reply) => {
        const start = i * block + offset;
        const bytes = data.subarray(start, start + length);
        due = Math.max(Date.now(), due) + 19;
        setTimeout(() => { sent += bytes.length; reply(null, bytes); }, due - Date.now());
    });
});
seed.listen(0, host, () => {
    engineFS.create(hash, {torrent}, (err, engine) => {
        assert.ifError(err);
        engine.swarm.add(host + ":" + seed.address().port);
        server.listen(11470, host, () => {
            fs.writeFileSync("ready", "http://" + host + ":11470/" + hash + "/0");
            console.log("Local private torrent ready", hash, pieces.length, "pieces");
        });
    });
});
setTimeout(() => process.exit(2), 75000);
