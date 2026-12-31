# Pip2Pip Zero

Abre el vídeo de YouTube en una ventana flotante sin marco, muévela desde cualquier punto de la imagen y cambia el tamaño sin deformarla. Puedes ajustar el volumen, buscar una posición, ver los subtítulos y elegir la calidad desde el visor.

![Ventana flotante de Pip2Pip Zero con controles de reproducción y subtítulos](capturas/reproductor.png)

**[Descargar para Linux x86-64](https://github.com/Maxdesigna7x/Pip2Pip-Zero/releases/latest)** · [Controles](#controles) · [Cómo funciona](#cómo-funciona) · [Solución de problemas](#solución-de-problemas)

El botón de Chrome abre el visor directamente. **El modo predeterminado no pide compartir pantalla.** PipeWire es un experimento opcional que se activa por separado.

## Instalación

Se necesitan las dos partes del proyecto, la extensión de Chrome y el visor de escritorio en Rust. Elige una de las dos opciones de instalación y después carga la extensión.

### Requisitos

- Google Chrome de escritorio 116 o posterior en Linux, Python 3, Bash y una sesión X11 o XWayland con profundidad de 24 bits.
- El paquete se compila para Arch Linux x86-64. En otras distribuciones conviene compilar desde el código fuente con las bibliotecas equivalentes. No hay binarios para Windows ni macOS.
- En Arch, instala las dependencias que te falten. En Wayland añade `xorg-xwayland` si no lo tienes.

```sh
sudo pacman -S --needed python libx11 libxext libjpeg-turbo libyuv ttf-liberation
```

### Opción A · Paquete compilado

Descarga el archivo `Pip2Pip-Zero-0.8.1-linux-x86_64.tar.gz` de la [versión 0.8.1](https://github.com/Maxdesigna7x/Pip2Pip-Zero/releases/tag/v0.8.1). Desde la carpeta de descarga ejecuta los siguientes comandos como usuario normal, sin sudo.

```sh
tar -xzf Pip2Pip-Zero-0.8.1-linux-x86_64.tar.gz
cd Pip2Pip-Zero
./instalar.sh
```

Conserva la carpeta extraída. Chrome leerá los archivos de la extensión desde esa ubicación.

### Opción B · Compilar desde el repositorio

Necesitas Git, Rust estable reciente, Cargo, un enlazador y pkg-config. El instalador detecta `Cargo.toml`, ejecuta `cargo build --release --locked` e instala el resultado.

```sh
git clone https://github.com/Maxdesigna7x/Pip2Pip-Zero.git
cd Pip2Pip-Zero
./instalar.sh
```

### Cargar la extensión y reproducir

1. Abre `chrome://extensions/` y activa **Modo de desarrollador**.
2. Pulsa **Cargar descomprimida** y selecciona la carpeta `extension` cuya ruta imprime el instalador. Debe contener `manifest.json`.
3. Comprueba que aparezca **Pip2Pip Zero**. Si aún tienes la antigua **Pip2Pip** o la edición GTK, desactívala para evitar confundir los iconos. Fija Zero con la chincheta.
4. Reproduce un vídeo de YouTube y pulsa el icono de Zero. Chrome inicia el visor automáticamente. Mantén la pestaña abierta para que continúen la reproducción y el audio. Puedes cambiar de pestaña en el modo normal.

## Cómo funciona

1. Al pulsar el icono, [el servicio de la extensión](extension/background.js) conecta con el visor e inyecta [el script de reproducción](extension/desktop.js) en la pestaña elegida.
2. Chrome decodifica el vídeo y reproduce el audio. La extensión lee el estado de YouTube, incluidos los subtítulos, y procesa las órdenes del visor. Native Messaging transporta esos mensajes y la dirección temporal del canal de vídeo.
3. En el modo normal, [el puente de la extensión](extension/bridge.js) envía los fotogramas al [receptor local](src/link.rs) por WebSocket. El visor compone la imagen y [los controles](src/ui.rs) mediante CPU u OpenGL. Los detalles de resolución y transporte se explican más abajo.
4. Al cerrar el visor se desconecta la sesión. El botón junto a la X también activa la pestaña de origen y enfoca su ventana, aunque hayas movido la pestaña a otra ventana.

La extensión solicita `activeTab` y `scripting` para actuar en la pestaña seleccionada y `nativeMessaging` para comunicarse con el visor. No necesita un servidor externo para transportar los fotogramas.

### Archivos que instala

| Ruta por defecto | Función |
|---|---|
| `~/.local/share/pip2pip-zero/pip2pip-zero` | Ejecutable que inicia Chrome |
| `~/.config/google-chrome/NativeMessagingHosts/com.pip2pip.zero.json` | Registro de Native Messaging con la ruta del visor y el ID autorizado |
| `~/.config/pip2pip-zero/renderer` | Preferencia opcional del motor. Si no existe se usa `auto` |
| `extension/` en la carpeta que cargaste | Código e iconos que Chrome utiliza directamente |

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

## Actualizar

Cierra la ventana flotante, vuelve a ejecutar `./instalar.sh` y recarga Pip2Pip Zero desde `chrome://extensions/`. Si Chrome apuntaba a una carpeta distinta, carga la nueva carpeta `extension`. Recarga la pestaña de YouTube para sustituir el código de captura.

Si instalaste desde Git y no tienes cambios locales, puedes actualizar desde la raíz del repositorio.

```sh
git pull --ff-only
./instalar.sh
```

## Solución de problemas

| Síntoma | Qué comprobar |
|---|---|
| Sigue apareciendo la versión anterior | **Actualizar** en Chrome conserva la carpeta que ya estaba cargada. Si cambiaste de carpeta, pulsa **Cargar descomprimida** y selecciona la nueva `extension/`. |
| No se abre el visor o aparece un error de Native Messaging | Ejecuta `./instalar.sh` sin sudo con el mismo usuario que abre Chrome. Verifica el ID `ipdhphmbljeedemfongpjbaknkiajcjf` en `chrome://extensions/`. Cierra el visor y recarga la extensión y YouTube. |
| Aparece «Compartición de pantalla» | Cierra el visor y ejecuta `./experimental/probar.sh desactivar`. El cambio se aplica al abrirlo de nuevo. Si definiste `PIP2PIP_RENDERER=pipewire` al iniciar Chrome, quita esa variable y reinicia Chrome. |
| Pantalla negra o problemas de aceleración | Pulsa **I** para identificar el motor. Prueba **G** o selecciona `cpu` como se explica arriba. Comprueba XWayland y las bibliotecas con `ldd ~/.local/share/pip2pip-zero/pip2pip-zero`. |
| Faltan calidades o subtítulos | Comprueba que YouTube los ofrece en ese vídeo. Elige el idioma en la pestaña original. Los cambios en la interfaz de YouTube pueden afectar a los controles. |

## Desinstalar

Cierra el visor. Si activaste PipeWire, ejecuta primero `./experimental/probar.sh desactivar`. Después ejecuta `./desinstalar.sh` desde la carpeta del proyecto y elimina **Pip2Pip Zero** en `chrome://extensions/`. El desinstalador se limita a la instalación estándar y conserva tus preferencias.

## Modo experimental de PipeWire

Este modo importa por DMA-BUF la imagen de una ventana completa. Requiere elegir qué ventana compartir desde el selector del escritorio. Usa una ventana dedicada al vídeo. Consulta [la guía de PipeWire](PIPEWIRE.md) antes de activarlo. Incluye los resultados de laboratorio y las limitaciones de las pruebas.

## Desarrollo y mediciones

Desde el repositorio, con Rust y Node.js instalados, puedes comprobar el visor y el tratamiento de los planos de vídeo.

```sh
cargo test --locked
node bench/test-planes.cjs
cargo build --release --locked
```

Consulta las [pruebas de 1080p60](TRANSMISION.md) y la [comparación con la versión GTK y WebKit](BENCHMARKS.md) para ver las mediciones y cómo repetirlas.
