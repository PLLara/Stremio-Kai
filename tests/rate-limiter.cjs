// Deterministic local-provider checks. No HTTP requests or wall-clock sleeps.
const { strict: assert } = require('node:assert');
const { test } = require('node:test');
const vm = require('node:vm');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');

function setup() {
    const timers = new Map(), requests = [];
    let now = 0, id = 0;
    const window = { MetadataModules: { config: { METADATA_CONFIG: { timeout: 4000 } } } };
    const context = {
        window, AbortController, performance: { now: () => now },
        setTimeout(fn, delay) {
            timers.set(++id, { time: now + delay, fn });
            return id;
        },
        clearTimeout: key => timers.delete(key),
        async fetch(url, options) {
            requests.push([url, now]);
            if (url === 'failure') throw new Error('offline');
            if (url === 'timeout') return new Promise((_, reject) => {
                options.signal.addEventListener('abort', () => reject(options.signal.reason));
            });
            return { ok: true, json: async () => url };
        },
    };
    const source = join(__dirname, '../portable_config/webmods/Metadata/Services/rate-limiter.js');
    vm.runInNewContext(readFileSync(source, 'utf8'), context);
    const queue = new window.MetadataModules.rateLimiter.GlobalRateLimiter();
    async function tick(ms) {
        const until = now + ms;
        // Flush promise continuations before selecting the earliest scheduled work.
        for (;;) {
            await new Promise(setImmediate);
            const next = Array.from(timers.entries()).sort((a,b) => a[1].time - b[1].time)[0];
            if (!next || next[1].time > until) break;
            timers.delete(next[0]);
            now = next[1].time;
            next[1].fn();
        }
        now = until;
    }
    return { queue, tick, requests, timers };
}

test('idle queues sleep, priority requests keep provider spacing, providers are independent', async () => {
    const { queue, tick, requests, timers } = setup();
    assert.equal(timers.size, 0);
    const all = Promise.all([
        queue.makeRequest('imdb', 'first'),
        queue.makeRequest('imdb', 'last'),
        queue.makeRequest('imdb', 'urgent', {}, true),
        queue.makeRequest('cinemeta', 'other'),
        queue.makeRequest('cinemeta', 'again'),
    ]);
    await tick(400);
    assert.deepEqual(await all, ['first', 'last', 'urgent', 'other', 'again']);
    assert.deepEqual(requests, [['first',0], ['other',0], ['again',50], ['urgent',200], ['last',400]]);
    assert.equal(timers.size, 0);
});

test('failed requests and timeouts release queue and cancel their watchdog', async () => {
    const { queue, tick, requests, timers } = setup();
    const all = Promise.allSettled(['failure','timeout','recovered'].map(u=>queue.makeRequest('haglund', u)));
    await tick(4500);
    const [first, second, last] = await all;
    assert.equal(first.reason.message, 'offline');
    assert.equal(second.reason.message, 'Timeout');
    assert.equal(last.value, 'recovered');
    assert.deepEqual(requests.map(r=>r[1]), [0, 500, 4500]);
    assert.equal(timers.size, 0);
});

test('daily cap rejects queued excess requests and permits the next day', async () => {
    const { queue, tick, requests, timers } = setup();
    const api = queue.apis.imdbScraper;
    api.dailyCount = api.dailyLimit - 2;
    const all = Promise.allSettled(['a','b','c'].map(u=>queue.makeRequest('imdbScraper', u)));
    await tick(500);
    assert.deepEqual((await all).map(r=>r.status), ['fulfilled','fulfilled','rejected']);
    assert.equal(requests.length, 2);
    api.dailyResetTime = Date.now() - 1;
    assert.equal(await queue.makeRequest('imdbScraper','tomorrow'), 'tomorrow');
    await tick(0);
    assert.equal(api.dailyCount, 1);
    assert.equal(timers.size, 0);
});
