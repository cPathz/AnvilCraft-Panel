// Arma las notas de un Release desde CHANGELOG.md (lo usa .github/workflows/release.yml).
//
// Uso: node scripts/release-notes.mjs [versión]   (sin versión: la de package.json)
//
// - Resumen para la app: el texto entre "## <versión> — fecha" y el primer
//   "### ". Va dentro de [APP_NOTES]...[/APP_NOTES] (lo que muestra el aviso de
//   actualización, GlobalUpdateBanner.svelte) y en un comentario HTML para que
//   en la página del Release no se vean las marcas.
// - Debajo, la sección completa del CHANGELOG y cómo descargar.
// - Si la versión no tiene sección, un texto genérico (nunca falla el build).
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const DOWNLOADS =
    "**Descargas:** Windows: el instalador `.exe`. Linux: el `.AppImage` (darle permiso de ejecución) o el `.deb`.";
const GENERIC =
    "Cambios: ver CHANGELOG.md. Windows: el instalador .exe. Linux: el .AppImage (darle permiso de ejecución) o el .deb.";

/** Sección de `version`: { intro, body } o null. */
export function sectionFor(changelog, version) {
    const lines = changelog.replace(/\r\n/g, "\n").split("\n");
    // "## 0.2.3 — fecha", "## 0.2.3", "## [0.2.3] ..." o "## v0.2.3 ..."
    const isHead = (l) => {
        if (!l.startsWith("## ")) return false;
        const word = l.slice(3).trim().split(" ")[0].replace(/^\[/, "").replace(/\]$/, "").replace(/^v/, "");
        return word === version;
    };
    const start = lines.findIndex(isHead);
    if (start < 0) return null;
    let end = lines.findIndex((l, i) => i > start && /^## /.test(l));
    if (end < 0) end = lines.length;
    const rest = lines.slice(start + 1, end);
    const firstSub = rest.findIndex((l) => /^### /.test(l));
    const intro = (firstSub < 0 ? rest : rest.slice(0, firstSub)).join("\n").trim();
    return { intro, body: rest.join("\n").trim() };
}

export function buildNotes(changelog, version) {
    const s = sectionFor(changelog, version);
    if (!s || !s.body) return GENERIC;
    const summary = s.intro || "Ver los cambios en la página del Release.";
    return [
        "<!--",
        "[APP_NOTES]",
        `Novedades de la ${version}:`,
        summary,
        "[/APP_NOTES]",
        "-->",
        "",
        s.body,
        "",
        DOWNLOADS,
    ].join("\n");
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
    const root = new URL("..", import.meta.url);
    let version = process.argv[2] ?? "";
    version = version.replace(/^v/, "");
    if (!/^\d+\.\d+\.\d+/.test(version)) {
        version = JSON.parse(readFileSync(new URL("package.json", root), "utf8")).version;
    }
    const changelog = readFileSync(new URL("CHANGELOG.md", root), "utf8");
    process.stdout.write(buildNotes(changelog, version) + "\n");
}
