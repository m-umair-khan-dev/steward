// The page's movement (P6-T10). Nothing here is needed to read the page:
// without it, or with motion off, every section is simply there.
//  - Sections rise into view as you reach them.
//  - Each feature card plays its animation only while it is on screen.
//  - The shapes behind the page drift at three depths as you scroll.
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
