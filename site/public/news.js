// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The bell in the header (P6-T34): new versions of Steward and what's new
// on the website. What was read, and whether to notify, is kept in this
// browser only; nothing is sent anywhere. The list comes with the page and
// is asked for again (news.json) when the page opens, every half hour and
// when the tab comes back, so an open page hears about a deploy. With
// notifications on, each new item also shows as a browser notification.
(function () {
  var root = document.documentElement;
  var bell = document.getElementById("news-toggle");
  var panel = document.getElementById("news-panel");
  var data = document.getElementById("news-data");
  if (!bell || !panel || !data) return;
  var list = panel.querySelector(".news-list");
  var count = bell.querySelector(".news-count");
  var readAll = panel.querySelector(".news-read");
  var notify = document.getElementById("news-notify");
  var notifyHint = panel.querySelector(".news-hint");
  var banner = document.querySelector(".news-banner");
  var base = bell.dataset.base || "/";
  var icon = base + "icon.svg";

  function stored(key) { try { return localStorage.getItem(key); } catch (e) { return null; } }
  function store(key, value) { try { localStorage.setItem(key, value); } catch (e) { /* private mode */ } }
  function ids(key) { try { return JSON.parse(stored(key) || "[]"); } catch (e) { return []; } }

  var items = JSON.parse(data.textContent).items;
  var DAY = 86400000;
  var age = function (item) { return Date.now() - Date.parse(item.date + "T12:00:00Z"); };

  // A first visit starts with only the last three weeks unread, so nobody
  // arrives to a pile of old news.
  if (stored("news-seen") === null) {
    store("news-seen", JSON.stringify(items.filter(function (i) { return age(i) > 21 * DAY; }).map(function (i) { return i.id; })));
    store("news-told", JSON.stringify(items.map(function (i) { return i.id; })));
  }
  var seen = function () { return ids("news-seen"); };
  var unread = function () { var s = seen(); return items.filter(function (i) { return s.indexOf(i.id) === -1; }); };
  function markSeen(list) {
    var s = seen();
    list.forEach(function (id) { if (s.indexOf(id) === -1) s.push(id); });
    store("news-seen", JSON.stringify(s));
  }

  var KIND = { version: "New version", site: "On the website" };
  var GLYPH = {
    version: "M12 4v10.5M7.5 10 12 14.5 16.5 10M5 19.5h14",
    site: "M12 3.5l1.7 4.8 4.8 1.7-4.8 1.7L12 16.5l-1.7-4.8L5.5 10l4.8-1.7zM18.5 15l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z",
  };
  var when = function (date) {
    return new Date(date + "T12:00:00Z").toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
  };
  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text) e.textContent = text;
    return e;
  }
  function glyph(kind) {
    var span = el("span", "news-ic news-" + kind);
    span.setAttribute("aria-hidden", "true");
    span.innerHTML = '<svg viewBox="0 0 24 24"><path d="' + GLYPH[kind] + '"/></svg>';
    return span;
  }

  var open = false;
  function render() {
    var fresh = unread(), freshIds = fresh.map(function (i) { return i.id; });
    // The badge clears as soon as the list is open; the "New" marks stay
    // until it closes, so you can still see which ones they were.
    var n = open ? 0 : fresh.length;
    count.hidden = n === 0;
    count.textContent = n > 9 ? "9+" : String(n);
    bell.classList.toggle("has-news", n > 0);
    bell.setAttribute("aria-label", n ? "News, " + n + " new" : "News");
    list.textContent = "";
    items.forEach(function (item) {
      var li = el("li"), a = el("a", "news-item");
      a.href = item.href;
      if (freshIds.indexOf(item.id) !== -1) a.classList.add("unread");
      a.appendChild(glyph(item.kind));
      var body = el("span", "news-body");
      var meta = el("span", "news-meta", KIND[item.kind] + " · " + when(item.date));
      if (a.classList.contains("unread")) meta.appendChild(el("span", "news-new", "New"));
      body.appendChild(meta);
      body.appendChild(el("b", "news-title", item.title));
      body.appendChild(el("span", "news-text", item.text));
      a.appendChild(body);
      li.appendChild(a);
      list.appendChild(li);
    });
    readAll.disabled = fresh.length === 0;
    showBanner(fresh);
    edges();
  }
  // A shadow under the title or over Notify me when the list goes on.
  function edges() {
    panel.classList.toggle("more-above", list.scrollTop > 2);
    panel.classList.toggle("more-below", list.scrollTop + list.clientHeight < list.scrollHeight - 2);
  }
  list.addEventListener("scroll", edges, { passive: true });

  // The newest unread item from the last fortnight also shows as a strip
  // under the header, until it is read or closed.
  function showBanner(fresh) {
    if (!banner) return;
    var item = fresh.filter(function (i) { return age(i) <= 14 * DAY; })[0];
    if (!item || open) { banner.hidden = true; return; }
    banner.querySelector(".news-banner-kind").textContent = KIND[item.kind];
    banner.querySelector(".news-banner-title").textContent = item.title;
    var go = banner.querySelector(".news-banner-go");
    go.href = item.href;
    banner.dataset.id = item.id;
    banner.hidden = false;
  }
  if (banner) {
    banner.querySelector(".news-banner-close").addEventListener("click", function () { markSeen([banner.dataset.id]); render(); });
    banner.querySelector(".news-banner-go").addEventListener("click", function () { markSeen([banner.dataset.id]); });
  }

  function setOpen(on) {
    if (on === open) return;
    if (!on) markSeen(items.map(function (i) { return i.id; }));
    open = on;
    panel.hidden = !on;
    bell.setAttribute("aria-expanded", String(on));
    render();
    if (on) {
      list.scrollTop = 0;
      edges();
      var first = panel.querySelector(".news-item");
      (first || readAll).focus({ preventScroll: true });
    }
  }
  bell.addEventListener("click", function () { setOpen(!open); });
  readAll.addEventListener("click", function () { markSeen(items.map(function (i) { return i.id; })); render(); });
  list.addEventListener("click", function (e) { if (e.target.closest(".news-item")) markSeen(items.map(function (i) { return i.id; })); });
  document.addEventListener("keydown", function (e) {
    if (e.key === "Escape" && open) { setOpen(false); bell.focus(); }
  });
  document.addEventListener("pointerdown", function (e) {
    if (open && !panel.contains(e.target) && !bell.contains(e.target)) setOpen(false);
  });
  panel.addEventListener("focusout", function (e) {
    if (open && e.relatedTarget && !panel.contains(e.relatedTarget) && !bell.contains(e.relatedTarget)) setOpen(false);
  });

  // Notifications: only when the visitor turns them on, and only for news
  // that arrives after that.
  var can = "Notification" in window;
  var on = function () { return can && stored("news-notify") === "on" && Notification.permission === "granted"; };
  function hint(text) { notifyHint.textContent = text; notifyHint.hidden = !text; }
  function syncSwitch() {
    notify.checked = on();
    if (!can) { notify.disabled = true; hint("This browser can’t show notifications. Follow the feed instead."); }
    else if (Notification.permission === "denied") hint("Notifications are blocked for this site. Allow them in the browser’s site settings, then turn this on.");
    else hint("");
  }
  notify.addEventListener("change", function () {
    if (!notify.checked) { store("news-notify", "off"); syncSwitch(); return; }
    Notification.requestPermission().then(function (permission) {
      if (permission === "granted") {
        store("news-notify", "on");
        store("news-told", JSON.stringify(items.map(function (i) { return i.id; })));
        cheer();
        tell("Notifications are on", "You’ll hear about new versions and website news while a Steward page is open.", null, "news-on");
      }
      syncSwitch();
    });
  });
  // Turning notifications on: Steward rings its bell (styles.css, "The
  // Steward rings"). With motion off it simply stands there, bell in hand.
  var cheerBox = panel.querySelector(".news-cheer"), status = panel.querySelector(".news-status"), cheerTimer;
  function cheer() {
    clearTimeout(cheerTimer);
    cheerBox.hidden = false;
    cheerBox.classList.remove("ringing");
    bell.classList.remove("rang");
    void cheerBox.offsetWidth; // restart the animation
    cheerBox.classList.add("ringing");
    bell.classList.add("rang");
    status.textContent = "Notifications are on.";
    cheerTimer = setTimeout(function () {
      cheerBox.classList.add("done");
      setTimeout(function () { cheerBox.hidden = true; cheerBox.classList.remove("ringing", "done"); bell.classList.remove("rang"); }, 450);
    }, 5200);
  }
  function tell(title, body, href, tag) {
    try {
      var n = new Notification(title, { body: body, icon: icon, tag: tag });
      n.onclick = function () { window.focus(); if (href) location.href = href; n.close(); };
    } catch (e) { /* some mobile browsers allow notifications only from a service worker */ }
  }
  function announce() {
    if (!on()) return;
    var told = ids("news-told");
    unread().forEach(function (item) {
      if (told.indexOf(item.id) !== -1) return;
      tell(item.kind === "version" ? item.title : "New on the Steward website: " + item.title, item.text, item.href, item.id);
      told.push(item.id);
    });
    store("news-told", JSON.stringify(told));
  }

  // Ask for the newest list: on load, when the tab comes back, and every
  // half hour while it is open.
  var last = 0;
  function refresh() {
    if (Date.now() - last < 60000) return;
    last = Date.now();
    fetch(base + "news.json", { cache: "no-cache" }).then(function (r) { return r.ok ? r.json() : null; }).then(function (json) {
      if (!json || !Array.isArray(json.items)) return;
      items = json.items;
      render();
      announce();
    }).catch(function () { /* offline: keep the list the page came with */ });
  }
  document.addEventListener("visibilitychange", function () { if (document.visibilityState === "visible") refresh(); });
  setInterval(refresh, 30 * 60000);
  window.addEventListener("storage", function (e) { if (e.key && e.key.indexOf("news-") === 0) { render(); syncSwitch(); } });

  bell.hidden = false;
  root.classList.add("has-bell");
  syncSwitch();
  render();
  announce();
  refresh();
})();
