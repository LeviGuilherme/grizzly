// The glossary in the alphabetical order of the language of the page. The
// rows of its tables are written in the order of the Portuguese words, which
// is not the order of their translations. Without scripts the rows stay as
// written.
(function () {
    "use strict";

    var lang = document.documentElement.lang || "pt";
    var tables = document.querySelectorAll(".glossary table");
    for (var i = 0; i < tables.length; i++) {
        var body = tables[i].tBodies[0];
        if (!body) {
            continue;
        }
        var rows = Array.prototype.slice.call(body.rows);
        rows.sort(function (a, b) {
            var first = a.cells[0].textContent.trim();
            var second = b.cells[0].textContent.trim();
            return first.localeCompare(second, lang, { sensitivity: "base" });
        });
        for (var j = 0; j < rows.length; j++) {
            body.appendChild(rows[j]);
        }
    }
})();
