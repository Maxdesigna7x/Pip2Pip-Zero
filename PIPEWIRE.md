# PipeWire y DMA-BUF · modo experimental de la serie 0.8

Este modo de Linux permite dibujar en Zero la ventana de vídeo que elijas en el selector del escritorio. El visor sigue en Rust. El módulo opcional escrito en C recibe los búferes de PipeWire, espera a que el compositor termine de escribir e importa la imagen con EGL. El shader del visor dibuja esa textura con los controles. El escritorio puede realizar una composición adicional. No se ha demostrado una ruta sin copias desde el decodificador de Chrome.

## Probarlo

1. Cierra el visor. Desde la carpeta extraída ejecuta `./experimental/probar.sh`. El instalador usa el mismo ID y registro de Native Messaging que 0.7. No se ejecuta como administrador.
2. En `chrome://extensions/` recarga la extensión si apunta a esta carpeta. Si sigue apuntando a la anterior, carga la nueva carpeta `extension` sin empaquetar. Recarga YouTube.
3. Deja el vídeo solo en una ventana independiente de Chrome. Selecciona 1080p60 si existe y pulsa el botón de Zero. En el selector del escritorio elige únicamente esa ventana de Chrome. No elijas el visor.
4. Para llenar la superficie pulsa F en el reproductor de YouTube. Mantén activa la pestaña en su ventana. Puedes trabajar en otra ventana. Pulsa I en Zero para comprobar si aparece DMA-BUF. G abandona el modo experimental durante esa sesión.
5. Para desactivar el experimento, cierra el visor y ejecuta `./experimental/probar.sh desactivar`. Para instalar directamente el modo habitual usa `./instalar.sh` sin activar el experimento.

**La fuente es una ventana completa.** Cualquier contenido que aparezca en ella puede verse en el visor, incluidas barras o menús. Evita usar esa misma ventana para información privada. Al ocultarse la pestaña de vídeo, la extensión solicita volver al transporte habitual. El cambio es asíncrono y no garantiza que nunca se vea un fotograma de otra pestaña. Los subtítulos de YouTube vienen integrados en la imagen capturada. Si se selecciona una ventana equivocada, cierra Zero y vuelve a abrirlo.

El modo opcional necesita un portal ScreenCast, PipeWire, libportal, X11 o XWayland, EGL con importación de modificadores DMA-BUF, un nodo DRM y sincronización explícita. Acepta BGRx o BGRA de un plano con dos descriptores de sincronización. Para compilar desde el repositorio se necesitan también un compilador C, pkg-config y las cabeceras de desarrollo. En Arch las bibliotecas adicionales incluyen libportal, pipewire, libdrm, libglvnd y glib2. El binario de Rust carga el módulo solo al solicitar este modo. No exige NVIDIA ni CUDA. La compatibilidad del modo acelerado con otros fabricantes queda por comprobar.

Si el módulo falta, se cancela la selección, falla la negociación o no llega la primera imagen en tres segundos, el visor intenta la ruta habitual de Chrome. El ajuste `PIP2PIP_RENDERER=cpu` tiene prioridad sobre la configuración guardada. La variable `PIP2PIP_NODE` se reserva para pruebas con una fuente de laboratorio creada por el propio usuario. No se debe guardar un ID de nodo porque PipeWire puede reutilizarlo.

## Prueba de rendimiento

Se usó un Intel Core i3-12100 con RTX 3060, GNOME Wayland, XWayland y Chrome 159. Se reprodujo un vídeo H.264 sintético de 1920 × 1080 a 60 fps. Se alternaron cinco casos, tres rondas de unos 8,5 segundos por caso. Las columnas resumen las medianas. Cada suma de vatios se hizo antes de calcular la mediana.

* PiP nativo y Zero 0.7 usaron una pestaña en segundo plano. El PiP nativo se midió a su tamaño inicial de 384 × 216. Zero 0.7 transmite 960 × 540 para esa ventana y 1920 × 1080 para la grande.
* El prototipo PipeWire usó Chrome en modo quiosco en un monitor virtual privado de Mutter de 1920 × 1080 a 60 Hz. El compositor exportó únicamente esa pantalla de prueba. El visor importó DMA-BUF a 1920 × 1080 en ambos tamaños. El selector de ventanas del escritorio y la web de YouTube no formaron parte de la medición. La carga de una ventana real puede variar.
* CPU y memoria proporcional incluyen el árbol de Chrome y el anfitrión Rust cuando se usa. En PipeWire se añadió el proceso del compositor virtual. El 100 % de CPU equivale a un hilo lógico. Quedan fuera del recuento de procesos los servicios comunes del escritorio y el servidor PipeWire del sistema.
* Los FPS de vídeo usan los contadores de Chrome y el tiempo transcurrido entre lecturas. Los FPS del visor usan los acuses de Rust. Ninguno mide cada refresco físico del panel ni detecta todos los fotogramas duplicados. Chrome puede dar valores ligeramente por encima de 60 por el intervalo de muestreo.
* La potencia es la suma de las diferencias de los contadores de energía Intel RAPL y NVIDIA NVML dividida por el tiempo. Incluye otros procesos que usen estos componentes. Se excluyen el monitor, las pérdidas de la fuente y otros componentes.

[Datos por ronda](bench/pipewire.csv)

| Ventana | Modo | FPS vídeo | FPS visor | CPU | PSS (MiB) | CPU + GPU (W) | Rango (W) |
|---|---|---:|---:|---:|---:|---:|---:|
| 384 × 216 | Chrome nativo | 59,97 | — | 49,54 % | 508,96 | 38,37 | 37,0–38,7 |
| 384 × 216 | Zero 0.7 | 60,00 | 59,93 | 103,65 % | 544,78 | 46,85 | 44,7–47,6 |
| 384 × 216 | PipeWire | 59,99 | 59,94 | 45,88 % | 555,73 | 43,73 | 39,5–45,1 |
| 1920 × 1080 | Zero 0.7 | 60,32 | 59,82 | 130,07 % | 583,44 | 47,47 | 46,8–47,6 |
| 1920 × 1080 | PipeWire | 60,00 | 59,94 | 55,04 % | 560,09 | 38,04 | 38,0–38,1 |

Con salida 1080p, el prototipo redujo la mediana de CPU un 57,7 % y la potencia conjunta unos 9,44 W (19,9 %) frente a 0.7. Con ventana pequeña bajó un 55,7 % la CPU y la potencia observada fue 3,12 W menor. En ese tamaño los intervalos de potencia de ambos modos de Zero se solapan y el PiP nativo tuvo la menor mediana de potencia. Los resultados corresponden a un equipo y rondas cortas. Se mantiene el modo nuevo como opción experimental.

El prototipo medido usó un nodo de prueba. Después se añadió el selector del portal y se reforzó la gestión de desconexiones y cambios de pestaña. La tabla no representa una medición de esas acciones.

## Comprobaciones de la versión empaquetada

Se verificó la importación de la textura de NVIDIA, el envío de controles y la liberación de la fuente al ocultarse la pestaña. En una repetición de 8,5 segundos tras el cambio, la ruta anterior confirmó 510 fotogramas. Se probaron el arranque sin el módulo, la preferencia de CPU, el fallo de negociación, la instalación y la desactivación con una configuración aislada. Se comprobó la entrega del descriptor de PipeWire usando un doble del portal en un bus de pruebas y una superficie de vídeo real. Queda pendiente validar manualmente el selector interactivo de GNOME con una ventana de YouTube.
