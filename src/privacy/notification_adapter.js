((report) => {
  "use strict";
  const page = globalThis;
  // At OnContextCreated the CEF frame URL can still describe the retiring
  // document. Gate on this new JavaScript context, just like the preload did.
  if (!(location.protocol === "https:" || (location.protocol === "http:" &&
      /^(localhost|127\.0\.0\.1|\[::1\])$/.test(location.hostname)))) return;
  const Real = page.Notification;
  if (typeof Real !== "function") return;
  const text = value => (typeof value === "string" ? value : value == null ? "" : String(value)).slice(0, 500);
  const held = (title, options) => Object.assign(new page.EventTarget(), {
    title, body: options?.body ?? "", tag: options?.tag ?? "", data: options?.data ?? null,
    icon: options?.icon ?? "", onclick: null, onclose: null, onerror: null, onshow: null,
    close: () => undefined,
  });
  const send = (title, body) => { try { return report(title, body) === true; } catch { return false; } };
  const Wrapped = function (title, options) {
    if (!new.target) throw new TypeError("Failed to construct 'Notification': Please use the 'new' operator.");
    if (Real.permission === "granted" && send(text(title), text(options?.body))) return held(text(title), options);
    return Reflect.construct(Real, [title, options]);
  };
  Object.setPrototypeOf(Wrapped, Real);
  Wrapped.prototype = Real.prototype;
  Object.defineProperty(page, "Notification", {value: Wrapped, writable: true, configurable: true});
  const show = page.ServiceWorkerRegistration?.prototype?.showNotification;
  if (typeof show === "function") {
    page.ServiceWorkerRegistration.prototype.showNotification = function (title, options) {
      if (Real.permission === "granted" && send(text(title), text(options?.body))) return Promise.resolve();
      return show.call(this, title, options);
    };
  }
})
