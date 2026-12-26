// The search box of the documentation. The list is only fetched when someone uses it.
(() => {
  const box = document.getElementById("find"), list = document.getElementById("found");
  let all, picked = -1;
  const get = () => (all ??= fetch("../search.json").then((r) => r.json()));
  const safe = (s) => s.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  const show = (on) => {
    list.hidden = !on;
    picked = -1;
  };
  async function find() {
    const words = box.value.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return show(false);
    const entries = await get();
    const scored = [];
    for (const [at, page, heading, text] of entries) {
      const [p, h, t] = [page.toLowerCase(), heading.toLowerCase(), text.toLowerCase()];
      let score = 0;
      const every = words.every((w) => {
        const s = (h === w ? 60 : h.startsWith(w) ? 30 : h.includes(w) ? 20 : 0) + (p.includes(w) ? 8 : 0) + (t.includes(w) ? 3 : 0);
        score += s;
        return s;
      });
      if (every) scored.push([score + (at.includes("#") ? 0 : 5), at, page, heading, text]);
    }
    scored.sort((a, b) => b[0] - a[0]);
    list.innerHTML = scored.slice(0, 10).map(([, at, page, heading, text]) => {
      const i = Math.max(0, text.toLowerCase().indexOf(words[0]) - 30);
      return `<li><a href="${at}"><b>${safe(heading)}</b>${heading === page ? "" : ` <span>${safe(page)}</span>`}<small>${safe(text.slice(i, i + 110))}</small></a></li>`;
    }).join("") || "<li><p>Nothing found.</p></li>";
    show(true);
  }
  box.addEventListener("focus", get, { once: true });
  box.addEventListener("input", find);
  box.addEventListener("keydown", (e) => {
    const links = [...list.querySelectorAll("a")];
    if (e.key === "Escape") return show(false);
    if (e.key === "Enter" && links.length) return void (location.href = links[Math.max(picked, 0)].href);
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    picked = Math.max(0, Math.min(links.length - 1, picked + (e.key === "ArrowDown" ? 1 : -1)));
    links.forEach((a, i) => a.classList.toggle("on", i === picked));
  });
  addEventListener("click", (e) => e.target.closest(".find") || show(false));
  addEventListener("keydown", (e) => {
    if (e.key === "/" && !/^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName)) {
      e.preventDefault();
      box.focus();
    }
  });
})();
