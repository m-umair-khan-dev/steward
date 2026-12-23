// The page's movement (P6-T10). Nothing here is needed to read the page:
// without it, or with motion off, every section is simply there.
//  - Sections rise into view as you reach them.
//  - Each feature card plays its animation only while it is on screen.
//  - The shapes behind the page drift at three depths as you scroll.
//  - Feature cards lean toward the mouse; the hero window and the main
//    buttons follow it too.
(function () {
  var root = document.documentElement;
  var on = function () { return root.dataset.motion === "on"; };

  // Sections and cards rise in once. Nothing rises while the welcome still
  // covers the page; as it lifts, everything on the first screen rises in,
  // however little of it shows (the hero window starts near the bottom of
  // a short screen, too little of it to count, and stayed invisible under
  // the Steward standing on it until you scrolled; P6-T45).
  var welcome = function () { return root.classList.contains("intro"); };
  var reveal = new IntersectionObserver(function (entries) {
    if (welcome()) return;
    entries.forEach(function (entry) {
      if (entry.isIntersecting) {
        entry.target.classList.add("in");
        reveal.unobserve(entry.target);
      }
    });
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.12 });
  document.querySelectorAll(".reveal").forEach(function (el) { reveal.observe(el); });
  function firstScreen() {
    document.querySelectorAll(".reveal:not(.in)").forEach(function (el) {
      var r = el.getBoundingClientRect();
      if (r.top < window.innerHeight && r.bottom > 0) { el.classList.add("in"); reveal.unobserve(el); }
    });
  }
  if (welcome()) {
    var lifted = new MutationObserver(function () {
      if (!welcome()) { lifted.disconnect(); requestAnimationFrame(firstScreen); }
    });
    lifted.observe(root, { attributes: true, attributeFilter: ["class"] });
  } else firstScreen();

  // Demos play while visible; off screen they rest, which saves the battery.
  var demos = new IntersectionObserver(function (entries) {
    entries.forEach(function (entry) {
      entry.target.classList.toggle("is-playing", entry.isIntersecting);
    });
  }, { threshold: 0.25 });
  document.querySelectorAll(".demo").forEach(function (el) { demos.observe(el); });

  // Feature cards lean toward the mouse (up to 6 degrees). Touch screens
  // and motion off leave them flat.
  if (window.matchMedia("(hover: hover) and (pointer: fine)").matches) {
    document.querySelectorAll(".demo.mini").forEach(function (card) {
      var frame = 0, x = 0, y = 0;
      function lean() {
        frame = 0;
        var box = card.getBoundingClientRect();
        var px = (x - box.left) / box.width, py = (y - box.top) / box.height;
        card.style.setProperty("--ry", ((px - 0.5) * 12).toFixed(2) + "deg");
        card.style.setProperty("--rx", ((0.5 - py) * 12).toFixed(2) + "deg");
        card.style.setProperty("--gx", (px * 100).toFixed(1) + "%");
        card.style.setProperty("--gy", (py * 100).toFixed(1) + "%");
      }
      card.addEventListener("pointermove", function (e) {
        if (!on()) return;
        x = e.clientX; y = e.clientY;
        card.classList.add("tilting");
        if (!frame) frame = window.requestAnimationFrame(lean);
      });
      card.addEventListener("pointerleave", function () {
        if (frame) { window.cancelAnimationFrame(frame); frame = 0; }
        card.classList.remove("tilting");
        card.style.setProperty("--rx", "0deg");
        card.style.setProperty("--ry", "0deg");
      });
    });
  }

  // With a mouse: the hero window follows it a little in 3D, and the main
  // buttons lean toward it as it comes near.
  if (window.matchMedia("(hover: hover) and (pointer: fine)").matches) {
    var hero = document.querySelector(".hero-demo");
    if (hero) {
      var hFrame = 0, hx = 0, hy = 0;
      window.addEventListener("pointermove", function (e) {
        hx = e.clientX; hy = e.clientY;
        if (!hFrame) hFrame = window.requestAnimationFrame(function () {
          hFrame = 0;
          if (!on()) { hero.style.removeProperty("--hx"); hero.style.removeProperty("--hy"); return; }
          var box = hero.getBoundingClientRect();
          if (box.bottom < 0 || box.top > window.innerHeight) return;
          var px = (hx - (box.left + box.width / 2)) / window.innerWidth;
          var py = (hy - (box.top + box.height / 3)) / window.innerHeight;
          hero.style.setProperty("--hx", (px * 7).toFixed(2) + "deg");
          hero.style.setProperty("--hy", (-py * 5).toFixed(2) + "deg");
        });
      }, { passive: true });
    }
    document.querySelectorAll(".magnet").forEach(function (button) {
      button.addEventListener("pointermove", function (e) {
        if (!on()) return;
        var box = button.getBoundingClientRect();
        button.style.setProperty("--mx", ((e.clientX - box.left - box.width / 2) * 0.25).toFixed(1) + "px");
        button.style.setProperty("--my", ((e.clientY - box.top - box.height / 2) * 0.35).toFixed(1) + "px");
      });
      button.addEventListener("pointerleave", function () {
        button.style.setProperty("--mx", "0px");
        button.style.setProperty("--my", "0px");
      });
    });
  }

  // Parallax: one number, written once a frame while scrolling.
  // Each layer gets its own transform; a variable on the page's root made
  // the browser restyle the whole page on every frame of a scroll (P6-T20).
  var ticking = false;
  var layers = [].slice.call(document.querySelectorAll(".ambient .layer")).map(function (el) {
    return { el: el, depth: parseFloat(getComputedStyle(el).getPropertyValue("--depth")) || 0 };
  });
  function paint() {
    ticking = false;
    var y = on() ? window.scrollY : 0;
    layers.forEach(function (l) { l.el.style.transform = "translate3d(0," + (-y * l.depth).toFixed(1) + "px,0)"; });
  }
  window.addEventListener("scroll", function () {
    if (!ticking) { ticking = true; window.requestAnimationFrame(paint); }
  }, { passive: true });
  document.addEventListener("motionchange", paint);
  paint();
})();
