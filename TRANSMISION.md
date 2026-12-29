# Transmisión de una fuente de 1080p a 60 fps

Prueba de Chrome 159 en Arch Linux, GNOME y XWayland con un Intel Core i3-12100 y una RTX 3060. La medición incluye Chrome, la extensión y los procesos descendientes, entre ellos el reproductor. Quedan fuera el compositor, XWayland y el servidor HTTP local que entregó el vídeo.

## Medianas por tamaño de ventana

| Ventana | Versión | Rondas | FPS confirmados | CPU (%) | PSS (MiB) | CPU (ms por fotograma) |
|---|---|---:|---:|---:|---:|---:|
| 1920×1080 | 0.4.0 | 3 | 29,96 | 71,12 | 527,39 | 23,73 |
| 1920×1080 | 0.5.0 | 3 | 59,33 | 130,87 | 561,31 | 22,26 |
| 640×360 | 0.4.0 | 2 | 30,07 | 51,84 | 534,94 | 17,24 |
| 640×360 | 0.5.0 | 2 | 60,13 | 96,09 | 540,14 | 15,98 |

La versión 0.4.0 transmite JPEG a 960 × 540. Ampliar la ventana estira esa imagen. En 0.5.0 las rondas a pantalla completa usan fotogramas de 1920 × 1080 y las de ventana pequeña envían 960 × 540. Los controles se ocultan automáticamente en ambas versiones.

Una CPU del 100 % representa un núcleo lógico. El tiempo de CPU por fotograma se calcula para cada ronda a partir del tiempo total de CPU del árbol de procesos dividido por los acuses. Incluye la reproducción y el navegador. No mide latencia. Las dos primeras muestras coincidieron con una compilación que utilizaba varios núcleos. Se conservaron en las medianas. Consulta [las muestras individuales en orden de ejecución](bench/1080p60.json).

## Método

Se generó un vídeo sintético H.264 sin audio con la siguiente orden.

```sh
ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=60 -t 20 -c:v libx264 -preset ultrafast -threads 5 -pix_fmt yuv420p fhd.mp4
```

Se sirvió en 127.0.0.1 y se usaron perfiles independientes de prueba. Las copias de prueba de las extensiones tenían acceso al servidor local para automatizar la activación y un contador en el proceso de fondo. En cada ronda se abrió el vídeo con la extensión, se ajustó la ventana al tamaño indicado, se activó otra pestaña y se esperaron 700 ms. Durante cinco segundos se contaron las confirmaciones recibidas desde Rust. El muestreo de CPU y PSS usa la función stats de [compare.py](bench/compare.py) sobre el PID de Chrome al inicio y al final. Se promedian las dos medidas de PSS.

Los FPS confirmados son una medida del flujo hasta la aplicación. No se midió el barrido físico de la pantalla ni el consumo eléctrico. La prueba de YouTube verificó el transporte binario por separado con un vídeo de menor resolución.
