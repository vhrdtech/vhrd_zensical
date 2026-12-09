// vz: clears the search highlight (vz-search-clear.css), written by `vz` (do not edit). The theme's `search.highlight`
// marks a result's words on the page it opens and leaves `?h=` in the URL, with no way to clear either. Esc, or the
// small "clear highlight" button, removes the marks and drops `?h=` in one step (history.replaceState), so a reload or
// a copied link afterwards is clean. The marks arrive asynchronously (the highlighter fetches the search index through
// a worker first), so a MutationObserver waits for them instead of checking once.
(function () {
  var MARKS = "mark[data-md-highlight]";

  function setup() {
    if (!new URL(window.location.href).searchParams.has("h")) {
      return;
    }
    var button = null;
    var onKeydown = null;

    function clear() {
      var marks = document.querySelectorAll(MARKS);
      for (var i = 0; i < marks.length; i++) {
        marks[i].replaceWith(document.createTextNode(marks[i].textContent));
      }
      var url = new URL(window.location.href);
      url.searchParams.delete("h");
      history.replaceState(history.state, "", url);
      document.removeEventListener("keydown", onKeydown);
      button.remove();
      button = null;
    }

    function show() {
      if (button) {
        return;
      }
      onKeydown = function (event) {
        if (event.key === "Escape") {
          clear();
        }
      };
      document.addEventListener("keydown", onKeydown);
      button = document.createElement("button");
      button.type = "button";
      button.className = "vz-search-clear";
      button.textContent = "✕ clear highlight";
      button.addEventListener("click", clear);
      var content = document.querySelector(".md-content__inner");
      if (content) {
        content.prepend(button);
      }
    }

    if (document.querySelector(MARKS)) {
      show();
      return;
    }
    var observer = new MutationObserver(function () {
      if (document.querySelector(MARKS)) {
        observer.disconnect();
        show();
      }
    });
    observer.observe(document.body, { childList: true, subtree: true });
  }

  if (window.document$ && typeof window.document$.subscribe === "function") {
    window.document$.subscribe(setup);
  } else {
    setup();
  }
})();
