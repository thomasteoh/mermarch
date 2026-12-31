// The demo on the front page. A picture stands in until the program arrives,
// so the page is readable straight away and still works without it.
import { load } from "./js/mermarch.js";

const [box, source, colour, drawing, says, back, open] = ["demo", "demo-source", "demo-colour", "demo-drawing", "demo-says", "demo-back", "demo-open"].map((i) => document.getElementById(i));
const examples = JSON.parse(document.getElementById("demo-examples").textContent);
const tabs = [...box.querySelectorAll(".bar button")];
const views = [...box.querySelectorAll("[data-view]")];
const WORDS = new Set("title caption footer border legend direction show class type source let module given for in every where if else style rule says needs from masks owner has and or not key view include".split(" "));

let mermarch, starting, warm, focus, view = "";

const part = /(#.*|\/\/.*)|("(?:\\.|[^"\\\n])*"?)|(<->|<-|-\[[a-z_]*\]->|->|--)|([A-Za-z_][\w]*)|([\s\S])/g;
const safe = (s) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;");
function paint() {
  colour.innerHTML = source.value.replace(part, (all, note, text, arrow, word) => {
    const kind = note ? "co" : text ? "st" : arrow ? "op" : WORDS.has(word) ? "kw" : "";
    return kind ? `<span class="${kind}">${safe(all)}</span>` : safe(all);
  }) + "\n";
}

function draw() {
  paint();
  open.href = `play/index.html#${btoa(Array.from(new TextEncoder().encode(source.value), (b) => String.fromCharCode(b)).join("")).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")}`;
  if (!mermarch) return void start();
  const started = performance.now();
  let got = focus ? mermarch.draw(`${source.value}\nfocus ${focus}\n`) : mermarch.draw(source.value, { view: view || undefined });
  if (focus && !got.svg) {
    focus = undefined; // it was renamed or deleted
    got = mermarch.draw(source.value, { view: view || undefined });
  }
  const took = Math.max(1, Math.round(performance.now() - started));
  // Mermarch escapes every label, so this is safe to put in the page.
  if (got.svg) drawing.innerHTML = got.svg;
  drawing.classList.toggle("old", !got.svg);
  back.hidden = !focus;
  for (const b of views) b.setAttribute("aria-pressed", String(!focus && b.dataset.view === view));
  // A focus line of our own can move a drawing's print size, which says nothing here.
  const bad = got.problems.find((p) => p.severity === "error");
  says.classList.toggle("bad", !!bad);
  says.textContent = bad
    ? `${bad.at.line ? `Line ${bad.at.line}: ` : ""}${bad.message}${bad.suggest ? `, did you mean \`${bad.suggest}\`?` : ""}`
    : focus ? "What feeds it is on one side, and what it feeds on the other." : `${warm ? `Drawn here in ${took} ms.` : "Drawn here, in your browser."} Click a box to see the system from there.`;
  warm = true; // the first drawing includes the program settling in
}

function start() {
  starting ??= load().then((m) => {
    mermarch = m;
    draw();
  }, () => {
    says.textContent = "The demo couldn't start in this browser. The picture shows what it draws.";
  });
}

let waiting = 0;
source.addEventListener("input", () => {
  cancelAnimationFrame(waiting);
  waiting = requestAnimationFrame(draw);
});
source.addEventListener("scroll", () => {
  colour.parentElement.scrollTop = source.scrollTop;
  colour.parentElement.scrollLeft = source.scrollLeft;
});
for (const b of tabs) {
  b.onclick = () => {
    tabs.forEach((t) => t.setAttribute("aria-pressed", String(t === b)));
    source.value = examples[b.textContent];
    source.scrollTo(0, 0);
    [focus, view] = [undefined, ""];
    draw();
  };
}
for (const b of views) {
  b.onclick = () => {
    [focus, view] = [undefined, b.dataset.view];
    draw();
  };
}
back.onclick = () => {
  focus = undefined;
  draw();
};
drawing.onclick = (e) => {
  const id = e.target.closest("[data-id]")?.dataset.id;
  if (id && mermarch) {
    focus = id;
    draw();
  }
};

paint();
// It's a few megabytes, so someone saving data gets it when they ask.
if (!navigator.connection?.saveData) (window.requestIdleCallback ?? setTimeout)(start);
