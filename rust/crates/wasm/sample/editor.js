import { load } from "../js/mermarch.js";

const [source, drawing, problems, state, view, theme, save, link, open] = ["source", "drawing", "problems", "state", "view", "theme", "save", "link", "open"].map((i) => document.getElementById(i));

// A page supplies its own files. This one has a logo and an icon.
const files = {
  "brand/logo.svg": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 150 36"><rect width="150" height="36" rx="6" fill="#123a6b"/><path d="M14 26V10h4l5 8 5-8h4v16h-4V17l-5 7-5-7v9zM42 10h14v4H46v2h9v4h-9v2h10v4H42zM64 10h10a5 5 0 0 1 2 9.600L80 26h-5l-3-6h-4v6h-4zm4 4v3h5a1.500 1.500 0 0 0 0-3z" fill="#fff"/><circle cx="126" cy="18" r="9" fill="#ffb81c"/></svg>',
  "shop/till.svg": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"><rect x="1" y="1" width="46" height="22" rx="4" fill="#0b7a75"/><path d="M8 8h20M8 13h14M8 18h17" stroke="#fff" stroke-width="2"/><rect x="33" y="6" width="9" height="12" fill="#fff"/></svg>',
};

source.value = `title "Shop orders"
logo "brand/logo.svg"
alt "Example shop"
direction right

till = app "Till" "In every shop" { icon "shop/till" }
web  = app "Web shop"

core = group "Order service" {
  api    = service "Orders" "Takes and tracks orders"
  orders = database "Orders" { meta "orders-prod" }
  events = queue "Order events"
}
books = report "Sales report" { status planned }

till -> core.api "sells"
web -> core.api "sells"
core.api -[data]-> core.orders
core.api -[data]-> core.events
core.events -[data]-> books "each night" { status planned }
`;

// A link can carry the source after its #, which never reaches a server.
function fromLink() {
  try {
    const bytes = Uint8Array.from(atob(location.hash.slice(1).replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return ""; // not a link this page made
  }
}

function toLink() {
  const bytes = new TextEncoder().encode(source.value);
  const text = btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
  return `${location.href.split("#")[0]}#${text.replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")}`;
}

source.value = fromLink() || source.value;

let mermarch, last;
let called = "drawing"; // what files are saved as, without an ending

const options = () => ({ files, view: view.value || undefined, theme: theme.value || undefined, name: "source" });

function draw() {
  const got = mermarch.draw(source.value, options());
  if (got.svg) {
    // Mermarch escapes every label, so this is safe to put in the page.
    drawing.innerHTML = got.svg;
    last = got;
  }
  // While something is wrong, the last good drawing stays, faded.
  drawing.classList.toggle("old", !got.svg);
  save.disabled = !last;
  const errors = got.problems.filter((p) => p.severity === "error").length;
  const count = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  state.textContent = got.problems.length ? [errors && count(errors, "error"), got.problems.length - errors && count(got.problems.length - errors, "warning")].filter(Boolean).join(", ") : "No problems";
  problems.replaceChildren(...got.problems.map(row));
}

function row(p) {
  const button = document.createElement("button");
  button.type = "button";
  const cell = (text, name = "") => Object.assign(document.createElement("span"), { textContent: text, className: name });
  const mine = p.at.line > 0 && p.at.file === "source";
  button.append(cell(p.severity === "error" ? "Error" : "Warning", p.severity), cell(mine ? `Line ${p.at.line}` : p.at.file), cell(p.suggest ? `${p.message}, did you mean \`${p.suggest}\`?` : p.message));
  button.disabled = !mine;
  button.onclick = () => {
    const start = source.value.split("\n").slice(0, p.at.line - 1).reduce((n, l) => n + l.length + 1, 0);
    const from = start + [...source.value.slice(start)].slice(0, p.at.col - 1).join("").length;
    source.focus();
    source.setSelectionRange(from, from + p.at.len);
  };
  const li = document.createElement("li");
  li.append(button);
  return li;
}

let waiting = 0;
function soon() {
  cancelAnimationFrame(waiting);
  waiting = requestAnimationFrame(draw);
}

const TYPES = { mermarch: "text/plain", svg: "image/svg+xml", html: "text/html" };

save.onchange = async () => {
  const ending = save.value;
  save.value = "";
  let data;
  if (ending === "png") data = await png(last);
  else {
    const text = { mermarch: () => source.value, svg: () => last.svg, html: () => mermarch.page(source.value, options()).html }[ending]();
    if (text === undefined) return (state.textContent = "Fix the errors below, then save the page");
    data = new Blob([text], { type: TYPES[ending] });
  }
  const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(data), download: `${called}.${ending}` });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
};

/** The drawing at three times its size, or as close as a browser can hold. */
async function png({ svg, width, height }) {
  const image = new Image(width, height);
  image.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
  await image.decode();
  const scale = Math.min(3, 16000 / Math.max(width, height));
  const canvas = Object.assign(document.createElement("canvas"), { width: width * scale, height: height * scale });
  canvas.getContext("2d").drawImage(image, 0, 0, canvas.width, canvas.height);
  return new Promise((done) => canvas.toBlob(done, "image/png"));
}

async function take(file) {
  if (!file) return;
  source.value = await file.text();
  called = file.name.replace(/\.\w+$/, "") || called;
  draw();
}
open.onclick = () => {
  const pick = Object.assign(document.createElement("input"), { type: "file", accept: ".mermarch,.txt" });
  pick.onchange = () => take(pick.files[0]);
  pick.click();
};
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => {
  e.preventDefault();
  take(e.dataTransfer.files[0]);
});

link.onclick = async () => {
  history.replaceState(null, "", toLink());
  try {
    await navigator.clipboard.writeText(location.href);
    link.textContent = "Copied";
  } catch {
    link.textContent = "It's in the address bar";
  }
  setTimeout(() => (link.textContent = "Copy link"), 2000);
};

addEventListener("hashchange", () => {
  source.value = fromLink() || source.value;
  draw();
});

try {
  mermarch = await load();
  for (const e of [source, view, theme]) e.addEventListener("input", soon);
  draw();
} catch (e) {
  drawing.textContent = "";
  state.textContent = location.protocol === "file:" ? "A browser won't load this from a file. Serve the folder above it, such as with `python3 -m http.server`, and open it from there." : String(e);
}
