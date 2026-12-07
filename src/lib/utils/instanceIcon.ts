// Íconos de instancia: siempre imágenes locales de la app.
// No se pide nada a internet (antes se usaba ui-avatars.com, que además
// recibía el nombre de la instancia y sin conexión salía roto).

/** Ícono de respaldo, incluido en la app (static/Transparent-Images/). */
export const DEFAULT_INSTANCE_ICON = "/Transparent-Images/grass_block.png";

/** El ícono de la instancia, o el de respaldo si no tiene. */
export function instanceIcon(icon: string | null | undefined): string {
    return icon || DEFAULT_INSTANCE_ICON;
}

/**
 * Para `onerror` de un `<img>`: si la imagen no carga (ruta rota, nombre
 * inválido), muestra el ícono de respaldo. No reintenta si el respaldo
 * también falla, para no entrar en un bucle.
 */
export function useDefaultIconOnError(event: Event): void {
    const img = event.currentTarget as HTMLImageElement;
    if (!img.src.endsWith(DEFAULT_INSTANCE_ICON)) {
        img.src = DEFAULT_INSTANCE_ICON;
    }
}
