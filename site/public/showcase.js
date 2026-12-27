// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// "Up close" on the home page (P14-T79):
// 1. Light and dark (ThemeCompare): the divider sweeps across once when the
//    picture comes into view, then follows the slider.
// 2. Tab pills: the chosen pill glides to the tab picked.
// 3. The screenshot viewer: a picture zooms out of the gallery into a large
//    view; arrows, a swipe or the buttons step through the rest.
// Every part is optional: without this script the page still shows every
// picture. Motion follows the visitor's choice (data-motion, set by
// theme.js) and the system's reduced-motion setting.
(function () {
  var root = document.documentElement;
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
  function calm() { return root.dataset.motion !== "on" || reduce.matches; }

  // 1. Light and dark.
  [].slice.call(document.querySelectorAll("[data-compare]")).forEach(function (box) {
    var range = box.querySelector(".tc-range");
    if (!range) return;
    var played = false, frame = 0;
    function set(v) {
      box.style.setProperty("--split", v + "%");
      box.classList.toggle("tc-all-light", v >= 97);
      box.classList.toggle("tc-all-dark", v <= 3);
      range.setAttribute("aria-valuetext",
        v >= 97 ? "All light" : v <= 3 ? "All dark" : Math.round(v) + "% light, " + Math.round(100 - v) + "% dark");
    }
    function stop() { cancelAnimationFrame(frame); frame = 0; box.classList.remove("tc-sweeping"); }
    range.addEventListener("input", function () { stop(); set(Number(range.value)); });
    range.addEventListener("pointerdown", stop);
    range.addEventListener("keydown", stop);
    // Light, then dark, then back to the middle, with a pause at each end.
    var path = [[0, 50], [650, 100], [1050, 100], [2150, 0], [2550, 0], [3200, 50]];
    function ease(t) { return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; }
    function sweep() {
      if (calm() || frame) return;
      var start = 0;
      box.classList.add("tc-sweeping");
      function tick(now) {
        if (!start) start = now;
        var t = now - start, k = 1;
        while (k < path.length - 1 && t > path[k][0]) k++;
        var a = path[k - 1], b = path[k];
        var f = Math.min(1, Math.max(0, (t - a[0]) / (b[0] - a[0])));
        var v = a[1] + (b[1] - a[1]) * ease(f);
        range.value = String(Math.round(v));
        set(v);
        if (t < path[path.length - 1][0]) frame = requestAnimationFrame(tick);
        else stop();
      }
      frame = requestAnimationFrame(tick);
    }
    set(Number(range.value));
    if (!("IntersectionObserver" in window)) return;
    new IntersectionObserver(function (entries) {
      entries.forEach(function (e) {
        // Hidden in a tab: no box at all. Shown again later: sweep again.
        if (e.boundingClientRect.width === 0) { played = false; return; }
        if (e.intersectionRatio >= 0.55 && !played) { played = true; sweep(); }
      });
    }, { threshold: [0, 0.55] }).observe(box);
    var group = box.closest("[data-tabs]");
    if (group) group.addEventListener("tabchange", function () {
      if (box.closest("[role=tabpanel]") && box.closest("[role=tabpanel]").hidden) { played = false; stop(); }
    });
  });

  // 2. A pill that glides between tabs.
  [].slice.call(document.querySelectorAll(".pills[role=tablist]")).forEach(function (list) {
    var glide = document.createElement("span");
    glide.className = "pill-glide";
    glide.setAttribute("aria-hidden", "true");
    list.insertBefore(glide, list.firstChild);
    list.classList.add("glide");
    function place() {
      var tab = list.querySelector('[role=tab][aria-selected="true"]');
      if (!tab || !tab.offsetWidth) return;
      glide.style.width = tab.offsetWidth + "px";
      glide.style.height = tab.offsetHeight + "px";
      glide.style.transform = "translate(" + tab.offsetLeft + "px, " + tab.offsetTop + "px)";
    }
    place();
    // No glide for the first placement, only for changes.
    requestAnimationFrame(function () { list.classList.add("glide-ready"); });
    var group = list.closest("[data-tabs]");
    if (group) group.addEventListener("tabchange", place);
    window.addEventListener("resize", place);
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(place);
  });

  // 3. The screenshot viewer.
  var dialog = document.querySelector("[data-lightbox]");
  var wall = document.querySelector("[data-gallery]");
  if (!dialog || !wall || typeof dialog.showModal !== "function") return;
  var strip = wall.querySelector(".gallery");
  var figures = [].slice.call(strip.querySelectorAll("figure"));
  var big = dialog.querySelector(".lb-img");
  var caption = dialog.querySelector(".lb-caption");
  var count = dialog.querySelector(".lb-count");
  var prev = dialog.querySelector(".lb-prev");
  var next = dialog.querySelector(".lb-next");
  var shut = dialog.querySelector(".lb-close");
  var index = 0;
  var NAME = "lb-shot";

  function shown(figure) {
    // The capture in the visitor's theme: the other one is display: none.
    return [].slice.call(figure.querySelectorAll("img")).filter(function (img) {
      return getComputedStyle(img).display !== "none";
    })[0];
  }
  function words(figure) {
    var cap = figure.querySelector("figcaption");
    var badge = cap.querySelector(".shot-new");
    var text = cap.textContent.trim();
    return badge ? badge.textContent.trim() + " · " + text.slice(badge.textContent.trim().length).trim() : text;
  }
  function fill(i) {
    index = i;
    var img = shown(figures[i]);
    big.removeAttribute("srcset");
    big.sizes = "92vw";
    if (img.srcset) big.srcset = img.srcset;
    big.src = img.currentSrc || img.src;
    big.alt = img.alt;
    big.width = img.width;
    big.height = img.height;
    caption.textContent = words(figures[i]);
    count.textContent = (i + 1) + " / " + figures.length;
    prev.disabled = i === 0;
    next.disabled = i === figures.length - 1;
  }
  function centre(i) {
    // Keep the gallery on the same picture, so closing zooms back into it.
    var f = figures[i];
    strip.scrollTo({ left: f.offsetLeft - (strip.clientWidth - f.offsetWidth) / 2, behavior: "auto" });
  }
  function transition(update) {
    if (calm() || !document.startViewTransition) { update(); return Promise.resolve(); }
    return document.startViewTransition(update).finished.catch(function () {});
  }
  function open(i) {
    var thumb = shown(figures[i]);
    thumb.style.viewTransitionName = NAME;
    transition(function () {
      thumb.style.viewTransitionName = "";
      fill(i);
      big.style.viewTransitionName = NAME;
      root.classList.add("lb-open");
      dialog.showModal();
    }).then(function () { big.style.viewTransitionName = ""; });
  }
  function close() {
    if (!dialog.open) return;
    centre(index);
    var thumb = shown(figures[index]);
    big.style.viewTransitionName = NAME;
    transition(function () {
      big.style.viewTransitionName = "";
      dialog.close();
      root.classList.remove("lb-open");
      thumb.style.viewTransitionName = NAME;
    }).then(function () {
      thumb.style.viewTransitionName = "";
      var button = figures[index].querySelector(".shot-zoom");
      if (button) button.focus();
    });
  }
  function step(d) {
    var j = index + d;
    if (j < 0 || j >= figures.length) return;
    root.classList.add(d > 0 ? "lb-next" : "lb-prev");
    big.style.viewTransitionName = NAME;
    var done = transition(function () { fill(j); });
    if (calm() || !document.startViewTransition) {
      // A short slide without view transitions; none at all when calm.
      big.classList.remove("lb-slide-next", "lb-slide-prev");
      void big.offsetWidth;
      if (!calm()) big.classList.add(d > 0 ? "lb-slide-next" : "lb-slide-prev");
    }
    done.then(function () { root.classList.remove("lb-next", "lb-prev"); big.style.viewTransitionName = ""; });
    centre(j);
  }

  figures.forEach(function (figure, i) {
    var stage = figure.querySelector(".shot-stage");
    if (!stage) return;
    var button = document.createElement("button");
    button.type = "button";
    button.className = "shot-zoom";
    button.setAttribute("aria-haspopup", "dialog");
    button.setAttribute("aria-label", "View larger: " + words(figure));
    button.addEventListener("click", function () { open(i); });
    stage.appendChild(button);
  });
  prev.addEventListener("click", function () { step(-1); });
  next.addEventListener("click", function () { step(1); });
  shut.addEventListener("click", close);
  dialog.addEventListener("cancel", function (e) { e.preventDefault(); close(); });
  dialog.addEventListener("keydown", function (e) {
    if (e.key === "ArrowRight") { step(1); e.preventDefault(); }
    else if (e.key === "ArrowLeft") { step(-1); e.preventDefault(); }
    else if (e.key === "Home") { step(-index); e.preventDefault(); }
    else if (e.key === "End") { step(figures.length - 1 - index); e.preventDefault(); }
  });
  // A swipe steps; a tap on the dark area around the picture closes.
  var downX = null, downY = 0, moved = false;
  dialog.addEventListener("pointerdown", function (e) { downX = e.clientX; downY = e.clientY; moved = false; });
  dialog.addEventListener("pointermove", function (e) {
    if (downX !== null && Math.abs(e.clientX - downX) > 10) moved = true;
  });
  dialog.addEventListener("pointerup", function (e) {
    if (downX === null) return;
    var dx = e.clientX - downX, dy = e.clientY - downY;
    downX = null;
    if (Math.abs(dx) > 50 && Math.abs(dx) > Math.abs(dy)) step(dx < 0 ? 1 : -1);
  });
  dialog.addEventListener("click", function (e) {
    if (moved) { moved = false; return; }
    if (e.target === dialog || e.target.classList.contains("lb-figure")) close();
  });
})();
