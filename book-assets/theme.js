/**
 * presentlib Documentation Theme Helper
 * Enhances mdBook with GitHub-style callouts, sidebar branding, and responsive wrappers.
 */
(function () {
  "use strict";

  var ICONS = {
    note: '<svg class="callout-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="12" y1="16" x2="12" y2="12"></line><line x1="12" y1="8" x2="12.01" y2="8"></line></svg>',
    tip: '<svg class="callout-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"></path></svg>',
    warning: '<svg class="callout-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"></path><line x1="12" y1="9" x2="12" y2="13"></line><line x1="12" y1="17" x2="12.01" y2="17"></line></svg>',
    caution: '<svg class="callout-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><line x1="15" y1="9" x2="9" y2="15"></line><line x1="9" y1="9" x2="15" y2="15"></line></svg>',
    important: '<svg class="callout-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"></circle><path d="M12 8v4"></path><path d="M12 16h.01"></path></svg>'
  };

  var LOGO_SVG = '<svg class="brand-logo" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="sb-grad" x1="2" y1="2" x2="30" y2="30" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#3B82F6"/><stop offset="100%" stop-color="#6366F1"/></linearGradient></defs><rect x="6" y="3" width="22" height="17" rx="3.5" fill="#334155" opacity="0.5"/><rect x="1" y="10" width="24" height="18" rx="4" fill="url(#sb-grad)" stroke="#FFFFFF" stroke-opacity="0.2" stroke-width="1"/><rect x="4" y="13" width="8" height="2" rx="1" fill="#FFFFFF" fill-opacity="0.9"/><rect x="4" y="17" width="13" height="2" rx="1" fill="#FFFFFF" fill-opacity="0.6"/><rect x="4" y="21" width="10" height="2" rx="1" fill="#FFFFFF" fill-opacity="0.6"/><path d="M19 24V20M21.5 24V16" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round"/></svg>';

  function initCallouts() {
    var blockquotes = document.querySelectorAll("blockquote");
    var tagRegex = /^\[!(NOTE|TIP|WARNING|CAUTION|IMPORTANT|DANGER)\]/i;

    blockquotes.forEach(function (bq) {
      var firstP = bq.querySelector("p");
      if (!firstP) return;

      var match = firstP.innerHTML.trim().match(tagRegex);
      if (match) {
        var rawType = match[1].toLowerCase();
        var type = rawType === "danger" ? "caution" : rawType;
        var iconHtml = ICONS[type] || ICONS.note;
        var title = type.charAt(0).toUpperCase() + type.slice(1);

        // Remove the [!TAG] prefix
        firstP.innerHTML = firstP.innerHTML.replace(tagRegex, "").trim();

        // Create callout structure
        var callout = document.createElement("div");
        callout.className = "callout callout-" + type;

        var iconWrapper = document.createElement("div");
        iconWrapper.innerHTML = iconHtml;

        var bodyWrapper = document.createElement("div");
        bodyWrapper.className = "callout-body";

        var titleEl = document.createElement("div");
        titleEl.className = "callout-title";
        titleEl.textContent = title;

        bodyWrapper.appendChild(titleEl);

        // Move remaining paragraphs / children to bodyWrapper
        while (bq.firstChild) {
          bodyWrapper.appendChild(bq.firstChild);
        }

        callout.appendChild(iconWrapper.firstChild);
        callout.appendChild(bodyWrapper);

        bq.parentNode.replaceChild(callout, bq);
      }
    });
  }

  function initSidebarBrand() {
    var sidebarScrollbox = document.querySelector(".sidebar .sidebar-scrollbox");
    if (!sidebarScrollbox || sidebarScrollbox.querySelector(".sidebar-header-brand")) {
      return;
    }

    var brandContainer = document.createElement("div");
    brandContainer.className = "sidebar-header-brand";

    var rootPath = typeof path_to_root === "string" ? path_to_root : "";
    var brandLink = document.createElement("a");
    brandLink.href = rootPath ? rootPath + "index.html" : "index.html";
    brandLink.style.display = "flex";
    brandLink.style.alignItems = "center";
    brandLink.style.gap = "10px";
    brandLink.style.textDecoration = "none";

    brandLink.innerHTML = LOGO_SVG + '<span class="brand-text">presentlib</span>';
    brandContainer.appendChild(brandLink);

    sidebarScrollbox.insertBefore(brandContainer, sidebarScrollbox.firstChild);
  }

  function initResponsiveTables() {
    var tables = document.querySelectorAll("main table");
    tables.forEach(function (table) {
      if (table.parentElement && !table.parentElement.classList.contains("table-wrapper") && !table.parentElement.classList.contains("table-responsive-wrapper")) {
        var wrapper = document.createElement("div");
        wrapper.className = "table-responsive-wrapper";
        table.parentNode.insertBefore(wrapper, table);
        wrapper.appendChild(table);
      }
    });
  }

  function initFavicon() {
    var rootPath = typeof path_to_root === "string" ? path_to_root : "";
    var faviconUrl = rootPath + "book-assets/favicon.svg";
    var existingFavicon = document.querySelector("link[rel*='icon']");
    if (existingFavicon) {
      existingFavicon.href = faviconUrl;
      existingFavicon.type = "image/svg+xml";
    } else {
      var link = document.createElement("link");
      link.rel = "icon";
      link.type = "image/svg+xml";
      link.href = faviconUrl;
      document.head.appendChild(link);
    }
  }

  function initTheme() {
    initFavicon();
    initCallouts();
    initSidebarBrand();
    initResponsiveTables();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", initTheme);
  } else {
    initTheme();
  }
})();
