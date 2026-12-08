// Seletor de idioma na barra do livro. Cada idioma é publicado numa pasta
// própria (pt/, en/, fr/, es/); trocar de idioma abre a mesma página na outra pasta.
(function () {
    "use strict";

    var LANGUAGES = [
        { code: "pt", name: "Português" },
        { code: "en", name: "English" },
        { code: "fr", name: "Français" },
        { code: "es", name: "Español" }
    ];

    function codes() {
        return LANGUAGES.map(function (language) { return language.code; });
    }

    // Posição, no caminho da página, da pasta do idioma atual.
    function languageIndex(parts) {
        var known = codes();
        for (var i = parts.length - 2; i >= 0; i--) {
            if (known.indexOf(parts[i]) !== -1) { return i; }
        }
        return -1;
    }

    function install() {
        var bar = document.querySelector(".right-buttons");
        if (!bar || document.getElementById("lang-picker")) { return; }

        var parts = window.location.pathname.split("/");
        var index = languageIndex(parts);
        if (index === -1) { return; }  // livro construído sem as pastas de idioma

        var select = document.createElement("select");
        select.id = "lang-picker";
        select.setAttribute("aria-label", "Idioma / Language");
        LANGUAGES.forEach(function (language) {
            var option = document.createElement("option");
            option.value = language.code;
            option.textContent = language.name;
            option.selected = language.code === parts[index];
            select.appendChild(option);
        });

        select.addEventListener("change", function () {
            try { localStorage.setItem("grizzly-lang", select.value); } catch (e) { /* sem armazenamento */ }
            var target = parts.slice();
            target[index] = select.value;
            // A âncora não é mantida: os títulos mudam de um idioma para outro.
            window.location.href = target.join("/") + window.location.search;
        });

        bar.insertBefore(select, bar.firstChild);
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", install);
    } else {
        install();
    }
})();
