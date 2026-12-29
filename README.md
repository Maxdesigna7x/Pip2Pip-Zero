# Pip2Pip Zero

Reproductor flotante para YouTube en Chrome de escritorio. Una extensión controla el vídeo original y una aplicación en Rust dibuja la imagen, los subtítulos y los controles en una ventana sin marco.

## Instalar en Arch Linux x86-64

1. Descarga y extrae el [paquete para Linux](https://github.com/Maxdesigna7x/Pip2Pip-Zero/releases/latest). Conserva la carpeta extraída. También puedes clonar el repositorio para compilar desde el código fuente.
2. Abre una terminal en la carpeta que contiene `instalar.sh` y ejecuta `./instalar.sh` como usuario normal.
3. Abre `chrome://extensions/`, activa **Modo de desarrollador**, elige **Cargar extensión sin empaquetar** y selecciona la carpeta `extension`. Fija **Pip2Pip Zero** con la chincheta.
4. Reproduce un vídeo de YouTube y pulsa el icono. Mantén abierta la pestaña. Vuelve a pulsar el icono en ella para cerrar.

La versión anterior y Zero tienen identificadores distintos. Puedes desactivar la anterior para distinguir los iconos. Para quitar Zero, cierra el reproductor, ejecuta `./desinstalar.sh` y elimina Pip2Pip Zero en Chrome.

### Requisitos

Se necesita Chrome de escritorio, Python 3 para el instalador, un servidor X11 o XWayland con profundidad de 24 bits y las bibliotecas de ejecución. En Arch, si faltan paquetes, instala los necesarios con el gestor de paquetes.

```sh
sudo pacman -S --needed libx11 libjpeg-turbo libyuv ttf-liberation
```

En GNOME sobre Wayland se necesita además `xorg-xwayland`. Para compilar desde el repositorio se requieren Rust estable, Cargo, un enlazador y pkg-config. El instalador compila automáticamente si encuentra Cargo.toml.

El binario se copia en `~/.local/share/pip2pip-zero/`. Chrome lee el registro de Native Messaging en `~/.config/google-chrome/NativeMessagingHosts/com.pip2pip.zero.json`. El ID de la extensión es `ipdhphmbljeedemfongpjbaknkiajcjf`. Las aplicaciones empaquetadas en contenedores pueden requerir una integración distinta.

## Controles

| Gesto o tecla | Acción |
|---|---|
| Arrastrar la imagen | Mover la ventana |
| Arrastrar un borde o esquina | Redimensionar conservando la proporción |
| Clic en la imagen, K o espacio | Reproducir o pausar |
| Rueda, ↑ o ↓ | Cambiar el volumen |
| M | Silenciar o recuperar el sonido |
| ← o → | Retroceder o avanzar cinco segundos |
| C o CC | Alternar subtítulos de YouTube |
| Engranaje | Seleccionar calidad. Usa la rueda para recorrer listas largas |
| R | Recuperar las proporciones |
| Esc | Cerrar el menú o la ventana |

## Motor y límites

El proceso de escritorio usa Rust, un búfer de píxeles propio, caché de glifos con ab_glyph y un bucle que espera eventos del ratón, teclado y canal de Chrome. Usa TurboJPEG para decodificar, libyuv para escalar y Xlib para presentar la imagen. La ventana solicita prioridad mediante `_NET_WM_STATE_ABOVE`. El gestor de ventanas decide la prioridad efectiva. En GNOME se usa XWayland para mantener esa función sin instalar complementos de GNOME Shell.

Chrome mantiene el audio y la reproducción. El botón concede acceso a la pestaña activa. El vídeo se captura como JPEG local y se transmite por Native Messaging junto con los controles y subtítulos. Se mantiene un solo fotograma en tránsito. La aplicación no abre puertos ni guarda el vídeo en disco.

El límite de captura es 960 × 720, equivalente a 960 × 540 en 16:9. El selector cambia la fuente en YouTube. Los contenidos protegidos pueden impedir la captura. La disponibilidad de subtítulos y calidad depende de la interfaz de YouTube. Elige el idioma en la pestaña. El motor usa una sola fuente y puede omitir caracteres de algunos alfabetos.

## Desarrollo y mediciones

```sh
cargo test --locked
cargo build --release --locked
```

Consulta la [comparación con la versión GTK y WebKit](BENCHMARKS.md) para ver las mediciones y cómo repetirlas.
