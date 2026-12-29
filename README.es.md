<div align="center">

<img src="assets/app-icon-preview.png" width="96" alt="Icono de Build Order Studio">

# Build Order Studio

**Una herramienta rápida y ligera para los build orders de StarCraft: Brood War y StarCraft: Remastered.**

[![CI](https://github.com/cketiel/buildorderstudio/actions/workflows/ci.yml/badge.svg)](https://github.com/cketiel/buildorderstudio/actions/workflows/ci.yml)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue.svg)](LICENSE)
![Plataforma: Windows 10/11](https://img.shields.io/badge/plataforma-Windows%2010%20%7C%2011-0078D6)
![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)

[English](README.md) · **Español**

<img src="docs/images/screenshot-es.png" width="820" alt="Build Order Studio mostrando un replay PvP en la vista común">

</div>

## Contenido

- [Qué es](#qué-es)
- [Manual](docs/MANUAL.es.md)
- [Características](#características)
- [Primeros pasos](#primeros-pasos)
- [Uso](#uso)
- [El formato `.bo`](#el-formato-bo)
- [Cómo funciona](#cómo-funciona)
- [Compilar desde el código fuente](#compilar-desde-el-código-fuente)
- [Herramientas de desarrollo](#herramientas-de-desarrollo)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Pruebas](#pruebas)
- [Hoja de ruta](#hoja-de-ruta)
- [Cómo contribuir](#cómo-contribuir)
- [Agradecimientos](#agradecimientos)
- [Licencia](#licencia)

## Qué es

**Build Order Studio es una herramienta especializada en los build orders de StarCraft: Brood War y
StarCraft: Remastered.** Reúne en una sola aplicación todo lo que un jugador necesita para estudiarlos:
abrirlos, crearlos, editarlos, guardarlos e imprimirlos.

Abre cuatro tipos de archivo:

- **Replays (`.rep`)**: las grabaciones de las partidas. Build Order Studio lee de cada replay el build
  order de cada jugador y lo dibuja sobre una línea de tiempo, para ver con precisión qué se construyó
  y cuándo.
- **Build orders (`.bo`)**: el formato propio de la aplicación. Un `.bo` se crea desde cero o a partir
  de un replay, y se edita paso a paso, con variantes para responder a lo que haga el rival. Es texto simple, y
  [su estructura se explica más abajo](#el-formato-bo).
- **Mapas (`.scx`, `.scm`)**: los archivos de mapa de StarCraft. Build Order Studio dibuja el mapa con sus posiciones de
  inicio y, si es uno de los 125 que conoce, dice las distancias entre ellas y lo que tarda cada unidad.
- **Estudios (`.bos`)**: repertorios de build orders organizados por raza y enfrentamiento, como el repertorio de
  aperturas de un ajedrecista. Un estudio entero se comparte como un único archivo `.bosz`.

La **base de datos oficial**,
[Build Order Base](https://github.com/cketiel/buildorderbase), pone a tu alcance los build orders
conocidos, con sus alias, sus counters y una página de ayuda que explica cómo jugarlos.

Sirve para aprender un build order nuevo, comparar tu partida con la de un profesional, preparar un
repertorio para cada enfrentamiento y llevar a la partida una hoja impresa con los pasos.

Dos áreas más la completan: el **espacio Mapas**, con 125 mapas conocidos, sus distancias y lo que tarda cada unidad en
recorrerlas, y el **espacio Jugadores**, con los rankings de los profesionales y sus últimas partidas, listas para abrir.

Es una aplicación nativa de Windows, escrita en Rust: un solo ejecutable, sin instalación. El
[manual](docs/MANUAL.es.md) explica cada parte de la aplicación paso a paso.

## Características

- **Todas las versiones de replay**: clásicas hasta 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) y
  1.21 o posteriores (`seRS`).
- **Línea de tiempo común**, vertical u horizontal, con un jugador a cada lado del eje. Empieza en el
  0:00 sin dejar hueco antes de la primera orden, marca cada minuto con una línea discontinua e indica
  en el eje el momento exacto de cada orden, con el tiempo de juego y el fotograma: `0:50 (1197)`.
- **Columnas separadas**, una por jugador (también para partidas de más de dos jugadores).
- **Un espacio de trabajo organizado y claro**, con cada tarea en un lugar fijo: un explorador de archivos que abre la carpeta de
  replays de StarCraft (esté donde esté tu carpeta Documentos, también en OneDrive), los detalles del
  replay seleccionado con un botón **Abrir en el visor**, una barra lateral que se puede redimensionar y
  ocultar, una pestaña por cada replay abierto y una página de inicio con los archivos recientes.
- **Tarjetas compactas**, todas del ancho que necesita el texto más largo del replay, con el color de su
  jugador, una pequeña forma para el tipo de elemento (anillo = trabajador, punto = unidad, cuadrado =
  edificio, cuadrado hueco = tecnología, galón = mejora) y **un número en el icono** que dice cuál es: la
  segunda Gateway, el tercer Zealot. Cuentan las unidades iniciales, así que el primer Nexus que se
  ordena es el número 2.
- **Duraciones** a petición, con el color del tipo de elemento: una línea discontinua mientras se
  construye y un rombo donde termina. Una orden cancelada o perdida muestra todo el tiempo previsto, una
  ✕ donde se detuvo y el resto en gris.
- **El mapa de la partida**: la otra mitad de cada pestaña. Cada edificio en la casilla donde se puso, los
  exploradores en camino y una barra de tiempo para reproducirlo, con los gráficos del StarCraft instalado en tu PC
  (sin él, un mapa simplificado). Las unidades esperan en su punto de reunión y todo lleva su número de paso.
  **Distancias** dice a cuánto está cada main y cada natural desde cualquier posición de inicio, y cuánto tarda cualquier
  unidad, por tierra o volando. También se abren archivos de mapa (`.scx`, `.scm`). Línea de tiempo y mapa comparten el momento y la selección, y caben lado a lado.
- **El espacio Mapas**: una galería con los 125 mapas conocidos, o una tabla que se ordena por cualquier columna, con un
  buscador por nombre o autor y filtros por jugadores, ladder y terreno. Cada mapa se abre en grande, junto a sus
  distancias medidas y su información: autor, descripción, posiciones de inicio y temporadas de ladder. No hace falta su
  archivo, y los del ladder se descargan del servidor del juego, sin abrir StarCraft.
- **El espacio Jugadores**: los profesionales de Corea y los jugadores de la Bombastic Starleague, con la bandera de
  su país, sus puntuaciones, todos sus nicks y sus últimas partidas en ShieldBattery y Battle.net: al principio los 1v1, y también
  2v2, 3v3 y 4v4. Un clic abre el replay de una partida, listo para leer su
  build order, o guarda su `.rep`. Las partidas de Battle.net necesitan StarCraft abierto; lo demás, no.
- **Los datos del propio juego**: todo lo útil de `units.dat`, `upgrades.dat` y `techdata.dat` (costes,
  tiempos, suministro, vida, escudos, armadura, tamaños, banderas como energía psi, creep o dos unidades
  por huevo, niveles de mejora, energía) se lee de la instalación a las tablas del programa, y las reglas
  y el lector de replays los usan.
- **Lectura inteligente de replays**: cada orden se comprueba con lo que está terminado en ese momento;
  una que necesita algo prueba que se hizo, y así se corrige la estimación de la economía, una
  cancelación que era de otra cosa o un trayecto más corto. Los números de paso junto a cada tarjeta
  siguen a los filtros.
- **Colas de producción**: un paso se coloca cuando la producción empieza de verdad. La cola de un
  edificio admite 5 órdenes, pagadas al entrar; el suministro solo se comprueba para la que se fabrica.
  Minerales y gas se estiman a partir de los obreros. Junto a un paso, «#7 en cola 0:24» dice cuándo
  entró la siguiente unidad, y un edificio protoss o terran muestra su clic (el obrero camina 0,8 s, por
  convenio). Ver → Mostrar colas y clics. Los tiempos son estimados hasta que esté listo nuestro propio simulador del motor del juego.
- **Exploración**: un paso propio para el obrero que sale a explorar, leído de las selecciones y los
  clics derechos del replay. Sin tarjeta: el obrero en un círculo discontinuo y «Explorar · 1:20 (1916)»
  en una píldora discontinua, en un lugar propio para no tapar ninguna tarjeta, unido a su momento en el
  eje con una línea discontinua. En papel la hora ocupa el lugar del suministro entre reglas
  discontinuas. En el editor es la última casilla de la paleta Unidades, y se mueve, edita y borra como
  cualquier paso. Ver → Mostrar exploración. Se marca un segundo explorador cuando el primero no
  encontró al enemigo; el obrero que va a la natural no cuenta como explorador.
- Las marcas de cola nombran la unidad («#9 Zealot en cola 2:10»), en el Nexus y en los Gateways, y el
  clic de un edificio da su frame («clic 1:18 (1882)»).
- **Edificios perdidos**: un edificio colocado otra vez en el mismo sitio indica que el primero fue
  destruido; se conserva, atenuado, con la hora antes de la que ya no estaba.
- **Filtros** de trabajadores (ocultos por defecto), unidades, edificios, investigación, órdenes
  canceladas e intentos fallidos (órdenes que el juego rechazó, como tarjetas fantasma, con `×N` para
  intentos iguales seguidos), y límite de tiempo. Cuando falta sitio, la barra agrupa sus controles en botones
  desplegables, así que siempre están todos.
- **Detalle de cada orden** al pasar el ratón: momento y fotograma, duración, fin estimado,
  suministro, coste y comando de origen.
- **Archivos de build order (`.bo`)**: **Guardar como build order…**, arriba a la derecha de un replay,
  guarda el build order de un jugador, o el de los dos, como un pequeño archivo de texto que se puede
  leer, comparar y compartir. El diálogo de guardar se abre en el centro de la ventana y guarda en una
  carpeta del PC, en una carpeta del estudio abierto o en tu base de datos. Los `.bo` se
  abren en su propia pestaña como los replays. Por defecto se guardan en tu biblioteca,
  `Documentos\Build Order Studio\Build orders`, que el explorador muestra debajo de la carpeta de replays.
  [El formato `.bo`](#el-formato-bo) se explica más abajo.
- **Un editor de build orders**: junto a un `.bo` abierto, un panel con tres pestañas. **Pasos**, abierta por defecto, tiene los jugadores, el paso seleccionado
  como una ficha (su icono grande, del color del jugador, junto a su momento, suministro y nota) y una
  paleta con las unidades, edificios e investigaciones de la raza; al hacer clic en un elemento se añade
  tras el paso seleccionado. **Propiedades** tiene el título, el enfrentamiento, las etiquetas y las
  notas, las claves de la base (tipo, dificultad y época se eligen de una lista) y los créditos: autor y
  colaboradores. **Ayuda** muestra la página de ayuda. El suministro se calcula a partir de los
  pasos y también se puede escribir a mano; si no cuadra se avisa, pero nunca se impide. Arrastra una
  tarjeta para mover su paso a otro momento. Atrasar un paso corre lo mismo lo que depende de él; cada
  paso se comprueba con las reglas del juego (requisitos terminados, warp-in incluido; un edificio de su
  tipo terminado y libre; una larva) con el frame exacto que lo arreglaría, y el panel dice si todo el
  build order las cumple. Nunca se rechaza nada. Al final de la pestaña hay una calculadora de frames ⇄
  segundos. Deshacer y Rehacer, y un punto en la pestaña hasta
  que se guarda. **Guardar** está en la cabecera, junto al título. **Archivo → Nuevo** (`Ctrl+N`) empieza
  un build order desde cero con uno o dos jugadores (nombre, raza y color; los nombres pueden quedarse
  genéricos, como «Protoss X»), y **+ Oponente** añade el segundo jugador a un build order de uno. El
  editor edita un jugador cada vez, con su color. Su paleta muestra qué se puede pedir en ese momento: en
  color si se puede, con un reloj si lo que necesita está en marcha pero no ha terminado, y con un
  candado si falta un requisito, con la causa y la forma de habilitarlo.
- **Fiel, editado o escrito paso a paso**: un replay nunca se edita (su pestaña explica por qué y ofrece
  guardarlo como `.bo`). Un `.bo` guardado de un replay es fiel a él, conserva todas las órdenes con lo
  que pasó con cada una, e indica que se editó desde el primer cambio; uno escrito a mano también lo
  dice.
- **Imprimir**: una hoja en blanco y negro que pone primero el suministro, la referencia que la
  mayoría puede cumplir, con el icono de cada elemento, su tecla (`Pylon (BP)`) y el tiempo del
  profesional como referencia, en las columnas que necesite (hasta tres), llenando la hoja A4 o Carta. Imprime lo que muestra el visor y se abre en el navegador
  para imprimir o guardar como PDF. Eliges de quién es el build order (un jugador, el oponente o los
  dos), hasta dónde (hasta un tiempo o los primeros pasos) y, desde la línea principal, si añadir sus
  variantes; dentro de una variante solo se imprime esa variante. Las
  teclas salen de la tabla de textos del propio juego ([docs/HOTKEYS.md](docs/HOTKEYS.md)).
- **Hasta dónde mostrar**: hasta cualquier tiempo (`m:ss`) o los primeros pasos de cada jugador, una
  cosa o la otra para que nunca se contradigan. La ficha de cada jugador dice cuántos pasos se ven.
- **Estudios**: un repertorio de build orders para tu raza, con una carpeta por enfrentamiento
  (carpetas reales en el disco). Crea uno, añade build orders (uno existente, uno nuevo o el de un
  replay), ábrelos desde el panel Estudio y comparte el
  estudio entero como un único archivo `.bosz` que cualquiera puede abrir en Build Order Studio.
- **Bases de datos de build orders**: el panel Base de datos muestra la base oficial
  ([buildorderbase](https://github.com/cketiel/buildorderbase)) y la tuya, agrupadas por raza y
  enfrentamiento, con búsqueda por nombre, alias o enfrentamiento y los counters de cada build order. La
  oficial se descarga y se actualiza solo cuando lo pides (se comprueba su suma SHA-256); lo que añades
  se marca como no oficial. Proponer build orders a la base oficial está en pausa por ahora.
- **Menús** de archivo, edición, estudio, base de datos, vista, idioma y ayuda; lo que no se puede
  hacer en ese momento aparece deshabilitado.
- **El aspecto del juego**: las tarjetas de unidades y edificios muestran el sprite HD del juego con el
  color del jugador, las investigaciones se dibujan en el amarillo de la consola con su nivel en la
  pastilla, y cada jugador puede tomar cualquiera de los 16 colores del juego (la bolita de color en la
  pestaña Pasos). Las razas se muestran con el icono de su trabajador.
- **Recuerda** el idioma, la carpeta de replays, la barra lateral y los archivos recientes entre
  sesiones.
- **Un solo ejecutable**, con los sprites, los mapas y sus distancias incluidos: sin instalador, sin runtime y sin DLL propias.
- **Rápido**: muestra un replay en menos de 100 ms, lo lee en alrededor de medio milisegundo y se
  desplaza con fluidez en todos los replays probados. Las cifras están en
  [docs/METRICS.md](docs/METRICS.md) (en inglés).
- **Multilenguaje**: inglés y español, y pronto más idiomas.

## Primeros pasos

Descarga el último `buildorderstudio-…-windows-x64.zip` de la página de
[Releases](https://github.com/cketiel/buildorderstudio/releases), descomprímelo y ejecuta `buildorderstudio.exe`, o
[compílalo desde el código fuente](#compilar-desde-el-código-fuente).

> [!NOTE]
> El ejecutable todavía no está firmado, así que Windows SmartScreen puede avisar la primera vez:
> elige **Más información → Ejecutar de todas formas**. Cada release indica su suma SHA-256.

Para usarlo basta con Windows 10 u 11 de 64 bits. No hay que instalar nada más.

## Uso

Build Order Studio se abre en una página de inicio, con el explorador a la izquierda mostrando la carpeta de
replays de StarCraft. Al seleccionar un replay se ven sus detalles (mapa, enfrentamiento, duración,
fecha y jugadores); con doble clic, `Intro` o **Abrir en el visor** se abre en una pestaña.
**Archivo → Cambiar la carpeta de replays…** muestra otra carpeta.

Para quedarte con el build order de un jugador, usa **Archivo → Guardar como…** (`Ctrl+Mayús+S`) y elige
el jugador: se guarda como archivo `.bo`, que se abre igual que un replay, desde el explorador, con
`Ctrl+O` o por la línea de comandos.

Un `.bo` se abre con el editor a la derecha (`F4` lo oculta o lo muestra). Haz clic en una tarjeta para
seleccionar su paso, cambia su momento (`m:ss`) o escribe una nota, añade pasos desde la paleta y pulsa
`Ctrl+S` para guardar. `Ctrl+N` empieza un build order vacío: elige la raza y añade sus pasos uno a uno.

También puedes pulsar `Ctrl+O` para abrir un replay o un mapa (`.scx`, `.scm`) de cualquier sitio, arrastrar archivos a la ventana,
usar **Abrir con…** desde el Explorador de archivos o pasarlos en la línea de comandos:

```powershell
buildorderstudio.exe "C:\Replays\partida.rep"
```

### Teclado y ratón

| Acción | Atajo |
| --- | --- |
| Cambiar entre la vista común y la separada | `V` |
| Línea de tiempo vertical u horizontal | `O` |
| Mostrar u ocultar trabajadores, unidades, edificios, investigación | `W`, `U`, `B`, `R` |
| Mostrar las órdenes canceladas, los intentos fallidos | `C`, `F` |
| Mostrar las duraciones | `D` |
| Límite de tiempo (4, 6, 8, 10 o 15 minutos) | `T` |
| Mostrar u ocultar un jugador | `1`–`8` |
| Dejar solo ese filtro o jugador | `Ctrl` + clic |
| Zoom | `Ctrl` + rueda, `+`, `-`, `0` |
| Desplazarse | Rueda, flechas, `RePág`, `AvPág`, `Inicio`, `Fin` |
| Abrir un replay, un build order o un mapa, cerrar su pestaña | `Ctrl+O`, `Ctrl+W` |
| Guardar el build order de un jugador como `.bo` | `Ctrl+Mayús+S` |
| Nuevo build order, guardarlo | `Ctrl+N`, `Ctrl+S` |
| Deshacer, rehacer | `Ctrl+Z`, `Ctrl+Y` |
| Borrar el paso seleccionado, quitar la selección | `Supr`, `Esc` |
| Mostrar u ocultar el editor del build order | `F4` |
| Pestaña siguiente o anterior | `Ctrl+Tab`, `Ctrl+Mayús+Tab` |
| Mostrar u ocultar el explorador | `Ctrl+B` |
| Moverse por el explorador, abrir el archivo | Flechas, `Intro` (o doble clic) |
| Actualizar el explorador | `F5` |
| Abrir los menús | `F10`, `Alt` + la letra del menú |
| Lista de atajos | `F1` |

### Idioma

La interfaz usa el idioma de Windows si está disponible y, si no, el inglés. El menú **Idioma** lo
cambia en cualquier momento. Para elegirlo al arrancar:

```powershell
buildorderstudio.exe --lang es "C:\Replays\partida.rep"
```

| Código | Idioma |
| --- | --- |
| `en` | English (por defecto) |
| `es` | Español |

## El formato `.bo`

Un archivo `.bo` guarda un build order como texto simple (UTF-8). Se puede leer y editar con cualquier editor de texto,
comparar entre versiones y enviar en un mensaje. Este muestra sus partes principales:

```text
BuildOrderStudio build-order 2
origin = edited
title = 2 Gate Zealot
race = Protoss
matchup = PvZ
player = Protoss X
map = Fighting Spirit
tags = temprano, agresivo
notes = Presiona antes de que termine la natural.

[steps]
# time  frame  supply  item  | note
0:50    1197   8/9     Pylon @at(main)
1:20    1916   9/17    Scouting
1:22    1954   9/17    Gateway @at(main)
1:47    2566   11/17   Gateway @at(main)
2:03    2941   12/17   Zealot @done(Gateway)  | El primer Zealot, a la natural
2:13    3190   14/17   Zealot [cancelled 3300]

[variation 1 "vs 9 Pool" from 4]
trigger = 1:30 | Se ve la Spawning Pool con 9 de suministro
1:47    2566   11/17   Forge @at(natural)
```

| Parte | Qué contiene |
| --- | --- |
| Primera línea | El nombre del formato y su versión |
| Cabecera | Una `clave = valor` por línea. `origin` dice si el build order es fiel a un replay (`replay`), se cambió después (`edited`) o se escribió a mano (`scratch`) |
| `[steps]` | Los pasos, uno por línea: tiempo, frame, suministro usado y disponible, elemento y, tras una `\|`, una nota opcional |
| `[opponent-steps]` | Los pasos del otro jugador, cuando el archivo guarda los dos |
| `[flights]`, `[opponent-flights]` | Los edificios terran que despegaron y aterrizaron |
| `[variation …]` | Otra línea de juego: su número, su nombre y el paso del que sale, con lo que se ve del rival en `trigger` |
| `[help es]` | La explicación del build order en Markdown, una sección por idioma |

El `frame` es el momento exacto del paso; el tiempo que lo acompaña es para las personas y se vuelve a escribir cada vez que
se guarda. Tras el elemento pueden ir otros detalles:

| Marca | Significado |
| --- | --- |
| `@done(Gateway)`, `@pct(50 Lair)`, `@gas(100)`, `@min(300)` | Lo que espera el paso: algo terminado o a la mitad, o una cantidad de gas o de minerales |
| `@at(natural)` | Dónde va el edificio, con palabras que valen en cualquier mapa |
| `@tile(8,37)`, `@rally(1184,3300)` | La casilla exacta de un edificio y el punto de reunión de una unidad, guardados de un replay |
| `[cancelled 3300]`, `[lost 14520]`, `[supply blocked]`… | Lo que pasó con esa orden en la partida |

El formato ha crecido sin dejar atrás los archivos antiguos. La **versión 1** tiene los pasos, los dos jugadores, las
variantes y la ayuda; la **versión 2** añade los lugares, las casillas y los puntos de reunión. Build Order Studio lee las
dos y escribe la más antigua en la que cabe todo lo que tiene el archivo. También conserva las claves y secciones que no
conoce, así que no se pierde nada al guardar.

[docs/FILE-FORMATS.md](docs/FILE-FORMATS.md) (en inglés) tiene la referencia completa, junto con los estudios (`.bos`) y las
propuestas (`.bop`).

## Cómo funciona

Un replay no guarda lo que pasó en la partida, solo los comandos que dio cada jugador. Build Order Studio lee
esos comandos y descarta los que el juego habría rechazado, con heurísticas ligeras:

- colas de producción llenas;
- falta de larvas;
- falta de suministro;
- colocaciones repetidas;
- órdenes canceladas después (se conservan, marcadas);
- edificios colocados otra vez en el mismo sitio (el primero se perdió);
- órdenes que rompen el árbol tecnológico (los requisitos de BWAPI, en `crates/replay/src/tech.rs`).

No se simula la partida, así que el suministro y el fin de cada orden son **estimaciones**, exactas en
el tramo temprano. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (en inglés) describe el lector, el
dibujo y las decisiones de diseño.

## Compilar desde el código fuente

### Requisitos

| Herramienta | Versión | Para qué |
| --- | --- | --- |
| Windows | 10 u 11, 64 bits | Plataforma de destino |
| [Rust](https://rustup.rs) (con `rustup`) | 1.88 o posterior | Compilador, Cargo, Clippy y rustfmt |
| [Build Tools de Visual Studio](https://visualstudio.microsoft.com/visual-cpp-build-tools/) | 2019 o posterior | Enlazador de MSVC y SDK de Windows (carga de trabajo **Desarrollo para el escritorio con C++**) |
| [Git](https://git-scm.com) | Cualquiera reciente | Clonar el repositorio |

Con [winget](https://learn.microsoft.com/windows/package-manager/winget/), desde una terminal:

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Git.Git
```

### Compilar y ejecutar

```powershell
git clone https://github.com/cketiel/buildorderstudio.git
cd buildorderstudio
cargo build --release
.\target\release\buildorderstudio.exe
```

El perfil `release` está ajustado para tamaño y velocidad (LTO, una sola unidad de generación de código,
`panic = "abort"` y símbolos eliminados). Para el trabajo diario, `cargo run` compila una versión de
depuración con símbolos.

### Comprobaciones

Son las mismas que ejecuta la integración continua en cada push y pull request:

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Herramientas de desarrollo

Estas son las herramientas con las que se desarrolla Build Order Studio. Ninguna es obligatoria aparte de los
requisitos de compilación, pero facilitan mucho leer, depurar y medir el código.

| Para qué | Herramienta | Notas |
| --- | --- | --- |
| Editor | [Visual Studio Code](https://code.visualstudio.com) con [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) | La configuración más habitual en Rust. El repositorio recomienda sus extensiones al abrirlo (`.vscode/extensions.json`). |
| IDE alternativo | [RustRover](https://www.jetbrains.com/rust/) | El IDE de Rust de JetBrains, gratis para uso no comercial. |
| Leer el código | rust-analyzer, `cargo doc --open` | Ir a la definición, ver los tipos inferidos, buscar referencias. `cargo doc` convierte los comentarios `///` en documentación HTML. |
| Depurar | [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb) o [C/C++](https://marketplace.visualstudio.com/items?itemName=ms-vscode.cpptools) (`cppvsdbg`) en VS Code; [Visual Studio](https://visualstudio.microsoft.com); [WinDbg](https://learn.microsoft.com/windows-hardware/drivers/debugger/) | Con la cadena de herramientas de MSVC, el depurador de Visual Studio es el más cómodo para código Win32. Las compilaciones de depuración incluyen símbolos `.pdb`. |
| Análisis y formato | Clippy, rustfmt | El estilo está fijado en `rustfmt.toml` y `.editorconfig`. |
| Depurar gráficos | [PIX on Windows](https://devblogs.microsoft.com/pix/), capa de depuración de Direct3D | Capturas de fotogramas del trabajo de Direct2D y Direct3D. |
| Medir el rendimiento | [Windows Performance Recorder/Analyzer](https://learn.microsoft.com/windows-hardware/test/wpt/), [Superluminal](https://superluminal.eu) | Tiempo de CPU por función y por fotograma. `scripts\bench-render.ps1` mide los tiempos de cada fotograma. |
| Tamaño del ejecutable | [`cargo bloat`](https://github.com/RazrFalcon/cargo-bloat) | Qué ocupa espacio en el ejecutable. |
| Ventanas y mensajes | Spy++ (viene con Visual Studio), [Process Explorer](https://learn.microsoft.com/sysinternals/downloads/process-explorer) | Inspeccionar la ventana, sus mensajes y sus recursos. |
| Referencia de la API | [Microsoft Learn](https://learn.microsoft.com/windows/win32/), [docs.rs/windows](https://docs.rs/windows) | El crate `windows` usa los mismos nombres que la API en C. |
| Inspeccionar replays | [screp](https://github.com/icza/screp) (opcional) | Solo para regenerar la salida de referencia de los tests. |

## Estructura del proyecto

```
buildorderstudio/
├─ crates/
│  ├─ replay/            Lector de replays y extracción del build order (sin dependencias de Windows)
│  ├─ buildorder/        Archivos de build order, estudios, propuestas, recálculo de tiempos y correcciones
│  ├─ buildorder-store/  Build orders en disco: bases de datos, carpetas de estudios, identificación de replays
│  ├─ engine/            Simulador del juego, en desarrollo
│  ├─ maps/              Mapas conocidos: cómo reconocerlos, sus fichas, su terreno y las distancias medidas
│  ├─ players/           Jugadores conocidos y sus cuentas, rankings y partidas recientes
│  ├─ sc-data/           Lector de los archivos del propio juego, para las herramientas de desarrollo
│  └─ support/           Utilidades: zip, SHA-256, JSON, fusión de texto, plantillas de mensajes
├─ app/               Aplicación de Windows: Win32 + Direct2D + DirectWrite
│  ├─ build.rs        Icono, información de versión y manifiesto incrustados en el ejecutable
│  └─ src/            app, platform (ventana, gráficos, diálogos, red), ui, document, services, i18n
├─ assets/            Icono de la aplicación, atlas de iconos de las unidades, sprites y banderas
├─ docs/              Manual, arquitectura, formatos de archivo, mapas, notas del motor, guía de Rust, mediciones y capturas
├─ worker/            Servicio de claves para colaboradores sin cuenta de GitHub
├─ scripts/           Generación de recursos, mediciones y capturas (PowerShell y Python)
├─ .github/           Integración continua, releases y plantillas de issues
└─ tests/             Corpus de prueba, descargado en local (sin versionar)
```

El lector incluye herramientas de línea de comandos útiles para depurar:

```powershell
cargo run --release -p replay --example build -- tests\corpus\scr121_1v1_pvz_polypoid.rep --all
cargo run --release -p replay --example header -- tests\corpus\scr121_1v1_pvz_polypoid.rep
```

### Scripts

| Script | Qué hace |
| --- | --- |
| `scripts\fetch-corpus.ps1` | Descarga los replays de prueba de sus fuentes originales |
| `scripts\measure.ps1` | Mide el tamaño, el arranque, la memoria y la lectura de replays |
| `scripts\bench-render.ps1` | Mide los fotogramas por segundo recorriendo todo el corpus |
| `scripts\capture-window.ps1` | Abre un replay (o la página de inicio) y guarda una captura de la ventana |
| `scripts\make-icons.ps1` | Regenera el atlas de iconos y `app/src/ui/icon_map.rs` |
| `scripts/make-flags.py` | Reúne las banderas de `assets/flags` en el archivo que lleva el ejecutable |
| `scripts/match-icon.py` | Adapta una imagen al estilo de los iconos del juego (necesita Pillow; ver docs/ICONS.md) |
| `scripts\make-app-icon.ps1` | Dibuja el icono de la aplicación |
| `scripts\make-reference.ps1` | Regenera la salida de referencia de screp para los tests |

## Pruebas

`cargo test --workspace` ejecuta:

- **tests diferenciales** que comparan la cabecera y cada comando con la salida de
  [screp](https://github.com/icza/screp) en 31 replays de todos los formatos y con muchos casos límite;
- **tests de invariantes** del build order y de la disposición de la línea de tiempo en todo el corpus;
- **tests unitarios** de la descompresión, la decodificación de texto, las heurísticas y las
  traducciones.

Los replays de prueba no se guardan en el repositorio. Antes de ejecutar los tests hay que descargarlos
de sus fuentes originales y generar la salida de referencia; sin ellos, los tests que los necesitan se
saltan:

```powershell
scripts\fetch-corpus.ps1      # descarga los replays y comprueba su SHA-256
scripts\make-reference.ps1    # necesita screp en el PATH
cargo test --workspace
```

[docs/CORPUS.md](docs/CORPUS.md) (en inglés) detalla qué cubre cada replay y de dónde procede.

## Hoja de ruta

- [x] Lector de replays de todas las versiones, de 1.08 a Remastered 1.21+
- [x] Vistas común y separada, filtros, zoom y detalle de las órdenes
- [x] Línea de tiempo horizontal, momentos exactos en el eje, rejilla de minutos y duraciones
- [x] Estructura de menús para build orders, estudios, impresión e idioma
- [x] Interfaz en inglés y español, con menú de idioma
- [ ] Interfaz y README en coreano
- [x] Espacio de trabajo: explorador de archivos, detalles del replay seleccionado, pestañas y página de inicio
- [x] Recordar el idioma, la carpeta de replays y la barra lateral entre sesiones
- [ ] Recordar la configuración de la vista entre sesiones
- [ ] Nombres de unidades y mejoras traducidos
- [x] Versiones ya compiladas
- [x] Guardar y abrir build orders en el formato propio `.bo`
- [x] Editar build orders y crearlos desde cero
- [x] Vista de impresión
- [ ] Vista previa de impresión dentro de la app (hoy imprime el navegador)
- [x] Estudios: repertorios de build orders organizados por raza y enfrentamiento, compartidos como `.bosz`
- [x] Bases de datos de build orders: la oficial (descargada de GitHub) y la tuya
- [ ] Búsqueda inteligente de replays para crear un repertorio a partir de un conjunto de replays
- [ ] Búsqueda de jugadores en Battle.net, ShieldBattery y Liquipedia
- [x] Árboles de variantes de build orders (variantes con lo que se ve del rival, y **Recalcular tiempos**)
- [x] Claves de la base en el panel del editor, comprobadas al guardarlas, con sugerencias de ids al escribir y el Débil vs calculado a partir de los demás build orders
- [x] Páginas de ayuda abiertas desde el menú Base de datos
- [x] Pestaña de ayuda con vista previa en el panel del editor
- [x] Identificador de replays (`--identify`, o Base de datos → Identificar replays…)
- [x] Sugerencias de corrección a partir de replays (`--suggest`, o Base de datos → Sugerir correcciones a partir de replays…)
- [x] Propuestas a la base oficial como pull requests de GitHub, iniciando sesión desde la app
- [x] Propuestas con clave para quien no tiene cuenta de GitHub (servicio de claves en `worker/`)
- [x] Mapas, controles, exploración, partidas profesionales y créditos en el panel del editor
- [x] Tiempos de viaje en los mapas de ladder de la temporada: de main a main, de natural a natural y de main a natural, por unidad (`--map-times`, ver [MAPS.md](docs/MAPS.md))
- [x] Sección Mapa en el visor de replays: posiciones de salida, orden de exploración, el explorador del replay frente al camino directo, de dónde viene el explorador rival, tiempos de ataque
- [x] Minimapa en la sección Mapa, en cualquier mapa: posiciones de salida y, en los mapas con rutas registradas, los caminos de los exploradores
- [x] Un build order sobre el mapa que elijas: tiempos de exploración y de llegada, y edificios por lugar
- [x] El mapa grande: cada edificio en su casilla exacta, con los gráficos del juego instalado, barra de tiempo y al lado de la línea de tiempo
- [x] Distancias desde cualquier posición de inicio a cada main y natural, para cualquier unidad, en 125 mapas, con las unidades en su punto de reunión
- [x] Abrir archivos de mapa (`.scx`, `.scm`) para ver el mapa y sus distancias
- [x] Espacio Mapas: galería y tabla de los mapas conocidos, cada uno con sus distancias y su información, y la descarga de los del ladder
- [x] Espacio Jugadores: rankings, fichas con todos los nicks y las últimas partidas con sus replays
- [ ] Analizador de mapas: calcular en la aplicación las rutas terrestres de cualquier mapa
- [x] Editar el árbol de variantes desde el menú Edición: añadir, mover el punto de salida, promover, borrar
- [x] Editar los pasos de una variante en su propia columna
- [x] Cambiar un id en todas partes desde el panel del editor
- [ ] Referencias a partidas profesionales en cada variante
- [ ] Guía de estrategias basada en build orders
- [x] Colas de producción: cuándo se encargó cada orden y cuándo empezó de verdad
- [ ] Analizador de replays: qué build order se intentó, los errores con su tiempo, una precisión y un ELO aproximado
- [ ] Modo entrenador: analizar los últimos replays de un jugador, sugerir build orders y las habilidades a mejorar
- [ ] Simulación del árbol de variantes en la línea de tiempo, con minerales, gas, suministro y colas
- [x] Base del motor del juego: los replays se reproducen frame a frame, con la recolección simulada y las etiquetas exactas de las unidades
- [ ] Simulador propio del motor del juego en Rust: tiempos exactos en los replays, en lugar de las estimaciones de hoy

La hoja de ruta marca una dirección, no un compromiso: puede cambiar a medida que madure el diseño.

Las ideas y peticiones son bienvenidas en los [issues](https://github.com/cketiel/buildorderstudio/issues).

## Cómo contribuir

Se agradecen las contribuciones: errores, replays que se leen mal, traducciones y código. Lee antes
[CONTRIBUTING.md](CONTRIBUTING.md) (en inglés), donde se explican el flujo de trabajo, las convenciones
del código y cómo añadir un idioma.

Los build orders de la base oficial, [Build Order Base](https://github.com/cketiel/buildorderbase),
siguen su propia guía. Sin cuenta de GitHub, empaqueta los archivos cambiados en un archivo de propuesta
(**Base de datos → Exportar propuesta…** o `buildorderstudio --export-proposal`, ver [FILE-FORMATS.md](docs/FILE-FORMATS.md)) y envíalo a los
mantenedores. Los mantenedores lo importan con `--import-proposal`, cambian un id en todas partes con
`--rename-id` y ven la ayuda que falta con `--missing-help`. `--identify <carpeta> --db <raíz>` dice qué
build order y qué línea siguió cada jugador de una carpeta de replays (`--csv` para una hoja de cálculo), y
`--suggest <carpeta> --db <raíz> --build <id>` propone correcciones a una línea respaldadas por esos replays.
`--map-times <archivo.rep>` muestra los tiempos de viaje medidos en el mapa en que se jugó un replay. En la
app, esos tiempos aparecen en la sección **Mapa** del panel de un replay.

## Agradecimientos

### Código propio, con pocas dependencias bien delimitadas

Todo lo específico de StarCraft (leer el formato de replay, decodificar los comandos, extraer el build
order, la línea de tiempo y toda la interfaz) está escrito desde cero en este repositorio. Solo se usan
tres crates, para tareas que no tienen nada que ver con StarCraft:

| Crate | Para qué |
| --- | --- |
| [`miniz_oxide`](https://crates.io/crates/miniz_oxide) | Descompresión zlib (replays de Remastered, atlas de iconos y colores del minimapa) |
| [`explode`](https://crates.io/crates/explode) | Descompresión PKWARE DCL (replays clásicos) |
| [`windows`](https://crates.io/crates/windows) | Enlaces oficiales de Microsoft a la API de Windows (Win32, Direct2D, DirectWrite) |

### Referencias

Estos proyectos se consultaron como **documentación**. Build Order Studio no contiene su código, sus
librerías ni sus ejecutables:

- **[BWAPI](https://github.com/bwapi/bwapi)**: referencia de los datos del juego, como el coste, el
  tiempo de construcción, el suministro y los requisitos de unidades, edificios, tecnologías y mejoras.
  Esos valores se transcribieron a tablas propias; Build Order Studio no usa las DLL de BWAPI ni se enlaza con
  él de ninguna forma.
- **[screp](https://github.com/icza/screp)**: referencia del formato de los replays y de la tabla de
  comandos, que sirvió de guía para escribir nuestro propio lector. El ejecutable de screp solo se usa
  durante el desarrollo, de forma opcional, para generar la salida de referencia con la que se comparan
  nuestros tests. No forma parte de la aplicación.

### Replays de prueba

Los replays de prueba proceden de los repositorios públicos de
[broodrep](https://github.com/ShieldBattery/broodrep), [jssuh](https://github.com/ShieldBattery/jssuh),
[screp](https://github.com/icza/screp), [bw-engine](https://github.com/broodwar-live/bw-engine),
[headless-bwsim](https://github.com/Gooseheaded/headless-bwsim) y
[lmnst/starcraft-replays](https://github.com/lmnst/starcraft-replays), además de dos del autor.
No se redistribuyen: `scripts\fetch-corpus.ps1` los descarga de esos repositorios, y
[docs/CORPUS.md](docs/CORPUS.md) indica el origen exacto de cada archivo.

## Licencia

Build Order Studio se publica con la [licencia MIT](LICENSE).

> [!IMPORTANT]
> StarCraft, Brood War y los iconos de sus unidades son marcas y propiedad de Blizzard Entertainment.
> Este proyecto no está afiliado a Blizzard Entertainment ni cuenta con su respaldo.
