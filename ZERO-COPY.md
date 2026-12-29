# Recepción directa de vídeo en Rust

## Qué se puede compartir

Para que el vídeo llegue a la ventana nativa sin pasar por la RAM de la aplicación, Chrome tendría que compartir con Rust la superficie del decodificador y una forma de sincronizar su lectura. No encontré una API pública de extensiones que entregue a la aplicación un descriptor DMA-BUF de un fotograma de YouTube.

* [WebGPU en Chrome](https://developer.chrome.com/blog/new-in-webgpu-113) permite muestrear un VideoFrame como textura externa dentro del navegador. El objeto es opaco y la optimización depende del navegador y del controlador.
* [Mensajería de extensiones](https://developer.chrome.com/blog/structured-clone-messaging) mantiene JSON en Native Messaging. El canal de control sigue usando esa interfaz. La carga de vídeo viaja por un WebSocket autenticado de bucle local.
* [Chromium Embedded Framework](https://github.com/chromiumembedded/cef/issues/3687) documenta experimentos de importación de DMA-BUF mediante EGL en Linux. Eso implica controlar un navegador integrado en la aplicación. No da acceso a la pestaña que el usuario ya tiene abierta en Chrome.

## Qué cambia en el receptor

La extensión conserva la captura [VideoFrame.copyTo](https://www.w3.org/TR/webcodecs/#dom-videoframe-copyto), el envío al puente por transferencia de ArrayBuffer y el límite de dos fotogramas pendientes. Un vídeo YUV 4:2:0 de 1920 × 1080 a 60 fps sigue enviando 186,6 MB/s de píxeles por el canal local.

El lector directo conserva la autenticación de tungstenite y usa su analizador de cabeceras. Lee los fragmentos binarios en la posición final del fotograma, aplica la máscara WebSocket en el mismo espacio y entrega el almacenamiento al visor por referencia contada. Cuando se libera la última referencia, se pueden guardar hasta dos asignaciones libres para reutilizarlas. Así evita copiar fragmentos a otro búfer de ensamblaje. Siguen presentes la copia desde el socket y la subida de los planos a OpenGL o la conversión con libyuv en CPU.

## Cómo se midió

Se reprodujo la misma pista sintética H.264 de 20 segundos y 60 fps en un perfil temporal de Chrome 159. La pestaña pasó a segundo plano con la ventana del visor a 1920 × 1080. Se alternó el ejecutable de referencia 0.6.0 y el receptor directo sin cambiar la extensión. Se comprobó que OpenGL identificaba la RTX 3060. Una tanda preliminar coincidió con compilaciones externas y se descartó completa antes de repetir la comparación.

Cada ronda cuenta durante unos 8,5 segundos los acuses de presentación de Rust recibidos por la extensión. Estos acuses miden la cadencia del visor. No verifican cada refresco físico del panel. El porcentaje de CPU equivale a un hilo lógico por cada 100 %. El árbol de Chrome incluye el visor. El valor de Rust se muestra por separado y ya está incluido en el total.

[El medidor](bench/power.py) toma las diferencias de los contadores de energía del paquete Intel Core i3-12100 mediante RAPL y de la tarjeta mediante NVML. Incluyen actividad del escritorio y de otros procesos. Quedan fuera la fuente de alimentación, el monitor y otros componentes. Las potencias se suman por ronda antes de calcular las medianas. La energía por fotograma se calcula dividiendo los julios de ambos contadores entre los acuses de la misma ronda.

## Resultados

Se alternaron los lectores en el orden A B B A A B B A, con A como referencia. Se comprobó cada medio segundo si había procesos rustc durante la ejecución de Chrome. Cuatro rondas coincidieron con compilaciones externas, tres de ellas con el lector directo. Se añadieron dos rondas de B para contar con tres por lector sin compilaciones detectadas. Los [datos de las diez rondas](bench/direct.json) están agrupados por la marca compiler_detected. La tabla presenta las medianas de las seis rondas sin esa marca.

| Receptor | FPS | CPU Rust | CPU árbol | PSS Rust | Paquete CPU | GPU | Suma | J/fotograma |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 0.6.0 | 60,05 | 6,92 % | 128,78 % | 74,63 MiB | 25,74 W | 20,61 W | 46,05 W | 0,768 |
| Directo | 59,93 | 4,93 % | 124,63 % | 75,03 MiB | 25,31 W | 20,10 W | 45,41 W | 0,759 |

La CPU del visor baja un 28,8 % relativo y la del árbol completo un 3,2 %. Las diferencias de unas décimas de FPS son compatibles con las ventanas cortas de conteo. Todos los acuses procedieron del canal binario.

La diferencia entre las medianas de potencia sin redondear es de 0,65 W. Los intervalos observados se solapan, de 45,15 a 58,02 W en A y de 44,83 a 46,47 W en B. Al incluir las diez rondas, las medianas pasan a 47,56 y 48,97 W respectivamente. La conclusión sobre electricidad depende de la actividad externa. Hace falta una sesión más larga con el equipo en reposo para atribuir un ahorro al cambio.

Se activa el lector directo por la reducción de CPU en Rust, visible también en las diez rondas. El lector anterior se puede seleccionar con `PIP2PIP_RECEIVER=standard` en el entorno de Chrome. Se verificaron los dos formatos YUV con CPU y OpenGL y la vuelta a CPU cuando falta GLX. Las mediciones proceden de un solo equipo.
