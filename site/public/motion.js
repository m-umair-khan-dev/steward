// The page's movement (P6-T10). Nothing here is needed to read the page:
// without it, or with motion off, every section is simply there.
//  - Sections rise into view as you reach them.
//  - Each feature card plays its animation only while it is on screen.
//  - The shapes behind the page drift at three depths as you scroll.
//  - Feature cards lean toward the mouse.
(function () {
  var root = document.documentElement;
  var on = function () { return root.dataset.motion === "on"; };

  // Sections and cards rise in once.
  var reveal = new IntersectionObserver(function (entries) {
    entries.forEach(function (entry) {
      if (entry.isIntersecting) {
        entry.target.classList.add("in");
        reveal.unobserve(entry.target);
      }
    });
  }, { rootMargin: "0px 0px -8% 0px", threshold: 0.12 });
  document.querySelectorAll(".reveal").forEach(function (el) { reveal.observe(el); });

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

  // Parallax: one number, written once a frame while scrolling.
  var ticking = false;
  function paint() {
    ticking = false;
    root.style.setProperty("--scroll", on() ? String(window.scrollY) : "0");
  }
  window.addEventListener("scroll", function () {
    if (!ticking) { ticking = true; window.requestAnimationFrame(paint); }
  }, { passive: true });
  document.addEventListener("motionchange", paint);
  paint();
})();
