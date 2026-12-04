import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';
const source = fs.readFileSync(new URL('../src/privacy/notification_adapter.js', import.meta.url), 'utf8');
function setup({permission = 'granted', hold = true, fail = false} = {}) {
  const calls = [], shown = [], workers = [];
  class Notification {
    static permission = permission;
    static requestPermission() { return Promise.resolve(this.permission); }
    constructor(title, options) { shown.push([title, options]); this.title = title; }
  }
  class ServiceWorkerRegistration {
    showNotification(title, options) { workers.push([this, title, options]); return Promise.resolve('shown'); }
  }
  const context = vm.createContext({location: {protocol: 'https:', hostname: 'site.test'}, Notification, ServiceWorkerRegistration, EventTarget, report: (title, body) => {
    calls.push([title, body]); if (fail) throw Error('bridge unavailable'); return hold;
  }});
  vm.runInContext(`${source}(report); delete globalThis.report;`, context);
  return {context, calls, shown, workers, Notification};
}
test('held notification is synchronous, closed, and preserves original static API', async () => {
  const {context, calls, shown, Notification} = setup();
  const stand = vm.runInContext('new Notification("Hi", {body: "Body", tag: "tag", data: 42, icon: "icon"})', context);
  assert.ok(stand instanceof EventTarget);
  assert.equal(stand.title, 'Hi'); assert.equal(stand.body, 'Body'); assert.equal(stand.data, 42);
  assert.equal(stand.close(), undefined); assert.equal(stand.onshow, null);
  assert.deepEqual(calls, [['Hi', 'Body']]); assert.equal(shown.length, 0);
  assert.equal(context.Notification.prototype, Notification.prototype);
  assert.equal(await vm.runInContext('Notification.requestPermission()', context), 'granted');
  assert.throws(() => vm.runInContext('Notification("bad")', context), /new.*operator/);
  assert.equal(calls.length, 1);
});
test('permission denial never reports or bypasses the original constructor', () => {
  const {context, calls, shown} = setup({permission: 'denied'});
  vm.runInContext('new Notification("Denied")', context);
  assert.equal(calls.length, 0); assert.equal(shown.length, 1);
});
test('normal and failed bridge paths delegate unchanged to Chromium', () => {
  for (const config of [{hold: false}, {fail: true}]) {
    const {context, calls, shown} = setup(config);
    const value = vm.runInContext('new Notification(123, {body: 456})', context);
    assert.equal(value.title, 123); assert.equal(shown[0][0], 123);
    assert.deepEqual(calls, [['123', '456']]);
  }
});
test('service worker page calls report/hold or preserve receiver and promise', async () => {
  for (const hold of [true, false]) {
    const {context, calls, workers} = setup({hold});
    const result = await vm.runInContext('new ServiceWorkerRegistration().showNotification("Worker", {body: "Background"})', context);
    assert.equal(result, hold ? undefined : 'shown');
    assert.deepEqual(calls, [['Worker', 'Background']]); assert.equal(workers.length, hold ? 0 : 1);
    if (!hold) assert.ok(workers[0][0] instanceof context.ServiceWorkerRegistration);
  }
});
test('report payloads are strings bounded to 500 UTF-16 units', () => {
  const {context, calls} = setup();
  vm.runInContext('new Notification("x".repeat(800), {body: "😀".repeat(400)})', context);
  assert.equal(calls[0][0].length, 500); assert.equal(calls[0][1].length, 500);
});


test('insecure web and browser-owned contexts keep the original APIs untouched', () => {
  for (const location of [{protocol:'http:',hostname:'site.test'}, {protocol:'sc:',hostname:'settings'}, {protocol:'http:',hostname:'localhost.evil.test'}]) {
    function Notification() {}
    const context = vm.createContext({location, Notification, EventTarget});
    vm.runInContext(`${source}(() => { throw Error('must not report'); });`, context);
    assert.equal(context.Notification, Notification);
  }
});

test('early about blank context installs but reports only after secure commit', () => {
  const {context, calls, shown} = setup();
  const early = vm.createContext({location: {protocol: 'about:', hostname: ''}, Notification: context.Notification, EventTarget, report: () => { throw Error('insecure'); }});
  // Use a fresh native class, not an already wrapped constructor.
  class Native { static permission = 'granted'; constructor() { shown.push('native'); } }
  early.Notification = Native;
  let count = 0;
  early.report = () => { count++; return true; };
  vm.runInContext(`${source}(report);`, early);
  vm.runInContext('new Notification("Early")', early);
  assert.equal(count, 0);
  early.location = {protocol: 'https:', hostname: 'site.test'};
  vm.runInContext('new Notification("Committed")', early);
  assert.equal(count, 1);
  assert.equal(calls.length, 0);
});

test('a CEF context without Web APIs retries once when the secure document is ready', () => {
  const callbacks = [];
  let reports = 0;
  const context = vm.createContext({location: {protocol: 'https:', hostname: 'site.test'}, EventTarget,
    document: {readyState: 'loading', addEventListener(name, callback, options) {
      assert.equal(name, 'DOMContentLoaded'); assert.equal(options.once, true); callbacks.push(callback);
    }}, report: () => { reports++; return true; }});
  assert.equal(vm.runInContext(`${source}(report)`, context), 'deferred undefined');
  assert.equal(context.Notification, undefined);
  class Native { static permission = 'granted'; constructor() { throw Error('must hold'); } }
  context.Notification = Native;
  context.document.readyState = 'interactive';
  callbacks.shift()();
  vm.runInContext('new Notification("Ready").close()', context);
  assert.equal(reports, 1); assert.equal(callbacks.length, 0);
});
