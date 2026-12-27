# Manual de Build Order Studio

[English](MANUAL.md) · **Español**

Este manual explica Build Order Studio de principio a fin: qué es cada parte de la ventana, qué hace
cada botón y cada menú, y los pasos para cada tarea. Si lo lees en orden, al terminar sabrás usar
toda la aplicación.

## Contenido

1. [Conceptos básicos](#1-conceptos-básicos)
2. [La ventana](#2-la-ventana)
3. [Primeros pasos](#3-primeros-pasos)
4. [El visor](#4-el-visor)
5. [Build orders (.bo)](#5-build-orders-bo)
6. [El editor](#6-el-editor)
7. [Variantes](#7-variantes)
8. [Estudios](#8-estudios)
9. [Bases de datos](#9-bases-de-datos)
10. [Imprimir](#10-imprimir)
11. [Menús](#11-menús)
12. [Atajos de teclado](#12-atajos-de-teclado)
13. [Preguntas frecuentes](#13-preguntas-frecuentes)

---

## 1. Conceptos básicos

| Término | Qué es |
| --- | --- |
| **Build order** | El orden en que un jugador construye trabajadores, unidades y edificios, e investiga mejoras, al empezar la partida. |
| **Replay (`.rep`)** | La grabación de una partida de StarCraft. Build Order Studio lee de él el build order de cada jugador. Un replay no se modifica nunca. |
| **Build order (`.bo`)** | El formato propio de la aplicación: un archivo de texto con los pasos de un build order, que se puede editar, guardar e imprimir. |
| **Paso** | Una orden del build order: un Pylon, un Zealot, una mejora. Cada paso tiene su momento, su suministro y, si hace falta, una nota. |
| **Suministro** | Lo que el juego llama *supply*: población usada sobre población máxima (`9/17`). |
| **Variante** | Un camino alternativo que sale de un build order en un paso concreto (por ejemplo, la respuesta a un 9 Pool). |
| **Línea principal** | El build order sin variantes, el camino de referencia. |
| **Estudio (`.bos`)** | Un repertorio: un conjunto de build orders organizado en carpetas, normalmente una por enfrentamiento (PvZ, PvT, PvP). |
| **Base de datos** | Una colección de build orders con nombre, alias y counters. La oficial se llama Build Order Base. |
| **Frame** | La unidad de tiempo del juego. A velocidad Fastest, un frame dura 42 ms (unos 24 por segundo). |

## 2. La ventana

```
┌──────────────────────────────────────────────────────────────────────────┐
│ Barra de menús: Archivo · Edición · Estudio · Base de datos · Ver · …    │
├──┬───────────────┬──────────────────────────────────────┬────────────────┤
│A │ Panel         │ Pestañas de documentos                │ Panel del      │
│c │ lateral       ├──────────────────────────────────────┤ editor         │
│t │ (Explorador,  │ Cabecera: título, botones, jugadores  │ (Pasos,        │
│i │  Estudio o    ├──────────────────────────────────────┤  Propiedades,  │
│v │  Base de      │ Barra de herramientas del visor       │  Ayuda)        │
│i │  datos)       ├──────────────────────────────────────┤                │
│d │               │                                       │                │
│a │ Detalles      │ Visor: la línea de tiempo             │                │
│d │               │                                       │                │
├──┴───────────────┴──────────────────────────────────────┴────────────────┤
│ Barra de estado                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Barra de actividad** (a la izquierda del todo): tres iconos que cambian el panel lateral entre
  **Explorador**, **Estudio** y **Base de datos**.
- **Panel lateral**: muestra archivos, el estudio abierto o las bases de datos. Arriba tiene sus
  botones; abajo, un recuadro con los **detalles** del elemento seleccionado y el botón **Abrir en el
  visor**. `Ctrl+B` lo muestra u oculta, y su borde se arrastra para cambiar el ancho.
- **Pestañas**: cada replay o build order abierto ocupa una pestaña. La `×` (o `Ctrl+W`) la cierra; un
  punto `●` indica cambios sin guardar.
- **Cabecera del documento**: el título, el enfrentamiento, la duración y el origen del build order;
  los botones **Guardar**, **Imprimir** y **Guardar como…**, y una ficha por jugador.
- **Barra de herramientas del visor**: vista, orientación, filtros, duraciones, límite de tiempo y zoom.
- **Visor**: la línea de tiempo con las tarjetas de los pasos.
- **Panel del editor** (a la derecha, solo con un `.bo` abierto): las pestañas **Pasos**,
  **Propiedades** y **Ayuda**. `F4` lo muestra u oculta, y su borde se arrastra.
- **Barra de estado**: el número de elementos, recordatorios del ratón y los tiempos de dibujo y lectura.

## 3. Primeros pasos

### Instalar y abrir

1. Descarga `buildorderstudio-…-windows-x64.zip` de la página de
   [Releases](https://github.com/cketiel/buildorderstudio/releases).
2. Descomprímelo en cualquier carpeta y ejecuta `buildorderstudio.exe`. No hace falta instalar nada.
3. Si Windows SmartScreen avisa, elige **Más información → Ejecutar de todas formas**.

### La página de inicio

Sin documentos abiertos, la ventana muestra la página de inicio:

- **Recientes**: los últimos archivos abiertos; un clic los abre.
- **Comenzar**: abrir un replay, explorar la carpeta de replays, crear un build order, abrir un
  estudio o crear uno nuevo.

### Abrir un replay

Hay varias maneras:

1. En el **Explorador**, que muestra la carpeta de replays de StarCraft: selecciona un replay para ver
   sus detalles (mapa, enfrentamiento, duración, fecha y jugadores) y ábrelo con doble clic, `Intro` o
   **Abrir en el visor**.
2. **Archivo → Abrir…** (`Ctrl+O`) para un replay de cualquier carpeta.
3. Arrastrar uno o varios replays a la ventana.
4. Desde el Explorador de archivos de Windows, con **Abrir con…**.

Para ver otra carpeta en el Explorador: **Archivo → Cambiar la carpeta de replays…**.

### Cambiar el idioma

Menú **Idioma**. El cambio se aplica al momento y se recuerda.

## 4. El visor

### La línea de tiempo

En la **vista común**, un eje central marca el tiempo (`0:00`, `1:00`, `2:00`…) y cada jugador queda a
un lado. Cada paso es una **tarjeta** unida a su momento en el eje, donde se lee el tiempo y, entre
paréntesis, el frame.

### Las tarjetas

Cada tarjeta muestra:

- La **imagen** del elemento: el sprite del juego con el color del jugador para unidades y edificios;
  el icono amarillo de la consola para investigaciones y mejoras.
- Una **pastilla con un número** sobre la imagen: qué número es (el segundo Gateway, el tercer
  Zealot). En las mejoras es el **nivel** y se muestra siempre, también el 1.
- El **nombre**, el **momento** y el **suministro**.
- Al lado de la tarjeta, en gris pequeño, el **número de paso** (`#7`). Cuenta las tarjetas que se ven: si
  ocultas los obreros, los números cambian. Los discos de colores más afuera son las variantes.
- Una pequeña forma de color según el tipo: anillo = trabajador, punto = unidad, cuadrado = edificio,
  cuadrado hueco = tecnología, chevrón = mejora.

Al pasar el ratón por una tarjeta aparece su ficha: cuándo se ordenó, cuánto dura, cuándo termina,
suministro, coste, origen, estado y jugador.

Las **exploraciones** se dibujan sin tarjeta: el trabajador en un círculo discontinuo con el texto
«Explorar · 0:48 (1146)» y un número (1, 2) si hubo más de una.

### Las fichas de jugador

En la cabecera, cada jugador tiene una ficha con su color, su nombre, el icono de su raza (el
trabajador de esa raza, con el nombre de la raza al pasar el ratón) y el número de pasos visibles.

- **Clic** en una ficha: muestra u oculta a ese jugador.
- **Ctrl + clic**: deja solo a ese jugador.
- Teclas `1`–`8`: lo mismo desde el teclado.

### La barra de herramientas

| Control | Qué hace | Tecla |
| --- | --- | --- |
| **Común** / **Separada** | Un eje compartido, o una columna por jugador. | `V` |
| Flechas de orientación | Línea de tiempo vertical u horizontal. | `O` |
| **Trabajadores**, **Unidades**, **Edificios**, **Investigación** | Muestran u ocultan cada tipo. Los trabajadores empiezan ocultos. | `W`, `U`, `B`, `R` |
| **Canceladas**, **Fallidas** | Muestran las órdenes canceladas y las que no se pudieron pagar. | `C`, `F` |
| **Duraciones** | Una línea con lo que tarda cada elemento. | `D` |
| **Hasta el final** | Abre **Hasta dónde**: mostrar hasta un tiempo (`m:ss`) o los primeros pasos. | `T` |
| `−`, porcentaje, `+` | Zoom. | `Ctrl` + rueda, `+`, `−`, `0` |

`Ctrl + clic` en un filtro deja solo ese filtro. Desde **Ver** también se activan **Mostrar colas y
clics** (cuándo entró cada unidad en la cola y dónde hizo clic el jugador) y **Mostrar exploración**.

### Desplazarse

Rueda del ratón, flechas, `RePág`, `AvPág`, `Inicio` y `Fin`, o arrastrar la barra de desplazamiento.

### El mapa

El panel de la derecha de un replay muestra su **minimapa**, sea cual sea el mapa: el suelo, los minerales (azul)
y los géiseres (verde), cada posición de salida (un anillo blanco) y dónde empezó cada jugador, en su color. En
Fighting Spirit, KnockOut, Octagon y Radeon dibuja además los exploradores, en el color de su jugador: una línea
continua para el camino entre las bases a las que fue el primer explorador, tal como lo andan las unidades del
juego, y en un 1v1 una línea discontinua para el camino directo hasta el rival, si el explorador no lo hizo. El
replay registra clics, así que los pasos exactos del explorador no se conocen.

Si el replay se jugó en un mapa de ladder de la temporada ([MAPS.md](MAPS.md)), el panel de la derecha muestra,
bajo **Mapa**, lo que dicen de la partida los tiempos de viaje medidos:

- **Dónde empieza cada jugador**, como posición de reloj, y cómo están entre sí: en horizontal, en vertical o en
  diagonal.
- **Exploración desde cada jugador**: cuánto tarda un obrero en ver cada una de las otras mains, el orden más
  rápido para mirarlas y cuánto se tarda de media en encontrar al rival. Después, el primer explorador del
  replay: cuándo salió, adónde fue y cuándo vio la main enemiga, frente a haber ido directo.
- **Exploradores en la main de cada jugador**: cuánto tarda un obrero enemigo en entrar desde cada base. Si dos
  bases difieren en menos de un segundo, el panel avisa de que el tiempo no las distingue.
- **Ataque**, en un 1v1: cuánto tarda cada unidad de las dos razas de natural a natural y de main a main.

Un tiempo hecho de varios trayectos seguidos se marca como aproximado: un explorador que ya ha visto una main
sigue andando desde antes de llegar a ella. Un trayecto que la medición no pudo cronometrar dice **sin dato
fiable** o **por comprobar en el juego**, nunca una cifra. En un mapa que no está en la tabla, la sección lo
dice.

## 5. Build orders (.bo)

### Guardar el build order de un replay

1. Abre el replay.
2. Pulsa **Guardar como…** en la cabecera (o `Ctrl+Mayús+S`).
3. Elige **de quién**: un jugador o los dos.
4. Elige **dónde**: en tu PC, en una carpeta del estudio abierto o en tu base de datos.
5. Escribe el nombre y pulsa **Guardar**.

Si fue un 1v1 en un mapa de la temporada, cada edificio guarda también su lugar (main, natural...).

El archivo nace **fiel al replay**: guarda las órdenes tal como ocurrieron. En cuanto lo cambias pasa a
**editado**, y un build order escrito a mano es **escrito paso a paso**. El origen se ve en la cabecera.

### Crear un build order desde cero

1. **Archivo → Nuevo build order** (`Ctrl+N`).
2. Elige **Un jugador** o **Dos jugadores**.
3. Para cada jugador: nombre (puede quedarse genérico), raza y color.
4. Pulsa **Crear**. Se abre vacío, con el editor a la derecha, listo para añadir pasos.

### Guardar

- **Guardar** (`Ctrl+S`) escribe los cambios en el archivo.
- **Guardar como…** lo guarda con otro nombre o en otro sitio.
- Al cerrar una pestaña con cambios, la aplicación pregunta: **Sí** guarda, **No** cierra sin guardar y
  **Cancelar** vuelve atrás.

### Añadir un oponente

Con un build order de un solo jugador: **+ Oponente** en la cabecera, **+ Añadir oponente…** en la
pestaña Pasos o **Edición → Añadir oponente**. Elige nombre, raza y color, y pulsa **Añadir**.

## 6. El editor

El editor aparece a la derecha cuando el documento es un `.bo`. Tiene cuatro pestañas.

### Pestaña Pasos

**Jugadores.** Una fila por jugador, con:

- La **bolita de color**: haz clic para abrir **Color de…** y elegir uno de los 16 colores del juego.
  Pulsa **Aplicar** para usarlo.
- El **nombre**.
- Un **candado** si es una línea de referencia, que se muestra pero no se edita aquí (por ejemplo, el
  build order del rival tomado de la base de datos).
- El **icono de la raza** en el color del jugador.

Haz clic en un jugador para editar sus pasos.

**Paso.** Haz clic en una tarjeta del visor para seleccionarla. El panel muestra su imagen y sus campos:

| Campo | Qué es |
| --- | --- |
| **Momento** | El tiempo del paso (`m:ss`). Al cambiarlo cambia el frame. |
| **Frame** | El valor exacto detrás del tiempo. Al cambiarlo cambia el momento. |
| **Suministro** | El suministro en ese paso. |
| **Nota** | Un texto libre: lo que el jugador debe saber en ese paso. |
| **Lugar** | Solo en un edificio: main, natural, centro del mapa, natural rival o main rival. Lo usa la pestaña Mapa. |

**Borrar** (`Supr`) quita el paso y **Duplicar** lo repite. `Esc` quita la selección.

**Atrasar un paso** corre, lo mismo, todos los pasos que dependen de él: las unidades de un edificio, lo
que lo necesita terminado, la siguiente unidad del mismo edificio, y lo que depende de esos a su vez. La
barra de abajo dice qué se corrió (`Zealot 3:27 (+200 frames, 8,4 s)`). **Adelantar un paso** lo mueve
solo a él.

**Las reglas del juego.** Debajo del paso, un recuadro rojo avisa si incumple una, y por cuántos frames:

- Sus **requisitos** no están terminados (un Dragoon antes de su Cybernetics Core; un edificio Protoss
  cuenta los 71 frames de su warp-in).
- **Ningún edificio de su tipo está terminado y libre.** Vale cualquiera: el primero que quede libre. Un
  edificio hace una cosa a la vez, y el siguiente pedido empieza un frame después de acabar el anterior
  (un Probe tarda 301 frames, así que el siguiente puede empezar 302 frames después).
- **No hay larvas**, en las unidades Zerg: 3 como máximo por Hatchery, una nueva cada unos 342 frames.

El recuadro da el arreglo exacto: cuántos frames adelantar el **paso anterior que lo limita** (lo que
depende de él se corre solo), o desde qué frame se permite este paso. El paso que lo limita muestra el
mismo problema desde su lado. Nunca se rechaza nada: el build order se guarda tal cual.

Debajo de los jugadores, un recuadro dice si el build order **cumple las reglas del juego** (verde) o
nombra los pasos que no las cumplen (ámbar).

**Frames ⇄ segundos.** Al final de la pestaña, escribe frames (`200`), segundos (`8,4s`) o un tiempo
(`1:30`) para ver la otra unidad. Un frame son 42 ms: un segundo son unos 23,8 frames, un minuto (60 s)
unos 1 429.

**Añadir un paso.** La paleta tiene tres pestañas: **Unidades**, **Edificios** e **Investigación**.
Cada casilla dice si se puede pedir en ese momento:

- **En color**: disponible ahora.
- **Gris con reloj**: espera a que termine un edificio.
- **Gris con candado**: falta un requisito.

Al pasar el ratón, el recuadro de abajo explica por qué y cuánto tarda. Un clic añade el paso. La
última casilla de Unidades añade una **exploración**.

**Recalcular tiempos** (**Edición → Recalcular tiempos**) vuelve a calcular el momento de cada paso con
las reglas de producción del juego: trabajadores, colas y desplazamientos.

### Pestaña Mapa

Muestra el build order sobre un mapa de la temporada. Elige el **Mapa** y dónde empezáis **Tú** y el **Rival**,
según el reloj; si eliges la base del otro, se intercambian. Empieza en el mapa que nombra el build order, si es
uno de ellos.

- **Sobre el mapa**: tú en tu color, el rival en rojo y los edificios puestos fuera de tu main. La línea
  continua es el orden más rápido para buscar al rival y la discontinua, el camino directo.
- **Exploración**: cuándo ve cada base cada explorador, contando desde su paso de exploración.
- **Primeras unidades en la main rival**: cuándo está lista la primera unidad de cada tipo y cuándo puede llegar,
  si sale de su main enseguida y sin mejoras de velocidad.
- **Edificios por lugar**, y cuántos no lo tienen: se elige en la pestaña Pasos.

El terreno y las líneas están registrados en Fighting Spirit, KnockOut, Octagon y Radeon; los demás mapas
muestran sus bases y sus tiempos. Lo que elijas no cambia nada en el archivo.

### Pestaña Propiedades

Los datos del build order: **título**, **enfrentamiento**, **etiquetas** y **notas**, y los campos de la
base de datos: `id`, tipo, dificultad, época, alias, counters, el build contra el que se juega
(`main-vs`), mapas buenos y malos, puntos de control, exploración y referencias. Al final aparecen los
créditos, que no se editan.

### Pestaña Ayuda

La página de ayuda del build order: cómo jugarlo y por qué. Los build orders de la base oficial la
traen escrita; **Base de datos → Editar la página de ayuda** abre la tuya en tu editor de texto.

### Deshacer

**Deshacer** (`Ctrl+Z`) y **Rehacer** (`Ctrl+Y`) valen para todo cambio del editor.

## 7. Variantes

Una variante es otro camino que sale de un paso de la línea principal.

### Verlas

En el visor, los **círculos numerados** junto al eje marcan dónde sale cada variante. Al pasar el ratón
se ve su nombre y sus primeros pasos; un clic la abre junto a la línea principal:

- Los pasos que comparte con la línea principal se ven **atenuados**.
- Una línea desde el eje marca **«Aquí empieza Variante N (vs …)»**.
- Si la variante responde a un build del rival, ese build aparece a la izquierda, en rojo, y no se
  edita.

Para volver, elige **Línea principal**.

### Crearlas y cambiarlas

| Acción | Dónde |
| --- | --- |
| Crear una variante en el paso seleccionado | **Edición → Añadir variante aquí** |
| Mover el punto de salida al paso seleccionado | **Edición → La variante empieza aquí** |
| Convertir la variante en línea principal | **Edición → Promover la variante a línea principal** |
| Borrar la variante | **Edición → Borrar la variante** (`Ctrl+Z` la recupera) |

Dentro de una variante solo se editan sus propios pasos; los compartidos se cambian en la línea de la
que sale.

## 8. Estudios

Un estudio es tu repertorio: build orders organizados por raza y enfrentamiento. En el disco es un
archivo `.bos` con una carpeta real por enfrentamiento.

### Crear un estudio

1. **Estudio → Nuevo estudio** (o el botón del panel Estudio).
2. Elige la raza: Protoss, Terran, Zerg o **Cualquier raza**.
3. Se crean las carpetas de sus enfrentamientos (por ejemplo, PvP, PvT y PvZ).

### Añadir build orders

**Estudio → Añadir un build order al estudio…** ofrece tres caminos:

- **Build order existente (.bo)…**: copia un archivo que ya tienes.
- **Nuevo build order…**: crea uno vacío en la carpeta seleccionada (el rival sale de la carpeta).
- **Desde un replay…**: guarda el build order de un jugador de un replay.

Se añade a la carpeta seleccionada en el panel.

### Usarlo

- El panel **Estudio** muestra las carpetas y sus build orders; doble clic abre uno.
- **Guardar estudio**, **Guardar estudio como…** y **Cerrar estudio** están en el menú **Estudio**.
- **Exportar como .bosz…** reúne el estudio entero en un solo archivo para compartirlo. Quien lo recibe
  lo abre con **Abrir estudio…**.

La aplicación recuerda el último estudio y lo vuelve a abrir al arrancar.

## 9. Bases de datos

El panel **Base de datos** muestra dos colecciones, agrupadas por raza y enfrentamiento:

- **La base oficial**, [Build Order Base](https://github.com/cketiel/buildorderbase): build orders con
  nombre, alias, counters y página de ayuda.
- **Tu base de datos**: los build orders que añades tú, marcados como no oficiales.

### Pasos

1. **Descargar la base oficial**: botón de descarga del panel o **Base de datos → Descargar o
   actualizar la base de datos oficial**. Se descarga solo cuando lo pides y se comprueba su suma
   SHA-256.
2. **Buscar**: escribe en el cuadro de búsqueda un nombre, un alias o un enfrentamiento.
3. **Abrir**: doble clic en un build order.
4. **Añadir a tu base**: con un build order abierto, **Base de datos → Añadir este build order a mi
   base de datos**.
5. **Ver tu carpeta**: **Base de datos → Abrir la carpeta de mi base de datos**.

**Identificar replays…** compara una carpeta de replays con la base y dice qué build order jugó cada
jugador. Las opciones de proponer cambios a la base oficial están deshabilitadas por ahora.

## 10. Imprimir

Imprimir genera una hoja en blanco y negro pensada para jugar con ella al lado: el suministro primero,
el icono de cada elemento, su tecla (`Pylon (BP)`) y el tiempo del profesional como referencia.

1. Pulsa **Imprimir** en la cabecera, o **Archivo → Imprimir…** (`Ctrl+P`).
2. **De quién**: un jugador, el otro o **Todos los jugadores**.
3. **Líneas** (solo en la línea principal de un build order con variantes): **Solo la línea
   principal** o **Todas las variantes**. Dentro de una variante solo se imprime esa variante.
4. **Hasta**: **Hasta el final**, **Un tiempo** (`m:ss`) o **Los primeros pasos**.
5. Pulsa **Imprimir**. La hoja se abre en el navegador, desde donde se imprime o se guarda como PDF.

## 11. Menús

Los comandos que no se pueden usar en ese momento aparecen deshabilitados.

### Archivo

| Comando | Qué hace |
| --- | --- |
| Nuevo build order | Crea un build order vacío. |
| Abrir… | Abre un replay o un build order. |
| Archivos recientes | Los últimos archivos abiertos. |
| Cambiar la carpeta de replays… | Elige la carpeta que muestra el Explorador. |
| Guardar / Guardar como… | Guarda el documento activo. |
| Imprimir… | Abre la ventana de impresión. |
| Vista previa de impresión | Todavía no disponible. |
| Abrir en una ventana nueva | Abre el documento en otra ventana. |
| Cerrar / Salir | Cierra la pestaña o la aplicación. |

### Edición

Deshacer, Rehacer, Borrar el paso, Añadir oponente, Recalcular tiempos y los comandos de variantes
(sección 7).

### Estudio

Nuevo estudio, Abrir estudio…, Mostrar el panel Estudio, Guardar estudio, Guardar estudio como…,
Exportar como .bosz…, los tres caminos para añadir build orders y Cerrar estudio (sección 8).

### Base de datos

Mostrar el panel, descargar o actualizar la base oficial, añadir a mi base de datos, editar la página
de ayuda, identificar replays y abrir la carpeta de mi base de datos. Las opciones de colaboración con
la base oficial están deshabilitadas por ahora.

### Ver

Explorador, Editor del build order, Actualizar el explorador, vista común o separada, orientación,
filtros, duraciones, colas y clics, exploración, límite de tiempo, **Hasta dónde…** y zoom.

### Idioma

Inglés o español.

### Ayuda

**Atajos de teclado** (`F1`) y **Acerca de Build Order Studio**, con la versión, el repositorio y el
contacto.

## 12. Atajos de teclado

| Acción | Atajo |
| --- | --- |
| Abrir, cerrar la pestaña | `Ctrl+O`, `Ctrl+W` |
| Nuevo build order, guardar | `Ctrl+N`, `Ctrl+S` |
| Guardar el build order de un jugador como `.bo` | `Ctrl+Mayús+S` |
| Imprimir | `Ctrl+P` |
| Deshacer, rehacer | `Ctrl+Z`, `Ctrl+Y` |
| Borrar el paso, quitar la selección | `Supr`, `Esc` |
| Mostrar u ocultar el editor | `F4` |
| Mostrar u ocultar el panel lateral | `Ctrl+B` |
| Actualizar el explorador | `F5` |
| Pestaña siguiente, anterior | `Ctrl+Tab`, `Ctrl+Mayús+Tab` |
| Vista común o separada, orientación | `V`, `O` |
| Filtros | `W`, `U`, `B`, `R`, `C`, `F` |
| Duraciones, límite de tiempo | `D`, `T` |
| Mostrar u ocultar un jugador | `1`–`8` |
| Zoom | `Ctrl` + rueda, `+`, `−`, `0` |
| Abrir los menús | `F10`, `Alt` + letra |
| Lista de atajos | `F1` |

## 13. Preguntas frecuentes

**¿Por qué no puedo editar un replay?**
Un replay es la grabación de una partida y se conserva tal cual. Guarda el build order de un jugador
como `.bo` y edita ese archivo.

**¿Qué significa «fiel al replay», «editado» y «escrito paso a paso»?**
Es el origen del build order: tomado sin cambios de una partida, tomado de una partida y cambiado, o
escrito a mano.

**¿Por qué hay una línea en rojo que no puedo editar?**
Es una línea de referencia: el build order del rival tomado de la base de datos por su `id`. Se muestra
para comparar; se edita en su propio archivo.

**¿Los tiempos son exactos?**
Los de un replay son las órdenes reales de la partida. **Recalcular tiempos** estima el resto con las
reglas de producción del juego.

**¿Necesito tener StarCraft instalado?**
No. La aplicación trae dentro todo lo que necesita, incluidas las imágenes.
