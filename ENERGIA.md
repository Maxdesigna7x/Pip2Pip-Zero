# Energía y rendimiento de la presentación por GPU

Prueba en un equipo con Intel Core i3-12100, NVIDIA GeForce RTX 3060, Arch Linux, GNOME sobre Wayland, XWayland y Chrome 159. La comparación usa la misma pista H.264 sintética de 1920 × 1080 a 60 fps en las dos versiones. En la ventana de 640 × 360 el transporte adaptativo envía 960 × 540. En la de 1920 × 1080 se transmiten los fotogramas completos.

## Resultados

Cada columna es la mediana de las ejecuciones de ese grupo. La suma de potencias y los julios por fotograma se calcularon por ronda antes de tomar la mediana. Por ello no siempre coinciden con la suma o el cociente de otras columnas.

| Ventana | Versión | Rondas | FPS | CPU (%) | PSS (MiB) | Paquete CPU (W) | Tarjeta (W) | Suma (W) | J/fotograma |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1920×1080 | 0.5.0 CPU | 3 | 59,94 | 134,40 | 563,44 | 26,16 | 17,85 | 44,18 | 0,74 |
| 1920×1080 | 0.6.0 GPU | 3 | 59,93 | 130,69 | 619,56 | 25,63 | 17,86 | 43,48 | 0,73 |
| 640×360 | 0.5.0 CPU | 2 | 59,95 | 102,59 | 554,20 | 26,42 | 20,48 | 46,90 | 0,78 |
| 640×360 | 0.6.0 GPU | 2 | 59,05 | 102,46 | 592,50 | 26,35 | 20,71 | 47,06 | 0,80 |

[Valores por ronda en orden de ejecución](bench/energy.json)

## Elección para el modo automático

Con la ventana a 1920 × 1080 los dos motores se mantuvieron cerca de 60 fps. En estas rondas, el motor OpenGL redujo en 0,70 W la mediana de la suma medida y aumentó en unos 56 MiB la PSS del árbol de Chrome. En la ventana pequeña la diferencia de potencia fue de 0,16 W en sentido contrario. No hay evidencia de un ahorro grande ni de una ventaja universal.

Para comparar la misma carga, se fijó cada motor durante las pruebas. A partir de los resultados, la edición publicada usa CPU para ventanas pequeñas e intenta utilizar OpenGL al alcanzar el área de 1280 × 720. Cambia de vuelta por debajo del área de 960 × 540. Estos umbrales intermedios son una decisión de diseño. Las medidas se hicieron a los dos tamaños de la tabla.

Después de esas diez rondas se verificó el cambio automático desde la ventana pequeña a 1920 × 1080. El controlador identificó la RTX 3060 y se confirmaron 511 fotogramas en unos 8,5 segundos. En esa comprobación adicional se leyeron 25,80 W de paquete y 20,49 W de tarjeta, unos 46,29 W en conjunto. Se informa aparte porque no tuvo una ronda emparejada de CPU. La variación entre sesiones supera la diferencia observada entre las medianas.

## Cómo se midió

1. Se sirvió localmente el clip de 20 segundos generado con la [orden de FFmpeg de la prueba anterior](TRANSMISION.md). Se usaron perfiles de Chrome independientes y copias de prueba de las extensiones con un contador de confirmaciones y permiso temporal para el servidor de prueba.
2. Se abrió el vídeo, se inició Pip2Pip y se ajustó el tamaño de la ventana. Tras pasar a una pestaña en blanco y esperar 2,2 segundos, se midieron unos 8,5 segundos de reproducción estable por ronda. Se alternaron los motores. No se incluye el arranque en los intervalos.
3. La 0.5.0 convierte el vídeo en CPU con libyuv y lo presenta mediante MIT-SHM. La 0.6.0 usa OpenGL para convertir los planos de vídeo, escalar y componer la interfaz. En cada ronda acelerada se comprobó el nombre de la GPU comunicado por OpenGL.
4. Los fps se calculan con los acuses recibidos desde Rust al enviar la imagen al servidor X o intercambiar los búferes GLX. El contador no confirma los refrescos físicos del monitor. El uso de CPU y la memoria proporcional PSS corresponden al árbol de Chrome incluida la aplicación. El 100 % equivale a un procesador lógico.
5. Se leyeron los contadores acumulativos del paquete Intel (RAPL, microjulios) y de la tarjeta NVIDIA (NVML, milijulios) al principio y al final del intervalo. La potencia media es la diferencia de energía dividida entre los segundos transcurridos. Los sensores cubren todas las tareas en esos componentes, incluido el escritorio. No se ha descontado el reposo. La cifra excluye monitor, pérdidas de alimentación y otros componentes. No equivale a una medición en el enchufe.

Las muestras son breves y proceden de un único PC. Una diferencia pequeña puede deberse a la carga de fondo o las frecuencias de reloj. Conviene comparar los julios por fotograma y los fps además de los vatios.

## Medir otra sesión

El reproductor funciona sin herramientas de telemetría. Para repetir la lectura de potencia en un equipo compatible, ejecuta `python3 bench/power.py PID` con el PID del navegador de prueba. Cuando aparezca `ready`, deja transcurrir el intervalo y pulsa Intro. Se requieren Python, Pillow para importar compare.py, acceso de lectura al contador del paquete Intel y un controlador con el contador de energía NVML para la primera GPU. Este auxiliar solo mide potencia, CPU y PSS. El recuento de fotogramas se hizo por separado.
