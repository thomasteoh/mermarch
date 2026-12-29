// Draws the Mermarch source in a page. One line on the page is enough:
//
//   <script type="module" src="https://thomasteoh.github.io/mermarch/js/embed.js"></script>
//
// It draws every <mermarch-diagram>, <pre class="mermarch"> and Markdown
// `mermarch` block. Nothing the page holds is sent anywhere.
import { load } from "./mermarch.js";

/** Mermarch itself, fetched once and only when something needs it. */
let started;
export const start = () => (started ??= load());

const STYLE = `
:host{display:block;position:relative}:host([hidden]){display:none}
.drawing{display:block;max-width:100%;height:auto;margin:0 auto}
iframe{display:block;width:100%;height:100%;border:0}
.wrong{margin:0;padding:12px 16px;border-left:4px solid #b3261e;background:#fdf0ef;color:#410e0b;font:14px/1.5 ui-monospace,monospace;white-space:pre-wrap;overflow-wrap:anywhere}`;

const Base = globalThis.HTMLElement ?? class {};

/**
 * <mermarch-diagram src="shop.mermarch" view="map" theme="dark" interactive>
 *
 * The source is the file at `src`, or else the text inside the element.
 */
export class MermarchDiagram extends Base {
  static observedAttributes = ["src", "view", "theme", "interactive", "alt"];
  #text;
  #turn = 0;
  #seen;
  #fonts;

  constructor() {
    super();
    this.attachShadow({ mode: "open" });
  }

  /** The source as text. Setting it draws again. */
  get source() {
    return this.#text ?? tidy(this.textContent);
  }
  set source(text) {
    this.#text = String(text);
    this.#soon();
  }

  connectedCallback() {
    // A long page only draws what someone scrolls near.
    this.#seen = new IntersectionObserver((all) => {
      if (!all.some((e) => e.isIntersecting)) return;
      this.#seen.disconnect();
      this.#seen = null;
      this.#soon();
    }, { rootMargin: "600px" });
    this.#seen.observe(this);
  }
  disconnectedCallback() {
    this.#seen?.disconnect();
    this.#fonts?.remove();
  }
  attributeChangedCallback() {
    this.#soon();
  }

  #soon() {
    if (!this.isConnected || this.#seen) return;
    const turn = ++this.#turn;
    queueMicrotask(() => turn === this.#turn && this.#draw(turn));
  }

  async #draw(turn) {
    try {
      const src = this.getAttribute("src");
      const url = src && new URL(src, document.baseURI);
      const [mermarch, source] = await Promise.all([start(), url && this.#text === undefined ? text(url) : this.source]);
      const name = url ? url.pathname.split("/").pop() : "drawing.mermarch";
      const options = { name, view: this.getAttribute("view") || undefined, theme: this.getAttribute("theme") || undefined };
      const wants = this.hasAttribute("interactive") ? "page" : "draw";
      const got = await withFiles(mermarch, wants, source, options, url);
      if (turn !== this.#turn) return; // something changed while this was fetched
      this.#show(got);
    } catch (e) {
      if (turn === this.#turn) this.#show({ problems: [{ severity: "error", at: { line: 0 }, message: e.message }] });
    }
  }

  #show(got) {
    const root = this.shadowRoot;
    const style = Object.assign(document.createElement("style"), { textContent: STYLE });
    this.#fonts?.remove();
    this.#fonts = null;
    let shown;
    if (got.html) {
      shown = document.createElement("iframe");
      // Its own origin, so nothing in it can reach the page around it.
      shown.sandbox = "allow-scripts allow-popups allow-downloads";
      shown.title = this.getAttribute("alt") || "Interactive diagram";
      shown.srcdoc = got.html;
      if (!this.style.height && !this.clientHeight) this.style.height = "600px";
    } else if (got.svg) {
      // Each drawing holds only the letters it uses, so two on a page need
      // fonts by different names. A browser only looks for those in the page
      // itself, and not inside an element like this one.
      const [svg, fonts] = apart(got.svg);
      this.#fonts = document.head.appendChild(Object.assign(document.createElement("style"), { textContent: fonts }));
      const holder = document.createElement("template");
      // Mermarch escapes every label, so this is safe to put in the page.
      holder.innerHTML = svg;
      shown = holder.content.firstElementChild;
      shown.classList.add("drawing");
      if (this.hasAttribute("alt")) shown.setAttribute("aria-label", this.getAttribute("alt"));
    } else {
      shown = document.createElement("p");
      shown.className = "wrong";
      shown.setAttribute("role", "alert");
      const errors = got.problems.filter((p) => p.severity === "error");
      shown.textContent = errors.map((p) => `${p.at.line ? `Line ${p.at.line}: ` : ""}${p.message}${p.suggest ? `, did you mean \`${p.suggest}\`?` : ""}`).join("\n");
    }
    root.replaceChildren(style, shown);
    this.dispatchEvent(new CustomEvent("mermarch-drawn", { bubbles: true, detail: { problems: got.problems } }));
  }
}

let drawings = 0;

/** A drawing without its fonts, and the fonts, under a name nothing else has. */
function apart(svg) {
  const own = ` ${++drawings}`;
  const fonts = [];
  // A letter of a font never looks like either pattern, as it's in base64.
  const names = new Set();
  const rest = svg.replace(/@font-face\{font-family:"([^"]+)"[^}]*\}/g, (rule, name) => {
    names.add(name);
    fonts.push(rule.replace(`"${name}"`, `"${name}${own}"`));
    return "";
  });
  return [[...names].reduce((s, name) => s.replaceAll(`font-family:'${name}'`, `font-family:'${name}${own}'`).replaceAll(`font-family="'${name}'`, `font-family="'${name}${own}'`), rest), fonts.join("\n")];
}

async function text(url) {
  const got = await fetch(url);
  if (!got.ok) throw new Error(`can't load ${url.pathname}, the server said ${got.status}`);
  return got.text();
}

/** Drawing can't wait for a file, so what a source includes is fetched first. */
async function withFiles(mermarch, wants, source, options, url) {
  const files = {};
  const base = url ?? new URL(document.baseURI);
  // A theme can come from the element and not the source.
  const todo = [["", options.theme ? `${source}\n"${options.theme}"` : source]];
  const pictures = [];
  while (todo.length) {
    const [dir, body] = todo.pop();
    for (const [, word, path] of body.matchAll(/(\w+)?\s*"([^"\n]+)"/g)) {
      // `icon "acme/oven"` is a file in the folder of a pack.
      const pack = word === "icon" && path.includes("/") && !FILE.test(path);
      const name = flat(pack ? `${path}.svg` : dir + path);
      if (!FILE.test(name) || name in files || !below(name, base)) continue;
      files[name] = "";
      if (/\.mermarch$/.test(name)) {
        // One that's missing is left out, and Mermarch says so by name.
        const got = await text(new URL(name, base)).catch(() => null);
        if (got === null) delete files[name];
        else {
          files[name] = got;
          todo.push([name.replace(/[^/]*$/, ""), got]);
        }
      } else {
        pictures.push(fetch(new URL(name, base)).then(async (r) => (r.ok ? (files[name] = await r.arrayBuffer()) : delete files[name]), () => delete files[name]));
      }
    }
  }
  await Promise.all(pictures);
  return mermarch[wants](source, { ...options, files });
}

const FILE = /^[^:?#%\\]+\.(mermarch|svg|png|jpe?g|webp|ttf|otf)$/i;

/** Whether a file really is in the page's folder. Browsers read some odd names
 * as another site, or as the folder above. */
function below(name, base) {
  const [full, folder] = [new URL(name, base), new URL(".", base)];
  return full.origin === folder.origin && full.href.startsWith(folder.href);
}

/** `a/../b` as `b`, and nothing for a path that leaves the folder. */
function flat(path) {
  const out = [];
  for (const part of path.split("/")) {
    if (part === "..") {
      if (!out.length) return "";
      out.pop();
    } else if (part && part !== ".") out.push(part);
  }
  return out.join("/");
}

/** Takes out the indent the page's HTML gave the source. */
function tidy(text) {
  const lines = text.replace(/^\s*\n/, "").trimEnd().split("\n");
  const least = Math.min(...lines.filter((l) => l.trim()).map((l) => l.match(/^\s*/)[0].length));
  return lines.map((l) => l.slice(least)).join("\n") + "\n";
}

const BLOCKS = "pre.mermarch, div.mermarch, pre > code.language-mermarch";

/** Swaps the source blocks under `root` for drawings. Call it after adding
 * more to the page. */
export function drawAll(root = document) {
  return [...root.querySelectorAll(BLOCKS)].map((block) => {
    const at = block.localName === "code" ? block.parentElement : block;
    const diagram = document.createElement("mermarch-diagram");
    for (const word of ["src", "view", "theme", "alt", "interactive"]) if (block.dataset[word] !== undefined) diagram.setAttribute(word, block.dataset[word]);
    if (!block.dataset.src) diagram.textContent = block.textContent;
    at.replaceWith(diagram);
    return diagram;
  });
}

if (globalThis.customElements && !customElements.get("mermarch-diagram")) {
  customElements.define("mermarch-diagram", MermarchDiagram);
  // A module runs once the page has been read, unless it was added later.
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", () => drawAll());
  else drawAll();
}
