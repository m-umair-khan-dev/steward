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

  // The feature tour (P6-T21): each feature plays its demo once, from the
  // start, then the tour glides on to the next. A bar on the chosen name
  // fills over the demo's own loop and stops whenever the demo stops (off
  // screen, or motion off). Picking a feature ends the tour.
  var tour = document.querySelector("[data-tabs][data-autoplay]");
  if (tour && tour.selectTab) {
    var tourList = tour.querySelector('[role="tablist"]');
    var tourTabs = [].slice.call(tourList.querySelectorAll('[role="tab"]'));
    var current = 0;
    // A highlight that glides to the chosen name.
    var pill = document.createElement("span");
    pill.className = "tour-pill";
    pill.setAttribute("aria-hidden", "true");
    tourList.insertBefore(pill, tourList.firstChild);
    function place() {
      var tab = tourTabs[current];
      pill.style.width = tab.offsetWidth + "px";
      pill.style.height = tab.offsetHeight + "px";
      pill.style.transform = "translate(" + tab.offsetLeft + "px," + tab.offsetTop + "px)";
    }
    function loopOf(panel) {
      var ms = 0;
      panel.getAnimations({ subtree: true }).forEach(function (a) {
        var t = a.effect && a.effect.getComputedTiming();
        if (t && t.iterations === Infinity) ms = Math.max(ms, Number(t.duration) || 0);
      });
      return ms || 7000;
    }
    function start(index) {
      var panel = tour.tabPanels[index];
      // From the beginning: a demo that was hidden paused wherever it was.
      panel.getAnimations({ subtree: true }).forEach(function (a) { try { a.currentTime = 0; } catch (e) { /* a finished one */ } });
      var tab = tourTabs[index];
      tab.style.setProperty("--loop", loopOf(panel) + "ms");
      tourTabs.forEach(function (t) { t.classList.remove("timing"); });
      void tab.offsetWidth; // restart the bar
      if (tour.classList.contains("autoplay")) tab.classList.add("timing");
    }
    tour.classList.add("autoplay");
    tour.addEventListener("tabchange", function (e) {
      current = e.detail;
      place();
      if (tour.dataset.touched) tour.classList.remove("autoplay");
      start(current);
    });
    tourList.addEventListener("animationend", function (e) {
      if (e.animationName !== "tour-progress" || !tour.classList.contains("autoplay")) return;
      tour.selectTab((current + 1) % tour.tabCount);
    });
    window.addEventListener("resize", place);
    place();
    start(current);
  }
})();

// The screenshot gallery's Previous and Next buttons (P14-T75). Without
// script the gallery still scrolls sideways; with it, the buttons step one
// picture at a time and the count says where you are. Smooth only when the
// visitor has not asked for less motion.
(function () {
  var walls = [].slice.call(document.querySelectorAll("[data-gallery]"));
  walls.forEach(function (wall) {
    var strip = wall.querySelector(".gallery");
    var nav = wall.querySelector(".gallery-nav");
    if (!strip || !nav) return;
    var figures = [].slice.call(strip.querySelectorAll("figure"));
    var prev = nav.querySelector(".gallery-prev");
    var next = nav.querySelector(".gallery-next");
    var count = nav.querySelector(".gallery-count");
    var still = window.matchMedia("(prefers-reduced-motion: reduce)");
    nav.hidden = false;
    function current() {
      var middle = strip.scrollLeft + strip.clientWidth / 2;
      var best = 0, gap = Infinity;
      figures.forEach(function (f, i) {
        var d = Math.abs(f.offsetLeft + f.offsetWidth / 2 - middle);
        if (d < gap) { gap = d; best = i; }
      });
      return best;
    }
    function show() {
      var i = current();
      count.textContent = (i + 1) + " / " + figures.length;
      prev.disabled = i === 0;
      next.disabled = i === figures.length - 1;
    }
    function go(step) {
      var i = Math.max(0, Math.min(figures.length - 1, current() + step));
      var f = figures[i];
      strip.scrollTo({ left: f.offsetLeft - (strip.clientWidth - f.offsetWidth) / 2,
                       behavior: still.matches ? "auto" : "smooth" });
    }
    prev.addEventListener("click", function () { go(-1); });
    next.addEventListener("click", function () { go(1); });
    var queued = false;
    strip.addEventListener("scroll", function () {
      if (queued) return;
      queued = true;
      requestAnimationFrame(function () { queued = false; show(); });
    }, { passive: true });
    window.addEventListener("resize", show);
    show();
  });
})();
