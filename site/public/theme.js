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
  // The browser bar's colour follows the theme picked here, not only the
  // system's (Base.astro has one for each).
  function paint(name) {
    root.dataset.theme = name;
    var bars = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < bars.length; i++) {
      bars[i].setAttribute("content", name === "dark" ? "#120d11" : "#77216f");
      bars[i].removeAttribute("media");
    }
  }
  paint(dark ? "dark" : "light");
  var motion = stored("motion");
  var still = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  root.dataset.motion = motion ? motion : (still ? "off" : "on");
  root.classList.add("js");

  // The change of theme as a little dusk or dawn (motion on only). The new
  // theme spreads in a circle from the button (View Transitions); on the way
  // to dark a sunset glow passes and stars come out, on the way to light a
  // sunrise glow. Browsers without View Transitions fade the colours instead.
  var busy = false;
  function changeOver(button, next, apply) {
    if (busy) { apply(); return; }
    busy = true;
    var box = button.getBoundingClientRect();
    var x = box.left + box.width / 2, y = box.top + box.height / 2;
    var r = Math.hypot(Math.max(x, window.innerWidth - x), Math.max(y, window.innerHeight - y));
    root.style.setProperty("--vt-x", x + "px");
    root.style.setProperty("--vt-y", y + "px");
    root.style.setProperty("--vt-r", r + "px");
    var mood = next === "dark" ? "to-dark" : "to-light";
    root.classList.add(mood);
    var sky = null;
    var update = function () {
      apply();
      sky = document.createElement("div");
      sky.className = "sky " + mood;
      sky.setAttribute("aria-hidden", "true");
      if (next === "dark") {
        for (var i = 0; i < 46; i++) {
          var star = document.createElement("i");
          star.style.left = (Math.random() * 100).toFixed(1) + "%";
          star.style.top = (Math.random() * 70).toFixed(1) + "%";
          star.style.animationDelay = (0.5 + Math.random() * 1.0).toFixed(2) + "s";
          star.style.setProperty("--s", (1 + Math.random() * 2.2).toFixed(1) + "px");
          sky.appendChild(star);
        }
      }
      document.body.appendChild(sky);
    };
    var done = function () {
      root.classList.remove("to-dark", "to-light", "theme-fade");
      window.setTimeout(function () { if (sky) sky.remove(); busy = false; }, 1200);
    };
    if (document.startViewTransition) {
      var t = document.startViewTransition(update);
      t.finished.then(done, done);
    } else {
      root.classList.add("theme-fade");
      update();
      window.setTimeout(done, 1700);
    }
  }

  document.addEventListener("DOMContentLoaded", function () {
    var themeButton = document.getElementById("theme-toggle");
    if (themeButton) themeButton.addEventListener("click", function () {
      var next = root.dataset.theme === "dark" ? "light" : "dark";
      var apply = function () { paint(next); store("theme", next); };
      var calm = root.dataset.motion !== "on" || window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      if (calm) { apply(); return; }
      changeOver(themeButton, next, apply);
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
