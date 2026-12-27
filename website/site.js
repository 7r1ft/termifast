(function () {
  var saved = localStorage.getItem("termifast-theme");
  var prefersDark = window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches;
  var initial = saved || (prefersDark ? "dark" : "light");
  document.documentElement.setAttribute("data-theme", initial);

  function updateThemeButton(btn, theme) {
    if (!btn) return;
    btn.textContent = theme === "dark" ? "Light" : "Dark";
    btn.setAttribute("aria-label", theme === "dark" ? "Switch to light theme" : "Switch to dark theme");
    btn.setAttribute("aria-pressed", theme === "dark" ? "true" : "false");
  }

  document.addEventListener("DOMContentLoaded", function () {
    var themeBtn = document.getElementById("theme-toggle");
    var current = document.documentElement.getAttribute("data-theme") || "light";
    updateThemeButton(themeBtn, current);

    if (themeBtn) {
      themeBtn.addEventListener("click", function () {
        var now = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
        document.documentElement.setAttribute("data-theme", now);
        localStorage.setItem("termifast-theme", now);
        updateThemeButton(themeBtn, now);
      });
    }

    var menuBtn = document.getElementById("menu-toggle");
    var drawer = document.getElementById("mobile-drawer");
    if (menuBtn && drawer) {
      function closeDrawer(restoreFocus) {
        drawer.classList.remove("open");
        menuBtn.setAttribute("aria-expanded", "false");
        if (restoreFocus) menuBtn.focus();
      }
      menuBtn.addEventListener("click", function () {
        var open = drawer.classList.toggle("open");
        menuBtn.setAttribute("aria-expanded", open ? "true" : "false");
      });
      document.addEventListener("keydown", function (e) {
        if (e.key === "Escape" && drawer.classList.contains("open")) {
          closeDrawer(true);
        }
      });
    }
  });
})();
