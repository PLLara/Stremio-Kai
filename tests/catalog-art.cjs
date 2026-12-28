const assert = require('node:assert/strict');
const { test } = require('node:test');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');

function fixture() {
    const window = { HeroPlugin: { Config: { MOVIE_CATALOG_URL: 'movie', SERIES_CATALOG_URL: 'series' } } };
    const loads = [];
    let time = 0;
    class MockImage {
        set src(url) {
            if (url) loads.push({ image: this, url });
        }
    }
    const context = vm.createContext({window, performance: {now: () => time},
        Image: MockImage, setTimeout, clearTimeout});
    for (const file of ['Metadata/Utils/title-utils.js', 'UI/Hero Banner/modules/catalog-service.js']) {
        vm.runInContext(readFileSync(join(__dirname, '../portable_config/webmods', file), 'utf8'), context);
    }
    window.MetadataModules.ready = true;
    return { images: window.MetadataModules.imageUtils.ImageUtils, loads,
        service: window.HeroPlugin.catalogService, tick: ms => {time += ms;} };
}

test('coalesces probes, retries failures, expires and bounds successful results', async () => {
    const { images, loads, tick } = fixture();
    const a = images.validateUrl('film');
    assert.equal(images.validateUrl('film'), a);
    assert.equal(loads.length, 1);
    loads.pop().image.onerror();
    assert.equal(await a, false);
    const b = images.validateUrl('film');
    loads.pop().image.onload();
    assert.equal(await b, true);
    assert.equal(await images.validateUrl('film'), true);
    assert.equal(loads.length, 0);
    tick(300001);
    const c = images.validateUrl('film');
    loads.pop().image.onload();
    assert.equal(await c, true);
    for (let i = 0; i < 130; i++) {
        const check = images.validateUrl(String(i));
        loads.pop().image.onload();
        assert.equal(await check, true);
    }
    assert.equal(images.validated.size, 128);
    assert.equal(images.validated.has('film'), false);
    assert.equal(images.pending.size, 0);
    assert.equal(await images.validateUrl('timeout', 1), false);
    assert.equal(images.pending.size, 0);
});

for (const mixed of [true, false]) {
    test('keeps order, limit and bounded concurrency with ' + (mixed ? 'two sources' : 'one source'), async () => {
        const { service } = fixture();
        if (!mixed) service.config.SERIES_CATALOG_URL = null;
        const calls = [];
        let active = 0, peak = 0;
        service.fetchCatalog = async type => Array.from({length: 30}, (_,i) => ({ id: type + '-' + i }));
        service.processCatalog = async list => list.map(item => item.id);
        service.preValidateBackground = async id => {
            calls.push(id);
            peak = Math.max(peak, ++active);
            // Deliberately finish odd entries before even ones.
            if (+id.split('-')[1] % 2 === 0) await new Promise(setImmediate);
            else await Promise.resolve();
            active--;
            return !id.endsWith('-0');
        };
        const result = await service.getMoviesAndSeries();
        const expected = Array.from({length:20}, (_,i) => {
            if (!mixed) return 'movie-' + (i+1);
            return (i % 2 ? 'series-' : 'movie-') + (1+Math.floor(i/2));
        });
        assert.deepEqual(Array.from(result), expected);
        assert.equal(peak, 4);
        assert.equal(calls.length, mixed ? 22 : 21);
    });
}
