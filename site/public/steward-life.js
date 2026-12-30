// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// What every Steward (the website's mascot, docs/website/MASCOT.md) does the same
// way, wherever it stands: it is still when motion is off, it blinks now and
// then, its eyes turn toward something, and a short act or a hop can be
// played again. The homepage companion (home-steward.js), the Inside page's
// inspector and the Try page's guide all use these, so they behave alike.
//
// Loaded in the head of every page (Base.astro), before the pages' own
// scripts. It only defines window.StewardLife and touches nothing.
(function () {
  var root = document.documentElement;
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)");

  // Motion off: the system setting, or the site's pause button.
  function still() { return root.dataset.motion !== "on" || reduce.matches; }

  // Remove a class and add it again, so its animation plays from the start.
  function replay(el, name) {
    if (!el || still()) return;
    el.classList.remove(name);
    void el.offsetWidth;
    el.classList.add(name);
  }

  // One blink (the .blink rule closes the eyes).
  function blink(art, ms) {
    if (!art || still() || document.hidden) return;
    art.classList.add("blink");
    setTimeout(function () { art.classList.remove("blink"); }, ms || 200);
  }

  // Blink every min to max ms, at a different moment each time, and never
  // while the tab is hidden or motion is off. Returns a function that stops it.
  function blinkEvery(art, min, max) {
    var timer = 0, stopped = false;
    (function next() {
      timer = setTimeout(function () {
        if (stopped) return;
        blink(art);
        next();
      }, min + Math.random() * (max - min));
    })();
    return function () { stopped = true; clearTimeout(timer); };
  }

  // Turn the eyes toward an element (or a point {x, y} on screen); null looks
  // ahead again. reach is how far the pupils move, in drawing units.
  function lookAt(art, target, reach) {
    if (!art) return;
    if (!target) {
      art.style.removeProperty("--lx");
      art.style.removeProperty("--ly");
      return;
    }
    var s = art.getBoundingClientRect();
    var x = target.x, y = target.y;
    if (target.getBoundingClientRect) {
      var r = target.getBoundingClientRect();
      x = r.left + r.width / 2;
      y = r.top + r.height / 2;
    }
    var dx = x - (s.left + s.width * 0.42), dy = y - (s.top + s.height * 0.6);
    var d = Math.max(1, Math.hypot(dx, dy));
    reach = reach || { x: 2.6, y: 2 };
    art.style.setProperty("--lx", (dx / d * reach.x).toFixed(2) + "px");
    art.style.setProperty("--ly", (dy / d * reach.y).toFixed(2) + "px");
  }

  // Play an act on a [data-act] holder for ms, then go back to `after`.
  // A newer act replaces an older one. Nothing changes with motion off.
  function actor(holder, rest) {
    var timer = 0;
    var self = {
      rest: rest || "",
      now: function () { return holder.dataset.act || ""; },
      play: function (name, ms, after) {
        if (still()) return;
        clearTimeout(timer);
        holder.dataset.act = name;
        if (ms) timer = setTimeout(function () { holder.dataset.act = after == null ? self.rest : after; }, ms);
      },
      settle: function () { clearTimeout(timer); holder.dataset.act = self.rest; },
    };
    holder.dataset.act = self.rest;
    return self;
  }

  window.StewardLife = { still: still, replay: replay, blink: blink, blinkEvery: blinkEvery, lookAt: lookAt, actor: actor };
})();
