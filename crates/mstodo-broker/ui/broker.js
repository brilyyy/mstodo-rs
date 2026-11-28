// Injected into the To Do page by mstodo-broker (ADR-027), main frame only.
// Watches the page's own requests to todob2 and hands their bearer token to the app.
(() => {
  const HOSTS = ["to-do.live.com", "to-do.office.com"];
  if (!HOSTS.includes(location.hostname) || window.__mstodoBroker) return;
  window.__mstodoBroker = true;

  const TARGET = "substrate.office.com/todob2/";
  const IDLE_MS = 10000;
  const post = (message) => {
    try {
      window.ipc.postMessage(JSON.stringify(message));
    } catch (e) {
      console.error("mstodo broker:", e);
    }
  };
  const log = (message) => post({ kind: "log", message });
  let last = "";
  let seen = 0;
  let withToken = 0;
  log(`hook installed on ${location.host}${location.pathname}, ipc=${!!window.ipc}`);
  // A signed-out session shows a landing page ("Welcome to To Do") that waits for a click on
  // Sign in instead of redirecting: ask the app to show the page.
  setTimeout(() => {
    if (withToken === 0) post({ kind: "idle" });
  }, IDLE_MS);
  setTimeout(() => log(`after 20s: ${seen} todob2 requests, ${withToken} with a bearer token; visibility=${document.visibilityState} title=${JSON.stringify(document.title)} at ${location.host}${location.pathname}`), 20000);
  const expiry = (token) => {
    try {
      const payload = token.split(".")[1].replace(/-/g, "+").replace(/_/g, "/");
      return JSON.parse(atob(payload)).exp ?? 0;
    } catch {
      return 0;
    }
  };
  const report = (url, header) => {
    if (!String(url).includes(TARGET)) return;
    seen += 1;
    const auth = header("authorization");
    if (!auth || !auth.startsWith("Bearer ")) return;
    withToken += 1;
    const token = auth.slice(7);
    if (token === last) return;
    last = token;
    post({ kind: "token", token, anchor: header("x-anchormailbox") ?? "", exp: expiry(token) });
  };

  // Read headers without touching the request: building a new Request would consume its body.
  const fetch0 = window.fetch;
  window.fetch = function (input, init) {
    try {
      const isRequest = input instanceof Request;
      const headers = new Headers(init?.headers ?? (isRequest ? input.headers : undefined));
      report(isRequest ? input.url : input, (name) => headers.get(name));
    } catch (e) {
      console.error("mstodo broker:", e);
    }
    return fetch0.apply(this, arguments);
  };

  const { open, setRequestHeader, send } = XMLHttpRequest.prototype;
  XMLHttpRequest.prototype.open = function (method, url, ...rest) {
    this.__mstodo = { url, headers: {} };
    return open.call(this, method, url, ...rest);
  };
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    if (this.__mstodo) this.__mstodo.headers[name.toLowerCase()] = value;
    return setRequestHeader.call(this, name, value);
  };
  XMLHttpRequest.prototype.send = function (...args) {
    if (this.__mstodo) report(this.__mstodo.url, (name) => this.__mstodo.headers[name]);
    return send.apply(this, args);
  };
})();
