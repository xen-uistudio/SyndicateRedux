<!--
SPDX-FileCopyrightText: 2026 Patrick Pohl
SPDX-License-Identifier: GPL-3.0-only
-->
# Syndicate Redux

[English](README.md) · **Deutsch**

> [!IMPORTANT]
> **Inoffizielles Fanprojekt.** *Syndicate Wars* samt Namen und Markenrechten gehört **Electronic Arts Inc.** oder den jeweiligen
> Rechteinhabern. Dieses Projekt steht in keiner Verbindung zu Electronic Arts oder GOG, wird von ihnen weder unterstützt noch
> gebilligt und enthält keine Dateien des Originalspiels. Siehe [Haftungsausschluss](#haftungsausschluss-und-rechte-am-original).

Inoffizielle Modernisierung von *Syndicate Wars* (1996) für heutige Rechner, in Rust mit einem Tauri-Launcher. DOSBox braucht es
nicht: Das Programm enthält einen eigenen kleinen PC, der die originale `MAIN.EXE` ausführt, und zeigt das Spiel im selben Fenster
wie den Launcher.

![Syndicate Redux im Einsatz](docs/images/de/mission.jpg)

**Die Idee:** das Spiel so weit wie möglich modernisieren, ohne die Originaldateien auf der Festplatte zu ändern oder
mitzuliefern. Grafik, HUD, Menüs und Steuerung werden beim Spielen verbessert.

**Neu hier?** Die [bebilderte Anleitung](docs/HOWTO.de.md) führt dich zum ersten Einsatz und erklärt alles, was neu ist.

## Du brauchst das Spiel von GOG

> [!NOTE]
> **Hier gibt es das Spiel: [Syndicate Wars bei GOG](https://www.gog.com/en/game/syndicate_wars).**
> Getestet haben wir die Spieldaten **ausschließlich mit der GOG-Version**, weil uns keine andere zur Verfügung steht. Der Launcher erkennt das Spiel an der `MAIN.EXE` dieser Fassung
> und nimmt keinen Ordner mit einer anderen an, etwa von der originalen CD.

Das ist nur ein Hinweis, wo du das Spiel legal kaufen kannst; das Projekt steht in keiner Verbindung zu GOG.

## Verbessert oder wie 1996

| Verbessert | Wie 1996 |
|---|---|
| ![Neue Grafik-Engine und neues HUD](docs/images/de/mission.jpg) | ![Das originale Aussehen](docs/images/de/like-1996.jpg) |

- **Grafik:** eigene Engine auf der Grafikkarte in der Auflösung des Fensters, mit Schatten, weit scheinenden Lichtern, Nebel und nassen Straßen; jede Option einzeln einstellbar
- **Breitbild:** bis 2,4:1 im Einsatz, und hinaus geht es doppelt so weit
- **Bildrate:** bis 120 Bilder je Sekunde; das Spieltempo bleibt gleich
- **HUD:** Agenten mit Herzmonitor, Waffenliste, neu gezeichneter Sucher, Name und Bild von Dingen am Boden
- **Menüs:** eigene Ansichten für Auftrag, Weltkarte, Kältekammern, Ausrüstung und Forschung, mit den Filmen des Originals
- **Steuerung:** jede Taste ist änderbar, Befehle für die Gruppe, Klicks treffen den Boden genau unter dem Mauszeiger
- **Neue Möglichkeiten:** Hinweise an jedem Ziel, was zu tun ist, im Einsatz schnell speichern, durchscheinende Häuser vor Agenten, Überzeugte steuern,
  scharfer Sprengstoff blinkt, Mission neu starten, Cheats

| Kältekammern | Ausrüstung |
|---|---|
| ![Kältekammern](docs/images/de/cryo.jpg) | ![Ausrüstung](docs/images/de/equipment.jpg) |

![Ein Haus vor den Agenten wird durchscheinend](docs/images/de/see-through.jpg)

Ein Haus, das deine Agenten verdeckt, wird durchscheinend; nur seine Kanten bleiben stehen.

![Ein Strich führt vom Ziel zur Aufschrift „Ziel eliminieren“](docs/images/de/hints.jpg)

An jedem Ziel steht, was zu tun ist: eliminieren, überzeugen, bergen, beschützen, zum Zielpunkt bringen.

Grafik-Engine, Schatten, Nebel, Breitbild, durchscheinende Häuser, Hinweise, HUD und Menüs lassen sich einzeln abschalten.

## Loslegen

1. [Syndicate Wars von GOG](https://www.gog.com/en/game/syndicate_wars) installieren.
2. Das ZIP aus den [Releases](https://github.com/xen-uistudio/SyndicateRedux/releases) laden und entpacken. Das Programm ist nicht signiert, daher kann Windows beim ersten Start
   warnen. Für macOS gibt es noch keinen Download, dort musst du es selbst bauen ([siehe unten](#bauen-und-starten)).
3. Den entpackten Ordner dorthin legen, wo er bleiben soll, und `SyndicateRedux.exe` starten. Es sucht das Spiel an den üblichen Orten;
   sonst wählst du den Ordner selbst. Einmal auf „Spieldaten kopieren“ klicken, dann auf „Spielen“.

Der Launcher kopiert die Spieldaten, knapp 1 GB, in den Ordner `gamedata` neben `SyndicateRedux.exe`. Deine GOG-Installation bleibt
unverändert. Auch Spielstände, Einstellungen und ein Protokoll liegen dort. Für ein Update entpackst du die neue Version über die alte
und behältst `gamedata`. Unter „Speicherort“ kannst du auf die Anwendungsdaten deines Kontos umstellen,
`%LOCALAPPDATA%\syndicateredux.launcher` (Windows) oder `~/Library/Application Support/syndicateredux.launcher` (macOS); Vorhandenes zieht mit
um. Dort landen die Daten auch, wenn sich der Ordner des Programms nicht beschreiben lässt oder du es direkt aus der ZIP startest. Der
Zwischenspeicher des Fensters bleibt immer dort. Spielstände aus Version 0.1.0 ziehen von selbst nach `gamedata` um.

Den Launcher und unsere Menüs gibt es auf Deutsch und Englisch, das Spiel selbst in allen Sprachen der GOG-Fassung: Englisch,
Deutsch, Französisch, Italienisch, Spanisch und Schwedisch.

## Stand

Das ist eine frühe Fassung, geprüft nur unter Windows 11 und nur mit der GOG-Version.

| | |
|---|---|
| Menüs, Besprechung und Beginn der ersten Mission in allen sechs Sprachen; Speichern und Laden; Spielstände beider Kampagnen | geprüft |
| HUD, Grafik-Engine, Breitbild, Zwischenbilder, Schnellspeichern, durchscheinende Häuser, Steuern von Überzeugten, Cheats | in einer bis drei Missionen geprüft; Regen nur simuliert |
| Korrektur am Original: Überzeugte, die ausgeschaltet werden sollen, gelten als erledigt, auch der Saboteur bei der Kirche | in zwei Missionen geprüft |
| Effekte, Sprache, CD-Musik, FM-Musik | werden erzeugt; Lautstärken noch nicht mit dem Original verglichen |
| Spätere Missionen, ganze Kampagnen | noch nicht geprüft |
| macOS | nur der Quelltext geprüft; dort noch nicht gebaut oder ausgeführt |
| Spiele über Netzwerk und Modem, Joystick | nicht vorhanden |

## Bauen und starten

Nötig ist [Rust](https://rustup.rs), unter Windows dazu die C++-Buildtools von Visual Studio, am Mac die Xcode Command Line Tools.
npm oder tauri-cli braucht es nicht.

```
cargo build --release -p syndicateredux
```

Das Programm liegt dann in `target/release/SyndicateRedux`. Unter Windows nutzt es WebView2, das zu Windows 11 gehört.

Tests, die keine Spieldateien brauchen:

```
cargo test -p swcore
cargo test -p swcore --target i686-pc-windows-msvc
```

Der zweite Aufruf vergleicht den Interpreter zusätzlich mit dem echten Prozessor, an Millionen zufälliger
Befehle.

Das Spiel ohne Fenster ausführen und Bilder schreiben, etwa zum Prüfen von Änderungen:

```
cargo run --release -p swcore --example headless -- <SWARS-Ordner> <Ausgabeordner> <Sekunden> "<Eingaben>"
```

## Wie es funktioniert

Ein eigener Interpreter führt den originalen 32-Bit-Code der `MAIN.EXE` aus und ersetzt DOS, Grafikkarte, Ton und CD. An bekannten
Adressen greift der Launcher ein: Er liest, was das Spiel zeigen will, zeichnet es neu und gibt deine Befehle zurück. Regeln, Preise
und Spielstände bleiben die des Originals.

| Ordner | Inhalt |
|---|---|
| `core` | der PC: Prozessor (`cpu`, `fpu`), Programmlader (`le`), DOS, Bild, Maus, CD (`machine`), Schnellspeichern (`machine/snapshot`), Dateien (`files`), Ersatz für die Tonbibliothek von Miles (`ail`), FM-Musik (`fm`), Werte für das HUD (`hud`), Inhalt der originalen Menüs (`menu`), eigene Menüs außerhalb der Einsätze (`desk`), was das Fenster selbst zeichnet (`view`), Zwischenbilder (`paint`), eigene Fassungen der langsamsten Schritte (`quick`), Zeichnungen für die Grafikkarte (`record`), ihr Ort in der Stadt und die Lichter (`space`), Sucher (`radar`), Missionsziele (`goal`), Cheats (`cheat`) |
| `src-tauri` | das Programm des Launchers: Einstellungen, Suche und Kopie des Spiels, Tonausgabe, das laufende Spiel |
| `ui` | die Oberfläche in reinem HTML, CSS und JavaScript; die Grafik-Engine ist `engine.js`, die Menüs außerhalb der Einsätze sind `desk.js`, die Filme darin `film.js` |
| `docs` | Anleitung und Bilder |
| `third_party` | Lizenzen der Rust-Bibliotheken |

## Dank

Viele Adressen und Namen im Inneren des Spiels sind dank [syndwarsfx](https://github.com/swfans/syndwarsfx) von **Unavowed, Gynvael
Coldwind, mefistotelis** und den weiteren Beteiligten bekannt. Wir nutzen das Projekt zum Nachschlagen; Code wurde nicht übernommen.
Wer lieber eine Portierung des Spiels selbst statt eines nachgebildeten PCs möchte, ist dort richtig.

## Haftungsausschluss und Rechte am Original

**Rechte.** *Syndicate Wars* wurde von **Bullfrog Productions** entwickelt und 1996 von **Electronic Arts** veröffentlicht. Alle
Rechte am Original, darunter der Name „Syndicate Wars“, Marken, Logos, Urheberrecht, Grafik, Ton, Musik, Videos und Programmcode,
liegen bei Electronic Arts Inc. oder den jeweiligen Rechteinhabern. Dieses Projekt erhebt darauf keinerlei Anspruch. Der Name des
Originals steht hier nur, um zu sagen, mit welchem Spiel dieses Programm funktioniert.

**Keine Verbindung.** Das ist ein inoffizielles Fanprojekt. Es steht in keiner Verbindung zu Electronic Arts, GOG oder anderen
Rechteinhabern und wird von ihnen weder unterstützt noch gebilligt oder gefördert. Alle übrigen Namen und Marken gehören ihren
Inhabern.

**Keine Spielinhalte.** Weder dieses Repository noch ein Release enthält Dateien des Originalspiels. Nötig ist eine eigene,
rechtmäßig erworbene Kopie. Bitte hier nicht nach Spieldateien fragen und keine weitergeben.

**Bilder.** Die auf den Bildern sichtbare Spielgrafik gehört den Rechteinhabern. Die Bilder zeigen nur, wie Syndicate Redux
funktioniert, und fallen nicht unter dessen Lizenz.

**Keine Gewähr.** Das Programm wird so bereitgestellt, wie es ist, ohne jede Gewährleistung, und die Nutzung erfolgt auf eigene
Gefahr. Soweit gesetzlich zulässig, haftet der Autor nicht für Schäden, etwa verlorene Spielstände. Es gelten die Abschnitte 15
bis 17 der [GPLv3](LICENSE).

**Für Rechteinhaber.** Wenn etwas hier deine Rechte verletzt, eröffne bitte ein [Issue](../../issues). Wir kümmern uns zeitnah
darum.

## Lizenz

Copyright (C) 2026 Patrick Pohl

Syndicate Redux gibt es unter zwei Lizenzen, siehe [LICENSING.md](LICENSING.md) (englisch):

- **[GPLv3](LICENSE)** für alle, kostenlos: benutzen, ändern, weitergeben. Wer eine Fassung weitergibt, muss auch ihren
  Quellcode unter der GPLv3 bereitstellen.
- **[Kommerzielle Lizenz](COMMERCIAL.md#kommerzielle-lizenz)** nach Vereinbarung, zum Beispiel für eine Veröffentlichung ohne
  Quellcode auf Steam oder GOG.

Beide gelten nicht für das Originalspiel: Seine Dateien, auch `MAIN.EXE` und das CD-Abbild `game.gog`, gehören nicht in dieses
Repository und nicht in ein Release. Wer das fertige Programm weitergibt, legt `LICENSE`, `LICENSING.md` und den Ordner
`third_party` dazu und nennt, wo der Quellcode steht. Für Beiträge gilt [CONTRIBUTING.md](CONTRIBUTING.md).
