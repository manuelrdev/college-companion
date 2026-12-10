// Runs only against the disposable Windows CI installation. No inference calls.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
const { version } = JSON.parse(await readFile("package.json", "utf8"));
let target;
for (let attempt = 0; attempt < 30; attempt++) {
  try {
    const response = await fetch("http://127.0.0.1:9333/json", {
      signal: AbortSignal.timeout(1000),
    });
    const pages = await response.json();
    target = pages.find(
      (page) =>
        page.type === "page" &&
        /^(https?:\/\/tauri\.localhost|tauri:\/\/localhost)/.test(page.url),
    );
    if (target?.webSocketDebuggerUrl) break;
  } catch {
    /* WebView2 is still starting. */
  }
  await new Promise((resolve) => setTimeout(resolve, 1000));
}
assert.ok(
  target?.webSocketDebuggerUrl,
  "The installed WebView2 page did not start.",
);
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", reject, { once: true });
});
try {
  const result = await new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error("The webview health check timed out.")),
      15000,
    );
    socket.addEventListener("message", (event) => {
      const message = JSON.parse(event.data);
      if (message.id !== 1) return;
      clearTimeout(timer);
      if (message.error || message.result.exceptionDetails)
        reject(
          new Error(
            "The installed webview could not finish its native health check.",
          ),
        );
      else resolve(message.result.result.value);
    });
    socket.send(
      JSON.stringify({
        id: 1,
        method: "Runtime.evaluate",
        params: {
          awaitPromise: true,
          returnByValue: true,
          expression: `(async () => {
        const data = await window.__TAURI_INTERNALS__.invoke("get_bootstrap");
        return { version: data.appVersion, profile: data.profile, platform: document.documentElement.dataset.platform,
          body: document.body.innerText };
      })()`,
        },
      }),
    );
  });
  assert.equal(result.version, version);
  assert.equal(result.profile, null);
  assert.equal(result.platform, "windows");
  assert.match(result.body, /Every learner has a story/);
  assert.doesNotMatch(
    result.body,
    /interface preview|could not finish loading/i,
  );
  console.log(
    "Verified installed Windows UI, native IPC, and platform detection.",
  );
} finally {
  socket.close();
}
