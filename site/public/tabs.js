// Tabs that fold long sections into one screen (P6-T19). Nothing is lost
// without this script: every panel then shows, one after another, and the
// tab buttons stay hidden. Keys: arrows, Home and End move between tabs.
// A link to anything inside a panel (#flatpak, #faq, …) opens that panel.
(function () {
  var groups = [].slice.call(document.querySelectorAll("[data-tabs]"));
  groups.forEach(function (group) {
    var list = [].slice.call(group.querySelectorAll('[role="tablist"]')).filter(function (l) { return l.closest("[data-tabs]") === group; })[0];
    if (!list) return;
    var tabs = [].slice.call(list.querySelectorAll('[role="tab"]'));
    var panels = tabs.map(function (t) { return document.getElementById(t.getAttribute("aria-controls")); });
    var vertical = list.getAttribute("aria-orientation") === "vertical";
    function select(index, focus) {
      tabs.forEach(function (tab, k) {
        var on = k === index;
        tab.setAttribute("aria-selected", on ? "true" : "false");
        tab.tabIndex = on ? 0 : -1;
        panels[k].hidden = !on;
      });
      if (focus) tabs[index].focus();
      // A tab row that scrolls sideways (on a phone) keeps the chosen one in view.
      var tab = tabs[index], box = list.getBoundingClientRect(), t = tab.getBoundingClientRect();
      if (t.left < box.left || t.right > box.right) list.scrollLeft += t.left - box.left - 16;
      group.dispatchEvent(new CustomEvent("tabchange", { detail: index }));
    }
    tabs.forEach(function (tab, i) {
      tab.addEventListener("click", function () { group.dataset.touched = "1"; select(i); });
      tab.addEventListener("keydown", function (e) {
        var next = vertical ? "ArrowDown" : "ArrowRight", prev = vertical ? "ArrowUp" : "ArrowLeft", j = -1;
        if (e.key === next) j = (i + 1) % tabs.length;
        else if (e.key === prev) j = (i - 1 + tabs.length) % tabs.length;
        else if (e.key === "Home") j = 0;
        else if (e.key === "End") j = tabs.length - 1;
        if (j < 0) return;
        e.preventDefault();
        group.dataset.touched = "1";
        select(j, true);
      });
    });
    group.selectTab = select;
    group.tabPanels = panels;
    group.tabCount = tabs.length;
    group.classList.add("tabs-on");
    var first = tabs.findIndex(function (t) { return t.getAttribute("aria-selected") === "true"; });
    select(first < 0 ? 0 : first);
  });

  // Open the panel a link points into, then show the place itself.
  function reveal() {
    var id = decodeURIComponent(location.hash.slice(1));
    var target = id && document.getElementById(id);
    if (!target) return;
    var opened = false;
    groups.forEach(function (group) {
      if (!group.tabPanels) return;
      var k = group.tabPanels.findIndex(function (p) { return p && p.contains(target); });
      if (k >= 0) { group.selectTab(k); opened = true; }
    });
    if (opened) target.scrollIntoView({ block: "start" });
  }
  window.addEventListener("hashchange", reveal);
  // The same link twice gives no hashchange, so clicks are watched as well.
  document.addEventListener("click", function (e) {
    var a = e.target.closest && e.target.closest('a[href*="#"]');
    if (!a || a.pathname !== location.pathname) return;
    setTimeout(reveal, 0);
  });
  reveal();

  // The feature tour moves on by itself while it is on screen, until someone
  // picks a tab; motion off keeps it still.
  var tour = document.querySelector("[data-tabs][data-autoplay]");
  if (tour && tour.selectTab && "IntersectionObserver" in window) {
    var seen = false, current = 0, every = Number(tour.dataset.autoplay) || 7000;
    tour.addEventListener("tabchange", function (e) { current = e.detail; });
    new IntersectionObserver(function (entries) { seen = entries[0].isIntersecting; }, { threshold: 0.5 }).observe(tour);
    tour.addEventListener("pointerenter", function () { tour.dataset.hover = "1"; });
    tour.addEventListener("pointerleave", function () { delete tour.dataset.hover; });
    setInterval(function () {
      if (!seen || tour.dataset.touched || tour.dataset.hover || document.documentElement.dataset.motion !== "on") return;
      if (tour.contains(document.activeElement)) return;
      tour.selectTab((current + 1) % tour.tabCount);
    }, every);
  }
})();
