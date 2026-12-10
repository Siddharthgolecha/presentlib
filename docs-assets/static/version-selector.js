// Adds a version drop-down to the mdBook menu bar.
//
// The published site is laid out as
//   <site>/versions.json
//   <site>/<version>/<page>.html
// so the selector reads ../versions.json relative to the current book root.
// When the file is missing (local `mdbook serve`, a copy opened from disk) the
// selector does nothing.
(function () {
    "use strict";

    var root = typeof path_to_root === "string" ? path_to_root : "";
    var bookRoot = new URL(root || "./", window.location.href);
    var manifestUrl = new URL("../versions.json", bookRoot);
    var current = bookRoot.pathname.replace(/\/+$/, "").split("/").pop();
    // Path of this page inside the book, for example "extending.html".
    var page = window.location.pathname.slice(bookRoot.pathname.length);

    function versionUrl(version, pagePath) {
        return new URL("../" + version + "/" + pagePath, bookRoot).href;
    }

    function go(version) {
        var target = versionUrl(version, page);
        fetch(target, { method: "HEAD" })
            .then(function (response) {
                window.location.href = response.ok ? target : versionUrl(version, "");
            })
            .catch(function () {
                window.location.href = versionUrl(version, "");
            });
    }

    function render(manifest) {
        var buttons = document.querySelector("#mdbook-menu-bar .right-buttons");
        if (!buttons || !manifest.versions || manifest.versions.length < 2) {
            return;
        }
        var select = document.createElement("select");
        select.id = "version-selector";
        select.title = "Documentation version";
        select.setAttribute("aria-label", "Documentation version");
        manifest.versions.forEach(function (version) {
            var option = document.createElement("option");
            option.value = version;
            option.textContent =
                version + (version === manifest.latest ? " (latest)" : "");
            option.selected = version === current;
            select.appendChild(option);
        });
        select.addEventListener("change", function () {
            go(select.value);
        });
        buttons.insertBefore(select, buttons.firstChild);
    }

    fetch(manifestUrl.href)
        .then(function (response) {
            return response.ok ? response.json() : null;
        })
        .then(function (manifest) {
            if (manifest) {
                render(manifest);
            }
        })
        .catch(function () {});
})();
