# Pip2Pip Desktop 0.3.0 frente a Pip2Pip Zero 0.4.0

Mediciones locales en Arch Linux x86-64 con Intel Core i3-12100 y GNOME sobre Wayland. Ambos programas abren ventanas de 640 × 360 mediante XWayland.

## Reproducción controlada del canal de Chrome

Mediana de tres ejecuciones por versión, alternando el orden entre rondas. Se sumó el proceso de escritorio y sus descendientes, con memoria proporcional PSS de Linux. El 100 % de CPU equivale a un núcleo lógico. Chrome, XWayland y el compositor quedan fuera de esta tabla.

| Medida | GTK 3 + WebKitGTK | Zero |
|---|---:|---:|
| Procesos de escritorio | 3 | 1 |
| PSS durante reproducción | 304,47 MiB | 5,73 MiB |
| CPU en reproducción | 21,67 % | 3,83 % |
| Inicio hasta mensaje ready | 209,36 ms | 3,42 ms |
| Inicio hasta primer acuse | 221,78 ms | 6,80 ms |
| Mediana de ida y vuelta por fotograma | 8,08 ms | 1,41 ms |
| Percentil 95 de ida y vuelta | 11,99 ms | 1,79 ms |
| Fotogramas confirmados por segundo | 30,00 | 30,00 |
| Tamaño del ejecutable sin bibliotecas | 653 712 bytes | 696 400 bytes |

La prueba usa 60 imágenes sintéticas distintas a 960 × 540, JPEG de calidad 87, con subtítulos. Tras tres segundos de calentamiento, repite la misma secuencia durante seis segundos a 30 fps. PSS se mide al principio y al final del intervalo. El reposo se mide durante dos segundos sin mensajes tras esperar un segundo adicional. La resolución de los contadores de CPU limita esa medida.

Un acuse indica que el receptor procesó el mensaje. En la versión anterior se envía al cargar la imagen en WebKit. En Zero se envía tras enviar el dibujo a X11. Ninguno mide el instante físico de presentación en pantalla. La carga está limitada a 30 fps y no mide el máximo posible. Hubo variabilidad entre rondas. La mediana de ida y vuelta de Zero llegó a 5,82 ms en la tercera. Consulta [los datos individuales](bench/results.json).

### Repetir

Necesitas Python 3, Pillow, FFmpeg, un escritorio gráfico activo y el ejecutable original de Pip2Pip Desktop 0.3.0 con sus dependencias. La prueba ejecuta los dos programas directamente. No requiere instalar la extensión.

```sh
cargo build --release --locked
python3 bench/compare.py /ruta/al/original/pip2pip target/release/pip2pip-zero --runs 3 --seconds 6
```

## Prueba exploratoria con Chrome incluido

Se abrió Chrome 159 en perfiles de prueba independientes y se reprodujo un vídeo local sintético H.264 de 1280 × 720 a 30 fps, con otra pestaña en primer plano. Para automatizar el arranque se añadió acceso al servidor local a cada copia de prueba de la extensión y un contador de fotogramas en el proceso de fondo. La extensión distribuida usa el botón de Chrome y el permiso activeTab.

La tabla recoge el árbol de Chrome, incluida la aplicación de escritorio. Se tomaron muestras de PSS y tiempo de CPU antes y después de cada intervalo de aproximadamente cinco segundos. Se contabilizaron los fotogramas enviados por la extensión.

| Orden | Versión | PSS media (MiB) | CPU (% de un núcleo) | Fotogramas enviados/s |
|---|---|---:|---:|---:|
| 1 | GTK | 765,96 | 58,49 | 14,1 |
| 2 | Zero | 511,69 | 36,84 | 24,3 |
| 3 | Zero | 491,79 | 33,70 | 28,3 |
| 4 | GTK | 762,96 | 87,77 | 30,0 |

Las muestras de Zero utilizaron menos CPU y memoria incluso incluyendo el navegador. Los procesos de Chrome, la caché y la cadencia variaron entre ejecuciones. Con solo dos muestras por versión no se puede concluir una mejora sostenida de fps. La captura JPEG y el transporte de fotogramas aún consumen CPU en el navegador. Esta segunda prueba es independiente de compare.py.
