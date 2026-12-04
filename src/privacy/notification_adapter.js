(function install(report) {
  "use strict";
  const page = globalThis;
  // CEF can create the context while location is still about:blank. Install
  // there, but authorize each report against the committed context location.
  const secure = () => location.protocol === "https:" || (location.protocol === "http:" &&
      /^(localhost|127\.0\.0\.1|\[::1\])$/.test(location.hostname));
  if (!secure() && location.protocol !== "about:") return "skipped " + location.protocol;
  const Real = page.Notification;
  if (typeof Real !== "function") {
    // Some CEF contexts precede installation of secure-window Web APIs. Retry
    // once at document readiness; do not replace an absent/unsupported API.
    if (typeof document !== "undefined" && document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", () => install(report), {once: true});
      return "deferred " + typeof Real;
    }
    return "unavailable " + typeof Real;
  }
  const text = value => (typeof value === "string" ? value : value == null ? "" : String(value)).slice(0, 500);
  const held = (title, options) => Object.assign(new page.EventTarget(), {
    title, body: options?.body ?? "", tag: options?.tag ?? "", data: options?.data ?? null,
    icon: options?.icon ?? "", onclick: null, onclose: null, onerror: null, onshow: null,
    close: () => undefined,
  });
  const send = (title, body) => { try { return secure() && report(title, body) === true; } catch { return false; } };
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
  return "wrapped " + location.protocol;
})
