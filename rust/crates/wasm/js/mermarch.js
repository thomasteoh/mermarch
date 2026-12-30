// Text in, a drawing out. Everything happens here: nothing is sent anywhere,
// and files come only from the caller. The types are in mermarch.d.ts.

const read = new TextDecoder();
const write = new TextEncoder();
const MOST_FAULTS = 20;

/** Starts Mermarch, from `mermarch.wasm` beside this file unless told where. */
export async function load(from = new URL("./mermarch.wasm", import.meta.url)) {
  const module = await compile(from);
  let live = await WebAssembly.instantiate(module, {});

  function ask(job, source, options = {}) {
    const files = Object.entries(options.files ?? {}).map(([name, data]) => [name, bytes(name, data)]);
    const request = {
      do: job,
      name: options.name ?? "drawing.mermarch",
      source: String(source),
      theme: options.theme ?? null,
      view: options.view ?? null,
      standalone: options.standalone === true,
      files: files.map(([name, data]) => [name, data.length]),
      failed: [],
    };
    for (;;) {
      try {
        return send(request, files);
      } catch (e) {
        const [fault, detail] = lastWords(e);
        // Its memory can't be trusted now, so it's thrown away.
        live = new WebAssembly.Instance(module, {});
        // The layout engine gives up on a few drawings, and has another way.
        if (fault >= 0 && request.failed.length < MOST_FAULTS) {
          request.failed.push(fault);
          continue;
        }
        return { problems: [{ severity: "error", code: "E499", at: { file: "", line: 0, col: 0, len: 0 }, detail,
          message: "drawing this stopped Mermarch, which is a fault in Mermarch and not in your text. It has started again, so change the last thing you wrote and carry on" }] };
      }
    }
  }

  function send(request, files) {
    const head = write.encode(JSON.stringify(request));
    const long = files.reduce((n, f) => n + f[1].length, 4 + head.length);
    const start = live.exports.room(long) >>> 0;
    // Looked up each time, because memory moves when it grows.
    const memory = new Uint8Array(live.exports.memory.buffer, start, long);
    new DataView(memory.buffer, start).setUint32(0, head.length, true);
    memory.set(head, 4);
    let at = 4 + head.length;
    for (const [, data] of files) {
      memory.set(data, at);
      at += data.length;
    }
    return JSON.parse(answer(live.exports.run(long)));
  }

  function answer(long) {
    return read.decode(new Uint8Array(live.exports.memory.buffer, live.exports.place() >>> 0, long >>> 0));
  }

  /** The run of the layout engine that failed, or -1, and what was said. */
  function lastWords(e) {
    try {
      const said = answer(live.exports.why());
      return [live.exports.fault(), said.startsWith("panicked") ? said : String(e)];
    } catch {
      return [-1, String(e)];
    }
  }

  return {
    draw: (source, options) => ask("draw", source, options),
    check: (source, options) => ask("check", source, options),
    model: (source, options) => ask("model", source, options),
    page: (source, options) => ask("page", source, options),
    mermaid: (source, options) => ask("mermaid", source, options),
  };
}

async function compile(from) {
  if (from instanceof WebAssembly.Module) return from;
  if (from instanceof ArrayBuffer || ArrayBuffer.isView(from)) return WebAssembly.compile(from);
  if (typeof from === "string" || from instanceof URL) {
    // Node's fetch can't read files.
    if (String(from).startsWith("file:") && globalThis.process?.versions?.node) {
      return WebAssembly.compile(await (await import("node:fs/promises")).readFile(new URL(from)));
    }
    from = fetch(from);
  }
  const got = await from;
  if (!got.ok) throw new Error(`can't load Mermarch from ${got.url}, the server said ${got.status}`);
  return WebAssembly.compile(await got.arrayBuffer());
}

function bytes(name, data) {
  if (typeof data === "string") return write.encode(data);
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  if (ArrayBuffer.isView(data)) return new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
  throw new TypeError(`the file \`${name}\` should be text, a Uint8Array or an ArrayBuffer`);
}
