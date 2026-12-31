// Adds a version drop-down to the Shibuya header.
//
// The published site is laid out as
//   <site>/versions.json
//   <site>/<version>/<page>.html
// so the selector reads ../versions.json relative to the current docs root.
// When the file is missing (local build, a copy opened from disk) the
// selector does nothing. The markup reuses Shibuya's own "nav-versions" classes.
(function () {
    "use strict";

    var script = document.currentScript;
    if (!script || !script.src) {
        return;
    }
    // This file lives in <docs root>/_static/.
    var bookRoot = new URL("../", script.src);
    var manifestUrl = new URL("../versions.json", bookRoot);
    var current = bookRoot.pathname.replace(/\/+$/, "").split("/").pop();
    // Path of this page inside the docs, for example "extending.html".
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
        var head = document.querySelector(".sy-head-extra");
        if (!head || !manifest.versions || manifest.versions.length < 2) {
            return;
        }
        // "playground" is not a documentation version: it is a separate key,
        // present only once a playground has been published.
        var playground = typeof manifest.playground === "string" && manifest.playground
            ? new URL("../" + manifest.playground, bookRoot).href
            : null;
        var wrapper = document.createElement("div");
        wrapper.className = "nav-versions";

        var button = document.createElement("button");
        button.type = "button";
        button.setAttribute("aria-label", "Documentation version");
        button.textContent = current;
        wrapper.appendChild(button);

        var choices = document.createElement("div");
        choices.className = "nav-versions-choices";
        var list = document.createElement("ul");
        manifest.versions.forEach(function (version) {
            var item = document.createElement("li");
            var link = document.createElement("a");
            link.href = versionUrl(version, "");
            link.textContent =
                version + (version === manifest.latest ? " (latest)" : "");
            link.addEventListener("click", function (event) {
                event.preventDefault();
                go(version);
            });
            item.appendChild(link);
            list.appendChild(item);
        });
        if (playground) {
            var extra = document.createElement("li");
            var pg = document.createElement("a");
            pg.href = playground;
            pg.textContent = "Playground (experimental)";
            extra.appendChild(pg);
            list.appendChild(extra);
        }
        choices.appendChild(list);
        wrapper.appendChild(choices);

        head.appendChild(wrapper);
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
