// The list of pages. It's beside the page on a wide screen, and opens from the
// Menu button on a small one. Without this script it still does both.
(() => {
  const menu = document.getElementById("menu"), small = matchMedia("(max-width: 760px)");
  const here = menu.querySelector("[aria-current]");
  // A small screen shows every section's name at once, with this one open.
  const fit = () => menu.querySelectorAll("details").forEach((d) => (d.open = !small.matches || d.contains(here)));
  const find = () => here && (menu.scrollTop += here.getBoundingClientRect().top - menu.getBoundingClientRect().top - menu.clientHeight / 3);
  small.addEventListener("change", () => {
    if (menu.matches(":popover-open")) menu.hidePopover();
    fit();
    find();
  });
  menu.addEventListener("toggle", (e) => {
    document.documentElement.classList.toggle("held", e.newState === "open");
    if (e.newState === "open") find();
  });
  fit();
  find();
})();
