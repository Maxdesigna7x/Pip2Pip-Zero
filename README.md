# Pip2Pip Zero

Reproductor flotante para YouTube en Chrome de escritorio. Una extensión controla el vídeo original y una aplicación en Rust dibuja la imagen, los subtítulos y los controles en una ventana sin marco.

## Instalar en Arch Linux x86-64

1. Descarga y extrae el [paquete para Linux](https://github.com/Maxdesigna7x/Pip2Pip-Zero/releases/latest). Conserva la carpeta extraída. También puedes clonar el repositorio para compilar desde el código fuente.
2. Abre una terminal en la carpeta que contiene `instalar.sh` y ejecuta `./instalar.sh` como usuario normal.
3. Abre `chrome://extensions/`, activa **Modo de desarrollador**, elige **Cargar extensión sin empaquetar** y selecciona la carpeta `extension`. Fija **Pip2Pip Zero** con la chincheta.
4. Reproduce un vídeo de YouTube y pulsa el icono. Mantén abierta la pestaña. Vuelve a pulsar el icono en ella para cerrar.

La edición GTK y Zero tienen identificadores distintos. Puedes desactivar la anterior para distinguir los iconos. Para quitar Zero, cierra el reproductor, ejecuta `./desinstalar.sh` y elimina Pip2Pip Zero en Chrome.

### Requisitos

Se necesita Chrome de escritorio, Python 3 para el instalador, un servidor X11 o XWayland con profundidad de 24 bits y las bibliotecas de ejecución. En Arch, si faltan paquetes, instala los necesarios con el gestor de paquetes.

```sh
sudo pacman -S --needed libx11 libxext libjpeg-turbo libyuv ttf-liberation
```

En GNOME sobre Wayland se necesita además `xorg-xwayland`. Para compilar desde el repositorio se requieren Rust estable, Cargo, un enlazador y pkg-config. El instalador compila automáticamente si encuentra Cargo.toml.

El binario se copia en `~/.local/share/pip2pip-zero/`. Chrome lee el registro de Native Messaging en `~/.config/google-chrome/NativeMessagingHosts/com.pip2pip.zero.json`. El ID de la extensión es `ipdhphmbljeedemfongpjbaknkiajcjf`. Las aplicaciones empaquetadas en contenedores pueden requerir una integración distinta.

## Controles

Los controles aparecen al mover el puntero. Al salir de la ventana o tras un segundo de inactividad se ocultan incluso con el vídeo en pausa. Los subtítulos permanecen visibles. Al arrastrar un control se mantiene visible hasta soltarlo.

| Gesto o tecla | Acción |
|---|---|
| Botón junto a la X | Volver a la pestaña de origen y cerrar el visor |
| X | Cerrar el visor sin cambiar de pestaña |
| Arrastrar la imagen | Mover la ventana |
| Arrastrar un borde o esquina | Redimensionar conservando la proporción |
| Clic en la imagen, K o espacio | Reproducir o pausar |
| Rueda, ↑ o ↓ | Cambiar el volumen |
| M | Silenciar o recuperar el sonido |
| ← o → | Retroceder o avanzar cinco segundos |
| C o CC | Alternar subtítulos de YouTube |
| Engranaje | Seleccionar calidad. Usa la rueda para recorrer listas largas |
| I | Consultar el motor activo y, en modo GPU, el nombre del dispositivo |
| G | Cambiar entre CPU y GPU para esta sesión |
| R | Recuperar las proporciones |
| Esc | Cerrar el menú o la ventana |

## Aceleración gráfica opcional

En modo automático Pip2Pip empieza en CPU. Al alcanzar una superficie de 1280 × 720 píxeles o equivalente intenta usar la GPU que ofrece el servidor X11 o XWayland mediante OpenGL 3.0 y GLX con doble búfer. Al reducir la ventana por debajo de 960 × 540 píxeles o equivalente, vuelve a la CPU. Los dos umbrales evitan cambios repetidos mientras se ajusta la ventana. Es compatible en principio con controladores de NVIDIA, AMD e Intel que ofrezcan esas funciones. Se probó con una RTX 3060. La aplicación carga libGL de forma dinámica y sigue por CPU si no puede abrir un contexto compatible o detecta un renderizador por software conocido.

Chrome sigue decodificando y capturando el vídeo. En la aplicación, la GPU convierte los planos YUV a RGB, escala la imagen y compone los controles y subtítulos. Las texturas se reutilizan y el panel solo se actualiza cuando cambia. El transporte sigue copiando los fotogramas entre procesos.

Pulsa **I** en la ventana flotante para identificar el motor. Usa **G** para comparar ambos en caliente. Al pulsar G se fija la selección manual hasta cerrar la ventana. Si tu equipo prefiere la ruta por CPU, puedes dejarla seleccionada para futuros arranques.

```sh
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/pip2pip-zero"
echo cpu > "${XDG_CONFIG_HOME:-$HOME/.config}/pip2pip-zero/renderer"
```

Sustituye `cpu` por `auto` para recuperar la selección automática o por `gpu` para intentar acelerar desde el inicio incluso en ventanas pequeñas. La variable de entorno `PIP2PIP_RENDERER` del proceso de Chrome tiene prioridad sobre el archivo. No se requiere CUDA ni acceso a sensores eléctricos para utilizar la app. El paquete compilado sigue dirigido a Arch Linux x86-64. En otras distribuciones Linux con X11 o XWayland conviene compilar localmente e instalar las bibliotecas equivalentes.

Consulta [las mediciones de potencia y rendimiento](ENERGIA.md) antes de elegir el motor por consumo.

## Motor y límites

El proceso de escritorio usa Rust, un búfer de píxeles propio, caché de glifos con ab_glyph y un bucle que espera eventos del ratón, teclado y canal de Chrome. La ruta por CPU usa libyuv para convertir y escalar y Xlib para presentar la imagen. TurboJPEG decodifica los fotogramas de respaldo. La ventana solicita prioridad mediante `_NET_WM_STATE_ABOVE`. El gestor de ventanas decide la prioridad efectiva. En GNOME se usa XWayland para mantener esa función sin instalar complementos de GNOME Shell.

## Vídeo a 1080p y 60 fps

Chrome conserva la reproducción y el audio. La extensión usa la pista de captura del vídeo. Los controles, el estado y los subtítulos viajan por Native Messaging. Para los fotogramas NV12 e I420, Rust abre un puerto temporal en 127.0.0.1. Una página interna de la extensión se conecta por WebSocket con una clave de sesión de un solo uso. El programa deja de escuchar al aceptar la conexión. No se guardan fotogramas en disco.

Desde 0.7.0 Rust lee los fragmentos directamente en memoria reutilizable. Consulta el [estudio de copias y energía](ZERO-COPY.md). Para usar el lector anterior, inicia Chrome con la variable de entorno `PIP2PIP_RECEIVER=standard` tras cerrar sus procesos. Los dos lectores admiten GPU y CPU.

Elige 1080p60 en el engranaje si YouTube ofrece esa calidad. Agranda la ventana para aprovechar toda la resolución. La extensión reduce a la mitad cada dimensión si la imagen es al menos el doble de grande que la ventana en ambos ejes. Así, una fuente de 1920 × 1080 se transmite a 960 × 540 en una ventana de 640 × 360. El canal admite como máximo 1920 × 1080. Cuando la captura o el canal binario son incompatibles, se intenta la ruta JPEG de la versión anterior.

El reproductor mantiene como máximo dos fotogramas binarios pendientes y deja de enviarlos cuando X11 notifica que la ventana no está mapeada. En modo CPU y en sistemas con MIT-SHM la imagen se comparte con el servidor X. La flecha del sistema sigue visible al ocultarse los controles.

La cadencia depende de la fuente, Chrome y la carga del equipo. Los contenidos protegidos pueden impedir la captura. La disponibilidad de subtítulos y calidad depende de la interfaz de YouTube. Elige el idioma en la pestaña. El motor usa una sola fuente y puede omitir caracteres de algunos alfabetos.

### Actualizar desde una versión anterior

Cierra la ventana flotante, vuelve a ejecutar `./instalar.sh` y recarga Pip2Pip Zero desde `chrome://extensions/`. Si Chrome apuntaba a una carpeta distinta, carga la nueva carpeta `extension`. Recarga la pestaña de YouTube para sustituir el código de captura.

## Modo experimental de PipeWire

Consulta [instalación, requisitos, límites y mediciones](PIPEWIRE.md). El modo habitual sigue disponible en equipos sin PipeWire o DMA-BUF.

## Desarrollo y mediciones

```sh
cargo test --locked
node bench/test-planes.cjs
cargo build --release --locked
```

Consulta las [pruebas de 1080p60](TRANSMISION.md) y la [comparación con la versión GTK y WebKit](BENCHMARKS.md) para ver las mediciones y cómo repetirlas.
