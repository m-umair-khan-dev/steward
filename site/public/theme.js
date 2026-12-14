// Light or dark, and motion on or off: the visitor's choice (kept in this
// browser only), else the system's. Runs before paint, so the page never
// flashes the wrong theme or starts moving for someone who asked it not to.
(function () {
  var root = document.documentElement;
  function stored(key) {
    try { return localStorage.getItem(key); } catch (e) { return null; } // private mode
  }
  function store(key, value) {
    try { localStorage.setItem(key, value); } catch (e) { /* private mode */ }
  }
  var theme = stored("theme");
  var dark = theme ? theme === "dark" : window.matchMedia("(prefers-color-scheme: dark)").matches;
  root.dataset.theme = dark ? "dark" : "light";
  var motion = stored("motion");
  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  root.dataset.motion = motion ? motion : (still ? "off" : "on");
  root.classList.add("js");

  document.addEventListener("DOMContentLoaded", function () {
    var themeButton = document.getElementById("theme-toggle");
    if (themeButton) themeButton.addEventListener("click", function () {
      var next = root.dataset.theme === "dark" ? "light" : "dark";
      root.dataset.theme = next;
      store("theme", next);
    });
    var motionButton = document.getElementById("motion-toggle");
    if (motionButton) {
      var label = function () {
        var on = root.dataset.motion === "on";
        motionButton.setAttribute("aria-pressed", on ? "false" : "true");
        motionButton.setAttribute("aria-label", on ? "Pause the animations" : "Play the animations");
        motionButton.title = motionButton.getAttribute("aria-label");
      };
      label();
      motionButton.addEventListener("click", function () {
        var next = root.dataset.motion === "on" ? "off" : "on";
        root.dataset.motion = next;
        store("motion", next);
        label();
        document.dispatchEvent(new CustomEvent("motionchange"));
      });
    }
  });
})();
