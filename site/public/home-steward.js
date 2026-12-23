// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// The homepage Steward. Full guide to its behaviour and rules: docs/MASCOT.md.
//
// The Steward on the homepage (P6-T36): it lives behind the page and plays
// peek-a-boo with it. Each section names a block to hide behind (a card or
// the app window, which have solid backgrounds), the edge to peek from and
// an act for when it comes out (data-stations in index.astro). Arriving at
// a section it peeks out, looks both ways, ducks, then pops out ("boo!")
// and waves, points, sits on the card, thinks... While you stay it now and
// then ducks and peeks again a little further along; left alone it dozes
// until you scroll. It is drawn behind the page (body level, under main),
// so it never covers text or buttons, and sized to the screen. With motion
// off it stands at each section's spot (styles.css, "The Steward on the
// homepage").
(function () {
  var root = document.documentElement;
  var box = document.querySelector(".home-steward");
  var main = document.querySelector("main");
  if (!box || !main) return;
  document.body.insertBefore(box, main);
  var move = box.querySelector(".hs-move"), hop = box.querySelector(".hs-hop"), art = box.querySelector(".steward-mascot");
  var stations = JSON.parse(box.dataset.stations).map(function (s) { s.el = document.querySelector(s.at); return s; }).filter(function (s) { return s.el; });
  var still = function () { return root.dataset.motion !== "on" || window.matchMedia("(prefers-reduced-motion: reduce)").matches; };

  var current = null, act = "rest", state = "out", along = 0, busy = false, asleep = false;
  var timers = [], idleTimer, sleepTimer;
  function later(fn, ms) { var t = setTimeout(fn, ms); timers.push(t); return t; }
  function clearLater() { timers.forEach(clearTimeout); timers = []; }
  function setAct(name) { act = name; box.dataset.act = name; }
  function size() { return Math.round(Math.min(156, Math.max(76, window.innerWidth * 0.095))); }

  // The block to hide behind: the first of the station's choices on screen.
  function anchor(station) {
    var list = station.hide.split(",");
    for (var i = 0; i < list.length; i++) {
      var el = document.querySelector(list[i].trim());
      if (el && el.getClientRects().length && el.getBoundingClientRect().height > 40) return el;
    }
    return station.el;
  }
  // Where it stands for each state, in page coordinates. "hidden": all of
  // it behind the block; "peek": eyes over (or round) the edge; "out": in
  // front of the edge, standing on the block's top for a top edge.
  function spot(station, which) {
    var s = size(), h = s * 140 / 160, el = anchor(station), r = el.getBoundingClientRect();
    // Where the block will settle: a block still rising into view (.reveal)
    // is shifted down for a moment, and the Steward stands where it ends up.
    var lift = 0;
    for (var p = el; p && p !== document.body; p = p.parentElement) {
      var t = getComputedStyle(p).translate;
      if (t && t !== "none") { var parts = t.split(" "); lift += parseFloat(parts[1] || "0") || 0; }
    }
    var top = r.top - lift + window.scrollY, left = r.left + window.scrollX, vw = document.documentElement.clientWidth;
    var edge = station.edge;
    // No room beside the block (a phone): peek over its top instead.
    if (edge === "left" && r.left < s * 0.6) edge = "top";
    if (edge === "right" && vw - r.right < s * 0.6) edge = "top";
    var a = Math.max(0.08, Math.min(0.92, station.along + along));
    var x, y, face;
    if (edge === "top") {
      x = left + r.width * a - s / 2;
      y = which === "hidden" ? top + 6 : which === "peek" ? top - h * 0.66 : top - h * 0.9;
      face = a > 0.5 ? "left" : "right";
    } else {
      y = top + Math.min(r.height - h, Math.max(0, r.height * a - h / 2));
      var inside = edge === "left" ? left + 6 : left + r.width - s - 6;
      var peek = edge === "left" ? left - s * 0.5 : left + r.width - s * 0.5;
      var out = edge === "left" ? left - s - 4 : left + r.width + 4;
      x = which === "hidden" ? inside : which === "peek" ? peek : out;
      face = edge === "left" ? "left" : "right";
    }
    x = Math.max(4, Math.min(vw - s - 4, x));
    return { x: Math.round(x), y: Math.round(y), face: face, edge: edge, size: s };
  }
  function put(which, now) {
    // The layer is as tall as the page and clipped to its width, so an arm or a spark at the edge never makes the page scroll sideways.
    box.style.height = document.documentElement.scrollHeight + "px";
    if (!current) return;
    var p = spot(current, which);
    state = which;
    box.style.setProperty("--hs-size", p.size + "px");
    if (now) move.classList.add("now");
    move.style.transform = "translate(" + p.x + "px," + p.y + "px)";
    art.classList.toggle("face-left", p.face === "left");
    box.dataset.edge = p.edge;
    box.dataset.state = which;
    if (now) { void move.offsetWidth; move.classList.remove("now"); }
  }

  // The first time the page loads: it is there at once, peeking, busy
  // looking the other way; it notices you and startles, ducks, creeps back
  // up with darting eyes, then pops out with a grin and the section's act.
  function entrance(station) {
    busy = true;
    setAct("rest");
    put("peek", true);
    art.style.setProperty("--lx", "-2.4px");
    later(function () { art.style.removeProperty("--lx"); setAct("startle"); }, 900);
    later(function () { move.style.transitionDuration = "0.25s"; put("hidden"); }, 1500);
    later(function () { move.style.transitionDuration = "1.2s"; move.style.transitionTimingFunction = "ease-out"; put("peek"); setAct("sneak"); }, 2150);
    later(function () {
      move.style.transitionDuration = "0.45s"; move.style.transitionTimingFunction = "cubic-bezier(0.3, 1.5, 0.5, 1)";
      put("out");
      setAct("joy");
      hop.classList.remove("hopping"); void hop.offsetWidth; hop.classList.add("hopping");
    }, 3600);
    later(function () {
      move.style.transitionDuration = ""; move.style.transitionTimingFunction = "";
      hop.classList.remove("hopping");
      busy = false;
      setAct(station.act);
      scheduleIdle();
    }, 4500);
  }

  // Peek, look both ways, duck, then "boo!" and the section's act.
  function peekaboo(station, then) {
    busy = true;
    setAct("rest");
    put("peek");
    later(function () { art.style.setProperty("--lx", "-2px"); }, 650);
    later(function () { art.style.setProperty("--lx", "2px"); }, 1150);
    later(function () { art.style.removeProperty("--lx"); put("hidden"); }, 1700);
    later(function () {
      put("out");
      setAct("joy");
      hop.classList.remove("hopping"); void hop.offsetWidth; hop.classList.add("hopping");
    }, 2400);
    later(function () { hop.classList.remove("hopping"); busy = false; setAct(station.act); if (then) then(); }, 3300);
  }
  function goTo(station, first) {
    if (station === current || chasing) { if (chasing) current = station; return; }
    var from = current;
    current = station;
    along = 0;
    clearLater();
    clearTimeout(idleTimer);
    box.hidden = false;
    // With motion off it is simply there, doing the section's act.
    if (still()) { put("out", true); setAct(station.act); return; }
    if (first || !from) { entrance(station); return; }
    // Walk over to the new block at an even pace, behind the page, facing
    // the way it goes, and hide behind it.
    busy = true;
    setAct("walk");
    var a = spot(from, state), b = spot(station, "hidden");
    var far = Math.hypot(b.x - a.x, b.y - a.y);
    var ms = Math.round(Math.min(2600, Math.max(700, far / 0.32)));
    move.style.transitionDuration = ms + "ms";
    move.style.transitionTimingFunction = "cubic-bezier(0.3, 0, 0.7, 1)";
    put("hidden");
    if (Math.abs(b.x - a.x) > 8) art.classList.toggle("face-left", b.x < a.x);
    later(function () {
      move.style.transitionDuration = "";
      move.style.transitionTimingFunction = "";
      peekaboo(station, scheduleIdle);
    }, ms + 50);
  }

  // Now and then while you read: duck, and peek again a little further along.
  function scheduleIdle() {
    clearTimeout(idleTimer);
    if (still()) return;
    idleTimer = setTimeout(function () {
      if (!busy && !asleep && current && !box.hidden) {
        var roll = Math.random();
        if (roll < 0.4) {
          along = (Math.random() - 0.5) * 0.3;
          peekaboo(current);
        } else if (roll < 0.7) {
          art.classList.add("blink");
          setTimeout(function () { art.classList.remove("blink"); }, 180);
        } else if (act !== "sit") {
          var base = act;
          setAct("wave");
          setTimeout(function () { if (act === "wave") setAct(base); }, 1600);
        }
      }
      scheduleIdle();
    }, 7000 + Math.random() * 7000);
  }

  // Left alone for a minute, it dozes; anything you do wakes it.
  function stir() {
    clearTimeout(sleepTimer);
    if (asleep) {
      asleep = false;
      setAct("joy");
      later(function () { if (current) setAct(current.act); }, 1200);
      scheduleIdle();
    }
    sleepTimer = setTimeout(function () {
      if (!still() && current && !busy && !box.hidden) { asleep = true; clearTimeout(idleTimer); setAct("sleep"); }
    }, 60000);
  }
  ["scroll", "keydown", "pointerdown"].forEach(function (type) { window.addEventListener(type, stir, { passive: true }); });

  // It looks toward the pointer when it comes near.
  var looking = false;
  document.addEventListener("pointermove", function (e) {
    stir();
    if (looking || box.hidden || still() || busy || chasing) return;
    looking = true;
    requestAnimationFrame(function () {
      looking = false;
      var b = art.getBoundingClientRect();
      var dx = e.clientX - (b.left + b.width / 2), dy = e.clientY - (b.top + b.height * 0.6);
      var near = Math.hypot(dx, dy) < 420;
      var flip = art.classList.contains("face-left") ? -1 : 1;
      art.style.setProperty("--lx", near ? (Math.max(-2.2, Math.min(2.2, dx / 60)) * flip).toFixed(1) + "px" : "0px");
      art.style.setProperty("--ly", near ? Math.max(-1.6, Math.min(1.6, dy / 80)).toFixed(1) + "px" : "0px");
    });
  }, { passive: true });

  // The chase (P6-T41), an Easter egg: shake the mouse and it notices,
  // startles, and runs after the pointer behind the page, which becomes a
  // little ghost. It grabs when it gets close and huffs or trips when the
  // ghost gets away, gives up after a few seconds, catches its breath and
  // walks back. Mouse only (never touch), never with motion off, and at
  // most once every 90 seconds. Clicks and links are never touched: the
  // Steward is behind the page and takes no pointer events.
  var chasing = false, lastChase = -Infinity, trail = [], cx = 0, cy = 0, frame = 0;
  var fine = window.matchMedia("(hover: hover) and (pointer: fine)");
  var COOL = 90000, LENGTH = 7000;
  document.addEventListener("pointermove", function (e) {
    cx = e.clientX; cy = e.clientY;
    if (chasing || e.pointerType !== "mouse" || !fine.matches || still() || box.hidden || !current) return;
    var now = performance.now();
    if (now - lastChase < COOL) return;
    // A busy browser folds several moves into one event; a quick shake
    // must still count, so take every move it folded in.
    var moves = e.getCoalescedEvents ? e.getCoalescedEvents() : [];
    if (!moves.length) moves = [e];
    moves.forEach(function (m) { trail.push({ x: m.clientX, y: m.clientY, t: now }); });
    while (trail.length && now - trail[0].t > 1000) trail.shift();
    // Shaking: four or more sharp turns, or a lot of ground, within a second.
    var turns = 0, dist = 0, dir = 0;
    for (var i = 1; i < trail.length; i++) {
      var dx = trail[i].x - trail[i - 1].x, dy = trail[i].y - trail[i - 1].y;
      dist += Math.hypot(dx, dy);
      var d = Math.abs(dx) >= Math.abs(dy) ? Math.sign(dx) * 1 : Math.sign(dy) * 2;
      if (Math.max(Math.abs(dx), Math.abs(dy)) > 25 && d) { if (dir && d === -dir) turns++; dir = d; }
    }
    if (turns >= 4 || dist > 4000) { trail = []; startChase(); }
  }, { passive: true });
  document.addEventListener("pointerleave", function () { if (chasing) endChase(); });
  document.documentElement.addEventListener("mouseleave", function () { if (chasing) endChase(); });

  function startChase() {
    chasing = true;
    busy = true;
    lastChase = performance.now();
    box.dataset.chase = "on";
    clearLater();
    clearTimeout(idleTimer);
    asleep = false;
    // Caught out: "!", wide eyes, a jolt. Then it is off.
    setAct("startle");
    move.style.transitionDuration = "0.4s";
    put("out");
    later(function () {
      root.classList.add("steward-chase");
      setAct("run");
      move.classList.add("now");
      var started = performance.now(), last = started, x = currentX(), y = currentY(), grabbed = 0, pauseTill = 0, nextTrip = started + 1800 + Math.random() * 1500;
      function step(t) {
        if (!chasing) return;
        var dt = Math.min(48, t - last); last = t;
        var s = size(), h = s * 140 / 160;
        var tx = cx + window.scrollX - s / 2, ty = cy + window.scrollY - h * 0.55;
        var dx = tx - x, dy = ty - y, far = Math.hypot(dx, dy);
        if (t > pauseTill) {
          if (act !== "run") setAct("run");
          // Fast, but never quite fast enough.
          var speed = Math.min(0.85, 0.25 + far / 900) * dt;
          if (far > 1) { x += dx / far * Math.min(far, speed); y += dy / far * Math.min(far, speed); }
          art.classList.toggle("face-left", dx < -4);
          if (far < s * 0.45 && !grabbed) { grabbed = t; setAct("grab"); pauseTill = t + 380; }
          else if (grabbed && far > s * 1.3) {
            // It got away: trip over its own feet, or huff and shake its head.
            grabbed = 0;
            setAct(Math.random() < 0.5 ? "stumble" : "huff");
            pauseTill = t + 650;
          } else if (t > nextTrip && far > s) {
            setAct("stumble"); pauseTill = t + 550; nextTrip = t + 2200 + Math.random() * 2000;
          }
        }
        var vw = document.documentElement.clientWidth, dh = document.documentElement.scrollHeight;
        x = Math.max(4, Math.min(vw - s - 4, x)); y = Math.max(4, Math.min(dh - h - 4, y));
        move.style.transform = "translate(" + Math.round(x) + "px," + Math.round(y) + "px)";
        // Eyes on the ghost.
        art.style.setProperty("--lx", (Math.max(-2.2, Math.min(2.2, Math.abs(dx) / 50))).toFixed(1) + "px");
        art.style.setProperty("--ly", (Math.max(-1.6, Math.min(1.6, dy / 60))).toFixed(1) + "px");
        if (t - started > LENGTH) { endChase(); return; }
        frame = requestAnimationFrame(step);
      }
      frame = requestAnimationFrame(step);
    }, 550);
  }
  function currentX() { var m = /translate\((-?[\d.]+)px/.exec(move.style.transform); return m ? +m[1] : 0; }
  function currentY() { var m = /translate\([^,]+,\s*(-?[\d.]+)px/.exec(move.style.transform); return m ? +m[1] : 0; }
  function endChase() {
    if (!chasing) return;
    chasing = false;
    cancelAnimationFrame(frame);
    clearLater();
    root.classList.remove("steward-chase");
    art.style.removeProperty("--lx"); art.style.removeProperty("--ly");
    move.classList.remove("now");
    // Out of breath, then back to its block the usual way.
    setAct("tired");
    later(function () {
      delete box.dataset.chase;
      var here = { x: currentX(), y: currentY() }, there = spot(current, "hidden");
      var ms = Math.round(Math.min(2600, Math.max(700, Math.hypot(there.x - here.x, there.y - here.y) / 0.32)));
      setAct("walk");
      move.style.transitionDuration = ms + "ms";
      move.style.transitionTimingFunction = "cubic-bezier(0.3, 0, 0.7, 1)";
      put("hidden");
      if (Math.abs(there.x - here.x) > 8) art.classList.toggle("face-left", there.x < here.x);
      later(function () {
        move.style.transitionDuration = ""; move.style.transitionTimingFunction = "";
        peekaboo(current, scheduleIdle);
      }, ms + 50);
    }, 1300);
  }

  // The section in the middle of the screen picks the block.
  var seen = new Map();
  var watch = new IntersectionObserver(function (entries) {
    entries.forEach(function (e) { seen.set(e.target, e.isIntersecting); });
    var next = null;
    stations.forEach(function (s) { if (seen.get(s.el)) next = next || s; });
    if (next) goTo(next, !current);
  }, { rootMargin: "-40% 0px -40% 0px" });

  // Blocks move when the page reflows (tabs, reveals, a new width).
  var settle;
  function refit() { clearTimeout(settle); settle = setTimeout(function () { if (current && !busy) put(state, true); }, 120); }
  window.addEventListener("resize", refit);
  if (window.ResizeObserver) new ResizeObserver(refit).observe(main);

  function begin() {
    stations.forEach(function (s) { watch.observe(s.el); });
    var middle = window.innerHeight / 2, pick = stations[0];
    stations.forEach(function (s) { var r = s.el.getBoundingClientRect(); if (r.top <= middle && r.bottom >= middle) pick = s; });
    goTo(pick, true);
    stir();
  }
  // There from the moment the page loads.
  begin();
})();
