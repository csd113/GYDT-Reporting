'use strict';
// Drive the shipped queue entry point. No browser, network or fixture uploads.
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const elements = new Map();
const requests = [];
const timers = new Map();
const pages = [];
async function fetch(url, {body}) {
    const cursor = body.get('before');
    pages.push(cursor);
    return {ok: true, json: async () => ({
        day: '2026-11-23', rows: [], queue: [], total: 30,
        before: cursor, next_before: cursor ? 0 : 26, seconds_to_midnight: 6000,
    })};
}
let serial = 0;
class Element extends EventTarget {
    style = {};
    dataset = {};
    classList = {toggle() {}, remove() {}};
    children = [];
    isConnected = true;
    querySelector(key) {
        if (!elements.has(key)) elements.set(key, new Element());
        return elements.get(key);
    }
    querySelectorAll() { return []; }
    createElement() { return new Element(); }
    setAttribute() {}
    removeAttribute() {}
    hasAttribute() { return false; }
    append(...nodes) { this.children.push(...nodes); }
    replaceChildren(...nodes) { this.children = nodes; }
    replaceWith() {}
    cloneNode() { return new Element(); }
    find(label) {
        if (this.textContent === label && !this.disabled) return this;
        for (const child of this.children) {
            const found = child?.find?.(label);
            if (found) return found;
        }
    }
}
class Request extends EventTarget {
    upload = new EventTarget();
    open() {}
    send(fields) { this.mode = fields.get('mode'); requests.push(this); }
    abort() { this.dispatchEvent(new Event('abort')); }
    answer(state) {
        this.responseText = JSON.stringify({state, message: state});
        this.dispatchEvent(new Event('load'));
    }
}
const document = new Element();
document.hidden = true;
const form = document.querySelector('#gydt-import-queue');
form.elements = {_wpnonce: {value: 'synthetic'}};
form.dataset.limit = 5000;
const input = document.querySelector('#gydt-sample-zip');
const list = document.querySelector('#gydt-queue-items');
const window = new Element();
window.setInterval = () => {};
vm.runInNewContext(fs.readFileSync(process.argv[2], 'utf8'), {
    document, window, fetch, AbortController, FormData: Map, XMLHttpRequest: Request,
    setTimeout(fn, ms) { timers.set(++serial, {fn, ms}); return serial; },
    clearTimeout(id) { timers.delete(id); },
});
async function step(fn) { fn(); await new Promise(resolve => setImmediate(resolve)); }
function click(label) { list.find(label).dispatchEvent(new Event('click')); }
function start() {
    input.files = [{name:'one.zip', size:100}, {name:'two.zip', size:100}];
    input.dispatchEvent(new Event('change'));
}
async function test() {
    start();
    requests.at(-1).upload.dispatchEvent(new Event('load'));
    await step(() => click('Stop waiting'));
    assert.equal(requests.length, 1);
    await step(() => click('Check again'));
    assert.equal(requests.at(-1).mode, 'preview');
    await step(() => requests.at(-1).answer('ready'));
    assert.equal(requests.length, 2);
    await step(() => click('Import this ZIP'));
    assert.equal(requests.at(-1).mode, 'import');
    await step(() => requests.at(-1).answer('conflict'));
    assert.equal(requests.length, 4);
    await step(() => [...timers.values()].find(t => t.ms === 60000).fn());
    assert.equal(requests.length, 4);
    await step(() => click('Check again'));
    await step(() => requests.at(-1).answer('duplicate'));
    assert.equal(input.disabled, false);
    assert.deepEqual(requests.map(r => r.mode), ['import','preview','import','import','preview']);
    start();
    await step(() => requests.at(-1).answer('busy'));
    assert(!list.find('Check again'));
    await step(() => [...timers.values()].find(t => t.ms === 2000).fn());
    assert(list.find('Check again'));
    await step(() => click('Stop batch'));
    assert.equal(requests.length, 6);
    assert.equal(input.disabled, false);
    start();
    await step(() => requests.at(-1).answer('cleanup'));
    assert(list.find('Media review needed'));
    assert.equal(requests.length, 7);
    await step(() => click('Check again'));
    await step(() => requests.at(-1).answer('cleanup'));
    assert(!list.find('Import this ZIP'));
    await step(() => click('Check again'));
    await step(() => requests.at(-1).answer('ready'));
    assert.deepEqual(requests.slice(6).map(r => r.mode), ['import', 'preview', 'preview']);
    await step(() => click('Import this ZIP'));
    await step(() => requests.at(-1).answer('failed'));
    assert.deepEqual(requests.slice(9).map(r => r.mode), ['import', 'import']);
    await step(() => requests.at(-1).answer('imported'));
    assert.equal(input.disabled, false);
    console.log('Incomplete cleanup paused writes until a read-only check and explicit retry. Ordinary rejection advanced.');
    const press = id => document.querySelector('#gydt-history-' + id).dispatchEvent(new Event('click'));
    await step(() => press('refresh'));
    assert.deepEqual(pages, [0]);
    assert.equal(document.querySelector('#gydt-history-total').textContent, '30 uploads today');
    await step(() => press('next'));
    assert.deepEqual(pages, [0, 26]);
    await step(() => press('first'));
    assert.deepEqual(pages, [0, 26, 0]);
    console.log('History requests one page at a time.');
    console.log('Queue paused on cancel, timeout and lock contention. Checks never resubmitted a write.');
}
test().catch(error => { console.error(error); process.exitCode = 1; });
