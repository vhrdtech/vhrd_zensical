// vz: plays a page's terminal recordings in place of their transcripts, written by `vz` (do not edit). A recording
// is a `figure.vz-cast` whose `data-vz-cast` names its asciicast file; its transcript, `.vz-cast-transcript`, is
// what the page shows. Once the figure comes within 200px of the view, on a screen 40rem or wider, without
// reduced motion, the script loads the self-hosted asciinema-player beside it (vz-asciinema-player.js and .css,
// loaded once per page) and swaps the player in for the transcript: autoplaying, looping, idle time cut to 2 s.
// A narrow screen, reduced motion, no JavaScript or a player that fails to load keep the transcript. Pages that
// instant navigation loads later are scanned too; instant navigation swaps the head the player's stylesheet was added
// to, so each recording that starts adds it again where it is gone. The player reads its colours from the page's
// scheme once, when it starts: when the reader switches between light and dark, each playing recording starts again
// where it was, in the new scheme's colours.
(function () {
  var WIDE = "(min-width: 40rem)";
  var CALM = "(prefers-reduced-motion: reduce)";
  var PLAYER = "vz-asciinema-player.js";
  var PLAYER_CSS = "../stylesheets/vz-asciinema-player.css";
  // The attribute that marks the player's stylesheet link this script adds
  var STYLE_MARK = "data-vz-cast-style";
  var OPTIONS = { theme: "vz", fit: "width", autoPlay: true, loop: true, idleTimeLimit: 2 };
  // The player measures its cells with the font it is given, and it reads that font outside .vz-cast, where the
  // page's code font is not set: left alone it measures one font and draws another, and a wide line is clipped.
  var FONT_VAR = "--md-code-font-family";
  // The attribute the theme switches between light and dark on the page's body
  var SCHEME = "data-md-color-scheme";

  var self = document.currentScript;
  var here = self && self.src ? self.src : "";
  if (!here && typeof document.querySelector === "function") {
    var tag = document.querySelector('script[src*="vz-casts.js"]');
    here = tag ? tag.src : "";
  }
  var loading = null;
  var observer = null;
  var watching = false;

  function matches(query) {
    return typeof window.matchMedia === "function" && window.matchMedia(query).matches;
  }

  // The player's stylesheet in the page's head, added when it is not there: on the first recording, and on each
  // page instant navigation loads, whose head no longer holds it. Without it the player draws only its cursor. The
  // promise settles once the stylesheet has loaded: a player started before measures its cells unstyled, and its
  // screen does not fit the figure.
  function stylesheet() {
    var link = document.querySelector("link[" + STYLE_MARK + "]");
    if (link) return link.vzLoaded;
    link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = new URL(PLAYER_CSS, here).href;
    link.setAttribute(STYLE_MARK, "");
    link.vzLoaded = new Promise(function (resolve, reject) {
      link.onload = resolve;
      link.onerror = reject;
    });
    document.head.appendChild(link);
    return link.vzLoaded;
  }

  // The player's global, loading its script the first time
  function player() {
    if (loading) return loading;
    loading = new Promise(function (resolve, reject) {
      if (window.AsciinemaPlayer) return resolve(window.AsciinemaPlayer);
      var script = document.createElement("script");
      script.src = new URL(PLAYER, here).href;
      script.onload = function () {
        if (window.AsciinemaPlayer) resolve(window.AsciinemaPlayer);
        else reject(new Error("no AsciinemaPlayer"));
      };
      script.onerror = reject;
      document.body.appendChild(script);
    });
    return loading;
  }

  function options(mount) {
    var out = {};
    for (var key in OPTIONS) out[key] = OPTIONS[key];
    var font = "";
    if (typeof window.getComputedStyle === "function") font = window.getComputedStyle(mount).getPropertyValue(FONT_VAR).trim();
    if (font) out.terminalFontFamily = font;
    return out;
  }

  // Starts the player in `figure`, `startAt` seconds in; a player already there is replaced
  function mount(ap, figure, startAt) {
    var old = figure.querySelector(".vz-cast-player");
    var div = document.createElement("div");
    div.className = "vz-cast-player";
    if (old) figure.replaceChild(div, old);
    else figure.insertBefore(div, figure.firstChild);
    var opts = options(div);
    if (startAt > 0) opts.startAt = startAt;
    figure.vzCastPlayer = ap.create(figure.getAttribute("data-vz-cast-url"), div, opts);
  }

  function play(figure) {
    Promise.all([player(), stylesheet()]).then(
      function (loaded) {
        var ap = loaded[0];
        if (figure.querySelector(".vz-cast-player")) return;
        mount(ap, figure, 0);
        var transcript = figure.querySelector(".vz-cast-transcript");
        if (transcript) transcript.hidden = true;
        figure.classList.add("vz-cast-live");
        watchScheme();
      },
      function () {
        // the player or its stylesheet did not load: the transcript stays
      }
    );
  }

  // Each playing recording again, where it was, in the colours of the scheme the reader switched to
  function recolour() {
    var live = document.querySelectorAll("figure.vz-cast-live");
    if (live.length === 0) return;
    player().then(function (ap) {
      for (var i = 0; i < live.length; i++) {
        var old = live[i].vzCastPlayer;
        var at = old && typeof old.getCurrentTime === "function" ? old.getCurrentTime() || 0 : 0;
        if (old && typeof old.dispose === "function") old.dispose();
        mount(ap, live[i], at);
      }
    });
  }

  function watchScheme() {
    if (watching || typeof window.MutationObserver !== "function" || !document.body) return;
    watching = true;
    new window.MutationObserver(recolour).observe(document.body, { attributes: true, attributeFilter: [SCHEME] });
  }

  function seen(entries) {
    for (var i = 0; i < entries.length; i++) {
      var e = entries[i];
      // a narrow screen keeps watching: the figure plays once the window is wide enough and it comes back in view
      if (!e.isIntersecting || !matches(WIDE)) continue;
      observer.unobserve(e.target);
      play(e.target);
    }
  }

  function scan() {
    if (typeof window.IntersectionObserver !== "function" || !here || matches(CALM)) return;
    var figures = document.querySelectorAll("figure.vz-cast[data-vz-cast]");
    if (figures.length === 0) return;
    if (!observer) observer = new window.IntersectionObserver(seen, { rootMargin: "200px" });
    for (var i = 0; i < figures.length; i++) {
      var figure = figures[i];
      if (figure.getAttribute("data-vz-cast-url")) continue;
      figure.setAttribute("data-vz-cast-url", new URL(figure.getAttribute("data-vz-cast"), document.baseURI).href);
      observer.observe(figure);
    }
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", scan);
  else scan();
  // instant navigation: each page it loads; a figure already seen is skipped
  if (window.document$ && typeof window.document$.subscribe === "function") window.document$.subscribe(scan);
})();
