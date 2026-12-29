// Runs the analysis engine off the main thread. The page terminates this worker
// on timeout, so a contract that hangs or crashes the engine cannot take the
// tab down with it. Nothing here talks to a server.
import init, { scan } from "./sanctifier_wasm.js";

const ready = init({ module_or_path: new URL("./sanctifier_wasm_bg.wasm", import.meta.url) });

self.onmessage = async (event) => {
  try {
    await ready;
    self.postMessage({ ok: true, report: scan(event.data.source) });
  } catch (error) {
    self.postMessage({ ok: false, error: error instanceof Error ? error.message : String(error) });
  }
};
