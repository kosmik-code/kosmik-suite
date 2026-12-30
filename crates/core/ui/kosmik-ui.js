// Kosmik UI: the look, and what every page of the suite does when it is shown inside its window.
// Load it as a plain <script> in <head> (not a module) so the look is set before the first paint.
(function () {
  var KEY = "kosmik.look";
  var LOOKS = ["studio", "daylight", "pixel"];

  function stored() {
    try {
      return localStorage.getItem(KEY);
    } catch (e) {
      return null; // storage blocked: default look
    }
  }
  function apply(name) {
    document.documentElement.setAttribute("data-ui", LOOKS.indexOf(name) >= 0 ? name : LOOKS[0]);
  }
  function setLook(name) {
    apply(name);
    try {
      localStorage.setItem(KEY, name);
    } catch (e) {
      // not remembered, still applied
    }
    document.dispatchEvent(new CustomEvent("kosmik:look", { detail: name }));
  }

  // ?look=pixel in the address picks a look directly (handy for screenshots and bookmarks).
  var asked = new URLSearchParams(location.search).get("look");
  if (LOOKS.indexOf(asked) >= 0) setLook(asked);
  else apply(stored());

  // Inside the suite's window: the window has the brand, the look and the language, so the page leaves
  // them out and does what the window says.
  var embedded = window.parent !== window;
  if (embedded) {
    document.documentElement.setAttribute("data-embed", "");
    window.addEventListener("message", function (e) {
      if (e.source !== window.parent || !e.data || e.data.type !== "kosmik:set") return;
      if (LOOKS.indexOf(e.data.look) >= 0) setLook(e.data.look);
      var lang = document.querySelector('.k-menu [data-lang="' + (e.data.lang === "es" ? "es" : "en") + '"]');
      if (lang && !lang.classList.contains("active")) lang.click();
    });
  }
  /** Tells the window something, e.g. { type: "kosmik:dirty", dirty: true }. */
  function tell(message) {
    if (embedded) window.parent.postMessage(message, "*");
  }
  /** Opens the suite's own settings: hotkeys and the OBS connection live there, once for every part. */
  function settings() {
    if (embedded) tell({ type: "kosmik:go", to: "settings" });
    else location.href = "http://127.0.0.1:7428/#settings";
  }

  /** Asks yes or no; resolves to true or false. `confirm()` can't be used: browsers answer "no" to it by
      themselves in a page shown inside another one. */
  function ask(question) {
    return new Promise(function (done) {
      var es = document.documentElement.lang === "es";
      var box = document.createElement("dialog");
      box.className = "dialog k-ask";
      var text = document.createElement("p");
      text.id = "k-ask-text";
      text.textContent = question;
      box.setAttribute("aria-labelledby", text.id);
      var row = document.createElement("div");
      [[es ? "Cancelar" : "Cancel", ""], [es ? "Continuar" : "Continue", "yes"]].forEach(function (b) {
        var button = document.createElement("button");
        button.type = "button";
        button.textContent = b[0];
        if (b[1]) button.className = "primary";
        button.autofocus = !!b[1];
        button.addEventListener("click", function () { box.close(b[1]); });
        row.appendChild(button);
      });
      box.appendChild(text);
      box.appendChild(row);
      box.addEventListener("close", function () {
        box.remove();
        done(box.returnValue === "yes");
      });
      document.body.appendChild(box);
      box.showModal();
    });
  }

  /**
   * Fill a container with the three look buttons.
   * labels: { studio: "Studio", daylight: "Daylight", pixel: "Pixel" }
   */
  function mountLooks(container, labels) {
    container.textContent = "";
    container.classList.add("k-looks");
    LOOKS.forEach(function (name) {
      var b = document.createElement("button");
      b.type = "button";
      b.className = "k-look";
      b.setAttribute("aria-pressed", String(document.documentElement.getAttribute("data-ui") === name));
      var sw = document.createElement("span");
      sw.className = "k-swatch sw-" + name;
      sw.setAttribute("aria-hidden", "true");
      b.appendChild(sw);
      b.appendChild(document.createTextNode(labels[name] || name));
      b.addEventListener("click", function () {
        setLook(name);
        container.querySelectorAll(".k-look").forEach(function (x) {
          x.setAttribute("aria-pressed", String(x === b));
        });
      });
      container.appendChild(b);
    });
  }

  // Menus (<details class="k-menu">) close on outside click and on Escape.
  document.addEventListener("click", function (e) {
    document.querySelectorAll("details.k-menu[open]").forEach(function (m) {
      if (!m.contains(e.target)) m.open = false;
    });
  });
  document.addEventListener("keydown", function (e) {
    if (e.key !== "Escape") return;
    document.querySelectorAll("details.k-menu[open]").forEach(function (m) {
      m.open = false;
      m.querySelector("summary").focus();
    });
  });

  window.KosmikUI = { looks: LOOKS, setLook: setLook, mountLooks: mountLooks, embedded: embedded, tell: tell, settings: settings, ask: ask };
})();
