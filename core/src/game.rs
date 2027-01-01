// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
//! Stellen in MAIN.EXE, die wir kennen. Alle Adressen gelten nach dem Verschieben um 0x400000.
//! Welche Funktion was tut, ist zum Teil bei syndwarsfx (github.com/swfans/syndwarsfx) nachgelesen.

/// Prüfsumme der Fassung, zu der die Adressen gehören (GOG, englisch und europäisch).
pub const SIZE: usize = 1_741_642;
/// Zeigt ein fertiges Bild im Menü.
pub const SWAP: u32 = 0x4bbc50;
/// Zeigt ein fertiges Bild im Einsatz.
pub const SWAP_MISSION: u32 = 0x4edb44;
/// Lage des Mauszeigers und wie viele Mausschritte ein Bildpunkt sind.
pub const MOUSE: u32 = 0x5e2ea4;
pub const MOUSE_RATIO: u32 = 0x5e40ac;
/// Breite und Höhe des Bilds.
pub const SCREEN: u32 = 0x5e2e74;
/// Zeiger auf den Bildpuffer, in den das Spiel malt.
pub const WSCREEN: u32 = 0x5e2e58;
/// Zeiger auf das Bild des Mauszeigers.
pub const POINTER: u32 = 0x5e2e68;
/// Versatz des Zeigerbilds zur Mausstelle (X, Y).
pub const POINTER_SPOT: u32 = 0x5e40b4;
/// Zeiger auf den Hintergrund der Menüs.
pub const BACKGROUND: u32 = 0x5c4a78;
/// Malt die Zeichenliste eines Menüs: Anfang, vor jedem Eintrag (in EBP), nach eigenen Funktionen, Ende.
pub const LIST: u32 = 0x4b7afc;
pub const LIST_ITEM: u32 = 0x4b7f7e;
pub const LIST_PAINTED: u32 = 0x4b7e9e;
pub const LIST_END: u32 = 0x4b7f9e;
/// Stelle, von der die Laser ausgehen (X, Y).
pub const PROJECTOR: u32 = 0x5553d0;
/// Malen ein Bild aus einer Tabelle (X, Y, Eintrag in EAX, EDX, EBX), die zweite in einer Farbe (ECX).
pub const SPRITE: u32 = 0x4e5b00;
pub const SPRITE_COLOUR: u32 = 0x4e7d00;
/// Gerade gewählte Schrift und Name des Auftrags.
pub const FONT: u32 = 0x5e5ed8;
pub const MISSION: u32 = 0x5c4b18;
/// Das Pausenmenü: Anfang und die Stelle nach der Rückkehr.
pub const PAUSE: u32 = 0x471b90;
pub const PAUSE_END: u32 = 0x43771c;
/// Zeichnet im Einsatz die ganze Anzeige und wertet dabei die Waffenwahl mit der Maus aus; Anfang und Ende.
pub const PANEL: u32 = 0x41f368;
pub const PANEL_END: u32 = 0x4200fc;
pub const PLAYERS: u32 = 0x5a62e0;
pub const PLAYER_SIZE: u32 = 426;
pub const LOCAL_PLAYER: u32 = 0x5a71b0;
/// Agenten im Einsatz.
pub const AGENTS: u32 = 0x576c00;
/// Zeiger auf alle Dinge der Karte.
pub const THINGS: u32 = 0x5a09dc;
pub const THING_SIZE: u32 = 168;
/// Farbe der Linien in diesen Bildern; der Rest ist Hintergrund.
pub const WEAPON_LINE: u8 = 0x17;
/// Schalter der Ansicht; 0x80: Wärmesicht.
pub const VIEW: u32 = 0x580c54;
/// Unterart der Agenten der Kirche.
pub const ZEALOT: u8 = 2;
/// Zeiger auf die Bilder der Anzeige (je 6 Bytes: Zeiger, Breite, Höhe).
pub const PANEL_SPRITES: u32 = 0x59cbdc;
/// Bildnummer je Waffe, alle 25 Bytes.
pub const WEAPON_SPRITE: u32 = 0x55402e;
/// Bild eines Koffers in derselben Tabelle.
pub const CASE_SPRITE: u32 = 70;
/// Zeiger auf den laufenden Meldungstext.
pub const SCROLL: u32 = 0x5553c8;
/// Vor dem Schriftzug quer über dem Bild, wenn der Einsatz entschieden ist (erstes Zeichen in DH), und Zeiger auf seinen Text.
pub const RESULT: u32 = 0x43c2e4;
pub const RESULT_TEXT: u32 = 0x55319c;
/// Hier meldet das Spiel, was beim Einrichten von Ton und CD gelingt (Text in EAX).
pub const REPORT: u32 = 0x4ff3d0;
/// Hier führt das Spiel die Befehle der Spieler aus. Je Spieler gibt es vier Plätze zu 10 Bytes (Befehl, Agent, drei
/// Werte); Maus und Tasten belegen im Einzelspiel nur die vorderen.
pub const COMMANDS: u32 = 0x43e728;
pub const PACKETS: u32 = 0x5a7030;
pub const NETWORK: u32 = 0x5a71b2;
/// Nimmt einen Agenten in die Gruppe eines anderen (EAX führt, EDX folgt) und wieder heraus (EAX, Spieler in EDX, 2 in EBX).
pub const JOIN: u32 = 0x45a180;
pub const LEAVE: u32 = 0x459f48;
/// Klickfelder der alten Anzeige, je 16 Bytes, der Agent an 14: je Agent Nummer, Stimmung, Medipack und Waffe, dann drei
/// am linken Rand.
pub const PANELS: u32 = 0x5546f8;
pub const PANEL_COUNT: u32 = 19;
/// Haltung der Gruppen zueinander, je 40 Bytes vier Bitfelder: angreifen auf Sicht, bei gezogener Waffe, bei Waffenbesitz, nie.
pub const ATTITUDES: u32 = 0x59ec98;
pub const THING_COUNT: u32 = 1000;
pub const SMALL_THING_COUNT: u32 = 1500;
/// Kamera: X, Z, Neigung, Drehung; dazu Höhe, Drehung je Bild und Maßstab.
pub const CAMERA: [u32; 4] = [0x552ee4, 0x552ee8, 0x552eec, 0x576d58];
pub const TURNING: u32 = 0x576d54;
pub const SCALE: u32 = 0x5531fc;
/// Lage der Fahrzeuge im Raum, je 3 mal 3 Zahlen; 0x4000 ist eins.
pub const MATRICES: u32 = 0x59fbb0;
pub const MATRIX_COUNT: u32 = 100;
/// Malen der Szene: Maßstab nachführen (Nummer der gesteuerten Person in EAX), Kamera einrichten, malen.
pub const ZOOM: u32 = 0x460dbc;
/// Seite der gezeichneten Fläche in Feldern (zweimal 2 Bytes), Lichter von Schüssen auf dieser Fläche und ihre Ecke auf der Karte.
pub const AREA: u32 = 0x5531f8;
pub const LIGHTS: u32 = 0x59cc68;
pub const LIGHT_COUNT: u32 = 4096;
pub const LIGHT_CORNER: u32 = 0x59cc64;
/// Hier stehen die Größen der Speicherbereiche fest, vergeben sind sie noch nicht. Dazu die Einträge, die eine größere
/// Fläche braucht: Bodenfelder, Bildpunkte, Zeichenliste, Figuren und Linien.
pub const SIZES_KNOWN: u32 = 0x411fe7;
pub const ROOM: [(u32, u32); 5] = [(0x553c24, 5000), (0x553c80, 16000), (0x553c97, 12000), (0x553cae, 3000), (0x553cc5, 2000)];
/// Größe des Blocks, aus dem das Spiel diese Bereiche schneidet.
pub const BLOCK: u32 = 0x5531a0;
pub const VIEWPOINT: u32 = 0x4126d0;
/// Hier beginnt im Einsatz das Malen: Kamera, was unter dem Mauszeiger liegt, dann die Szene.
pub const SCENE: u32 = 0x460fbb;
/// Hier ist die Szene fertig, mit oder ohne Anzeige.
pub const SCENE_END: u32 = 0x460fca;
/// Nummer der Person oder des Fahrzeugs, dem die Kamera bei einer Kamerafahrt folgt; sonst 0.
pub const TRACKED: u32 = 0x580c99;
/// Im Spieler, je vier Byte: ob die Kamera frei steht, statt zu den Agenten zu fahren, und wie weit die Taste dafür ist.
pub const FREE_CAMERA: [u32; 2] = [0xbe, 0xc2];
/// Merkmal einer Person: sitzt in einem Fahrzeug.
pub const IN_VEHICLE: u32 = 0x1000_0000;
/// Gleich danach steht fest, auf welche Stelle der Karte (X, Z) die Maus zeigt; Dächer und Rampen findet erst das Malen.
pub const POINTED: u32 = 0x460fc5;
pub const POINTED_AT: [u32; 2] = [0x553238, 0x55323c];
/// Ab dieser Spalte schiebt die Maus das Bild nach rechts; steht so im Code.
pub const EDGE: u32 = 0x4368ad;
/// So breit ist die Fläche, auf der sich die Maus bewegt.
pub const MOUSE_WIDTH: u32 = 0x5e2e94;
pub const DRAW: u32 = 0x4212dc;
/// Zeigt das nächste Bild eines Films, auf Tafeln in der Stadt und in den Menüs.
pub const MOVIE: u32 = 0x46edb8;
/// Spielt ein Video ab und kehrt erst danach zurück; es schreibt selbst in den Bildspeicher.
pub const VIDEO: u32 = 0x4eb180;
/// Größen, nach denen sich das Malen richtet: Breite und Höhe des Bildschirms und des Fensters, Zeiger auf das Fenster,
/// dann dasselbe für die Dreiecke mit der Länge einer Zeile.
pub const PHYSICAL: u32 = 0x5e2e6c;
pub const WINDOW_AT: u32 = 0x5e2e64;
pub const WINDOW_SIZE: u32 = 0x5e2e84;
pub const VECTOR_SCREEN: u32 = 0x550104;
/// Der Zeichner für Flächen mit Farbverlauf führt seinen eigenen Zeiger.
pub const SMOOTH_SCREEN: u32 = 0x550100;
pub const VECTOR_LINE: u32 = 0x550110;
pub const VECTOR_SIZE: u32 = 0x550114;
/// Zeilentabelle der Dreieckszeichner und wo ihr Code steht.
pub const POLY_LINES: u32 = 0x550124;
pub const TRIANGLES: (u32, u32) = (0x520d00, 0x535190);
/// Wie SPRITE, aber vergrößert: Größe einstellen und in dieser Größe malen.
pub const SPRITE_SIZE: u32 = 0x536a08;
pub const SPRITE_SIZED: u32 = 0x535190;
/// Hier schreibt das Spiel einen Regentropfen in den Bildschirm.
pub const RAINDROP: u32 = 0x42a942;
pub const RAINDROP_DONE: u32 = 0x42aa83;
/// Nummer des laufenden Spielschritts und die Stelle nach dem Zeigen eines Menübilds in der Hauptschleife.
pub const TURN: u32 = 0x5a62dc;
pub const MENU_SHOWN: u32 = 0x43e3ee;
/// Malen den Mauszeiger in das Bild und nehmen ihn wieder heraus.
pub const POINTER_ON: u32 = 0x4e9ba0;
pub const POINTER_OFF: u32 = 0x4e9e58;
/// Nächster Eintrag der Zeichenliste eines Menüs.
pub const LIST_NEXT: u32 = 0x4b7f64;
/// Texte der Detailstufe unter SYSTEM: Beschriftung, niedrig, hoch.
pub const DETAIL_TEXTS: [u32; 3] = [0x5a5fe0, 0x5a5ff4, 0x5a5ffc];
/// Hier liest das Spiel die Detailstufe, um sie anzuwenden.
pub const DETAIL_READ: [u32; 2] = [0x441030, 0x494ee5];
/// Die beiden Knöpfe der Detailstufe im Pausenmenü und was dahinter kommt.
pub const DETAIL_BUTTONS: (u32, u32) = (0x4735f5, 0x473686);
/// Unter SYSTEM: gleich wechselt das Menü zur Seite in BL (0: keine); so heißt die Seite VIDEO.
pub const SYSTEM_PAGE: u32 = 0x49da9b;
pub const SYSTEM_VIDEO: u32 = 5;
/// Taste R: Der Einsatz beginnt von vorn, sobald das Spiel sie gedrückt sieht.
pub const KEY_RESTART: u32 = 0x5e2f87;
/// Erzwungener Ausgang des laufenden Einsatzes (1: gewonnen), seine Nummer, dazu 50 Plätze mit den Nummern offener
/// Einsätze und ihrem Stand (-1: gescheitert, dabei bleibt es).
pub const OUTCOME: u32 = 0x57712d;
pub const MISSION_NOW: u32 = 0x580c81;
pub const MISSIONS: u32 = 0x59f430;
pub const MISSION_STATES: u32 = 0x59f494;
/// Tote und Lebende je Gruppe (zweimal 2 Bytes, alle 16), verlorene Agenten je Einsatz (alle 40) und dessen Platz.
pub const LOSSES: u32 = 0x59f1a0;
pub const AGENTS_LOST: u32 = 0x59984e;
pub const MISSION_PLACE: u32 = 0x5c6f44;
/// Erste Bewegung je Art von Person (alle 44 Bytes, je Haltung 2) und Zeiger auf das Bild, mit dem eine Bewegung beginnt.
pub const MOVES: u32 = 0x553d5c;
pub const MOVE_STARTS: u32 = 0x59cc54;
/// Zeiger auf die kleinen Dinge der Karte, etwa abgelegte Waffen.
pub const SMALL_THINGS: u32 = 0x5a09e0;
pub const SMALL_THING_SIZE: u32 = 60;
/// Wärmesicht wie beim Klick auf das alte Feld: sprintf, Palette laden (Name in EAX, Ziel in EDX), Ton (EAX, EDX, EBX, ECX),
/// zurück zur normalen Palette; dazu der Zeiger auf den Namen der Datei und der auf die Palette.
pub const FORMAT: u32 = 0x4e0ffb;
pub const LOAD: u32 = 0x4ea50c;
pub const SOUND: u32 = 0x4e0218;
/// Hier ruft das Spiel für einen Überzeugten (in EAX) die Funktion, die ihn hinter seinem Agenten herlaufen lässt.
pub const PERSUADED: u32 = 0x4563a0;
/// Beim Malen einer Person (in ESI): Wer zur eigenen Gruppe gehört, für den prüft das Spiel nicht, ob der Mauszeiger auf ihm steht.
pub const UNDER_POINTER: u32 = 0x427261;
/// Was wir stattdessen rufen, jeweils mit der Person in EAX: auf einen Punkt schicken (X, Y, Z in EDX, EBX, ECX) oder auf eine
/// Fläche (X, Z, Fläche), rennen, ein Schritt des Wegs, ein Schritt zu einer Person, warten, auf das Ziel schießen, wenn es zu
/// sehen ist, etwas aufheben (EDX: was, EBX: Spieler), den Weg vergessen und die Waffe ziehen wie die Person in EDX.
pub const GOTO_POINT: u32 = 0x45811c;
pub const GOTO_FACE: u32 = 0x45841c;
pub const RUN: u32 = 0x4476a0;
pub const GO: u32 = 0x44e178;
pub const GO_PERSON: u32 = 0x450898;
pub const WAIT: u32 = 0x44e698;
pub const TRY_KILL: u32 = 0x45418c;
pub const GET_ITEM: u32 = 0x44fec8;
pub const REMOVE_PATH: u32 = 0x4c0e44;
pub const COPY_WEAPON: u32 = 0x4548ac;
/// Zeigt, wohin es geht (1 in EAX), und malt einen Kreis auf den Boden (X, Y, Z, Halbmesser, dazu die Farbe).
pub const GOTO_MARK: u32 = 0x420938;
pub const CIRCLE: u32 = 0x4711f4;
/// Hier lässt das Spiel einen Überzeugten (EAX) die Waffe seines Agenten (EDX) nachmachen.
pub const COPIES: u32 = 0x4555c0;
/// Beginnt, eine Waffe abzulegen (Nummer in EDX), und der Spielschritt dazu.
pub const LAY_DOWN: u32 = 0x4505b0;
pub const LAYING: u32 = 0x4502f8;
/// Jemand ist nicht mehr überzeugt; führt auch Buch über Überzeugungskraft und Statistik.
pub const SET_FREE: u32 = 0x46d3d8;
pub const THERMAL_OFF: u32 = 0x43d5f0;
pub const PALETTE_NAME: u32 = 0x5532d8;
pub const PALETTE: u32 = 0x5a5878;
/// Geld und Forschung: Forscher, Zahl der Labore, was gerade erforscht wird (Waffe, Körperteil), Fortschritt je Gegenstand
/// für zehn Tage (32 Waffen, 32 Körperteile), wie viele Tage schon, und was seit dem letzten Einsatz fertig wurde.
pub const CREDITS: u32 = 0x580c47;
pub const SCIENTISTS: u32 = 0x5c5284;
pub const LABS: u32 = 0x5c5285;
pub const RESEARCH_NOW: u32 = 0x5c5286;
pub const RESEARCH: u32 = 0x5c4d3c;
pub const RESEARCH_DAYS: u32 = 0x5c523c;
pub const RESEARCH_NEWS: u32 = 0x5c4a2c;
/// Finanzierung je Tag (Waffe, Körperteil), der Bedarf dafür in Hundertern je Waffe (alle 25 Bytes) und je Körperteil
/// (alle 24), und was der Spieler insgesamt ausgegeben hat.
pub const FUNDING: u32 = 0x5c527c;
pub const RESEARCH_COSTS: [u32; 2] = [0x554032, 0x554420];
pub const SPENT: u32 = 0x580cc5;
/// Rechnet einen Tag Forschung (EAX: 0 Waffe, 1 Körperteil) und bietet Fertiges in Cryo und Waffenkammer an.
pub const RESEARCH_DAY: u32 = 0x4d0f58;
pub const RESEARCH_OFFER: u32 = 0x4d0de8;
/// Beim Suchen eines Ziels für den Überzeugungsstrahler: Die nötige Kraft steht fest, verglichen ist sie noch nicht.
pub const PERSUADE: u32 = 0x4c5dc1;
/// Was die Dreieckszeichner lesen: Malart, Farbe und Zeiger auf die Seite mit der Textur; dazu der Zeichner selbst (drei
/// Ecken in EAX, EDX, EBX) und der für Linien (EAX, EDX).
pub const VECTOR_MODE: u32 = 0x552e25;
pub const VECTOR_COLOUR: u32 = 0x552e24;
pub const VECTOR_MAP: u32 = 0x550108;
pub const TRIANGLE: u32 = 0x528380;
pub const LINE: u32 = 0x527daf;
/// Helligkeiten: 64 Zeilen zu 256 Farben, Zeile 32 ändert nichts. Dahinter die Mischung zweier Farben, 256 mal 256.
pub const SHADES: u32 = 0x562280;
/// Schalter beim Malen von Figuren (1 und 2 spiegeln, 4 halb durchsichtig) und Zeiger auf die Zeile der Helligkeiten.
pub const SPRITE_FLAGS: u32 = 0x5e2eb4;
pub const SPRITE_SHADE: u32 = 0x5e2ecc;
/// Zweiter Zeichner für vergrößerte Figuren mit eigener Größe.
pub const FIGURE_SIZE: u32 = 0x538598;
pub const FIGURE_SIZED: u32 = 0x536d20;
/// Zeichner für Flächen mit Textur und Verlauf, den das Spiel auch selbst ruft, und die für Bilder in einfacher und
/// doppelter Größe (EAX, EDX: Lage, EBX: Eintrag).
pub const TRIANGLE_SMOOTH: u32 = 0x520da0;
pub const IMAGE: u32 = 0x52d830;
pub const IMAGE_DOUBLE: u32 = 0x533828;
/// Hier begrenzt das Spiel Bildpunkte auf plus und minus 2000 (nicht dazwischen von 0x42a000 bis 0x42b000).
pub const LIMITS: [(u32, u32); 2] = [(0x412000, 0x42a000), (0x42b000, 0x431000)];
pub const LIMIT: i32 = 2000;
/// Breite des Schattens einer Figur: feste Punkte des Bildschirms, unabhängig vom Maßstab. Je zwei Bytes zum Runden und
/// Teilen durch 128, dann das Teilen des Maßstabs, mit dem dieselbe Zahl die Länge ergibt.
pub const SHADOW_ROUND: [u32; 2] = [0x426e69, 0x426e7d];
pub const SHADOW_WIDTH: [u32; 2] = [0x426e6c, 0x426e8a];
pub const SHADOW_LENGTH: u32 = 0x426eee;
/// Der Sucher: die Karte (256 mal 256 Farben), ihre Farben (Boden, Straße, Wasser, Hausrand, Rahmen) und die festen Farben des
/// Spiels (schwarz, weiß, rot, grün und so weiter).
pub const MAP: u32 = 0x5cb087;
pub const MAP_COLOURS: u32 = 0x5db2e4;
pub const COLOURS: u32 = 0x5a71b8;
/// Seine Ecken im Bild, an 24 die Kästchen je Bildpunkt (256 ist eins); Signale (je 12 Bytes: X, Z, Farbe, Dauer), Wege (je 20)
/// und gesuchte Gruppen (sechs Nummern, ihre Farben, Anzahl).
pub const RADAR: u32 = 0x5807e0;
pub const RADAR_SIGNALS: u32 = 0x580b28;
pub const RADAR_WAYS: u32 = 0x580be8;
pub const RADAR_GROUPS: u32 = 0x580c38;
/// Höhlt die Gebäude auf der Karte aus; malt ein Stück Boden neu (X1, Z1, X2, Z2 in EAX, EDX, EBX, ECX).
pub const MAP_OUTLINE: u32 = 0x4ac57c;
pub const MAP_REPAIR: u32 = 0x4b0c30;
/// Anfang der Listen aller benutzten Dinge und kleinen Dinge; weiter geht es mit der Nummer an 6.
pub const FIRST_THING: u32 = 0x59ec88;
pub const FIRST_SMALL_THING: u32 = 0x59ec84;
/// Prüft ein Auftragsziel (in ESI), die Art steht gerade in AX. Von dieser Stelle gerufen, gehört es zu denen für den Erfolg.
pub const GOAL: u32 = 0x4a8c2a;
pub const GOAL_SUCCESS: u32 = 0x4a8d25;
pub const GOAL_FAILURE: u32 = 0x4a8e3c;
/// Alle Ziele (32 Bytes; an 0 die Nummer des nächsten). Je Auftrag (76 Bytes): das erste für den Erfolg und die Stufe, die
/// gerade zu erfüllen ist. Dazu Karte und Nummer des Einsatzes, ab 1 gezählt; nach je 15 beginnt es von vorn.
pub const GOALS: u32 = 0x59f518;
pub const FIRST_GOAL: u32 = 0x597492;
pub const GOAL_STAGE: u32 = 0x5974a5;
pub const MISSION_MAP: u32 = 0x5c8448;
pub const MISSION_LEVEL: u32 = 0x5c844a;
/// Sucht für den Sucher das nächste Mitglied einer Gruppe (in EDI); EBX steht schon.
pub const GOAL_NEAREST: u32 = 0x4a7bdf;
/// Erstes Ding je Gruppe, je 2 Bytes; weiter geht es mit der Nummer an 0x12.
pub const GROUPS: u32 = 0x597440;
/// Der Raum beim Malen: Drehung und Neigung der Kamera (65536 ist eins), Bildmitte, Höhe der Kamera (8 davon sind eine
/// Einheit der Karte; 256 davon sind ein Feld) und die Art der Ansicht (5: mit Fluchtpunkt).
pub const TURN_XZ: [u32; 2] = [0x576d10, 0x576d14];
pub const TILT_Y_XZ: [u32; 2] = [0x576d18, 0x576d1c];
pub const MIDDLE: [u32; 2] = [0x576d3c, 0x576d40];
pub const EYE_HEIGHT: u32 = 0x576d50;
pub const VIEW_KIND: u32 = 0x59ec71;
/// Zeiger auf den Boden (128 mal 128 Felder zu 18 Bytes), die Bildpunkte mit Tiefe (je 8), die Zeichenliste (je 5) und ihre
/// Figuren (je 16).
pub const GROUND: u32 = 0x59f53c;
pub const SCREEN_POINTS: u32 = 0x59f540;
pub const SORTED: u32 = 0x59f548;
/// Zeiger auf Ecken (je 10), Dreiecke (je 32), Vierecke (je 40), Körper (je 36) und Lampen (je 32) der Stadt sowie auf
/// Vierecke, die nur für ein Bild gelten.
pub const CORNERS: u32 = 0x5a09e4;
pub const FACES3: u32 = 0x5a09e8;
pub const FACES4: u32 = 0x5a09ec;
pub const BODIES: u32 = 0x5a09f0;
pub const LAMPS: u32 = 0x5a09d0;
pub const LAMP_COUNT: u32 = 4000;
pub const SPECIAL_FACES4: u32 = 0x5a09f8;
/// Splitter, Explosionswolken, Flammen und Trümmer von Häusern: Tabelle, Größe eines Eintrags, wo darin die Nummer des ersten
/// Bildpunkts steht und wie viele es sind.
pub const SPLINTERS: [u32; 4] = [0x58d14c, 24, 0x14, 3];
pub const CLOUDS: [u32; 4] = [0x59014c, 28, 0x16, 1];
pub const FLAMES: [u32; 4] = [0x5de0b8, 20, 0x10, 1];
pub const DEBRIS: [u32; 4] = [0x58194c, 46, 0x1e, 4];
/// Hier kommt der nächste Eintrag der Zeichenliste an die Reihe: seine Adresse steht in EAX, seine Art weniger eins in DL.
pub const ITEMS: [u32; 2] = [0x42b0d0, 0x42b249];
/// Beim Malen: rechnet eine Ecke des Bodens und eine eines Hauses auf den Bildschirm um, von hier bis dort. Dazwischen steht
/// im Code, wie weit links und oben sie höchstens liegen darf.
pub const GROUND_CORNER: u32 = 0x421ed6;
pub const GROUND_CORNER_LEAST: u32 = 0x422069;
pub const GROUND_CORNER_DONE: u32 = 0x422163;
pub const HOUSE_CORNER: u32 = 0x41b24c;
pub const HOUSE_CORNER_LEAST: u32 = 0x41b390;
pub const HOUSE_CORNER_DONE: u32 = 0x41b446;
/// Vor jedem Feld einer Reihe: das Bodenfeld in die Zeichenliste und (Zähler in ECX) was darauf steht; dazu, wo es danach weitergeht.
pub const GROUND_ROW: u32 = 0x4228a4;
pub const GROUND_ROW_DONE: u32 = 0x421de4;
pub const THINGS_ROW: u32 = 0x4216aa;
pub const THINGS_ROW_DONE: u32 = 0x421669;
/// Nummer des nächsten Bodenfelds und die größte erlaubte, Texturen des Bodens, seine Farbe ohne Textur, ein Schalter für die
/// Tiefe von Wasser und die Verbindung von Feldern zu Lampen (je 6 Bytes: Stärke, Lampe, nächste).
pub const GROUND_NEXT: u32 = 0x552f00;
pub const GROUND_MOST: u16 = 0x464e;
pub const GROUND_TEXTURES: u32 = 0x5a09d4;
pub const GROUND_COLOUR: u32 = 0x59cc5d;
pub const GROUND_LARGE: u32 = 0x5c8444;
pub const LIGHT_LINKS: u32 = 0x5a09cc;
/// Zeichenliste: Zeiger auf den nächsten freien Eintrag, seine Nummer und der erste Eintrag je Tiefe (je 2 Bytes).
pub const LIST_END_AT: u32 = 0x5a5830;
pub const LIST_NUMBER: u32 = 0x5a09fe;
pub const DEPTHS: u32 = 0x5a0a04;
/// Die Menüs, siehe desk.rs: welches offen ist (99: keines), welches als Nächstes aufgehen soll, Seite unter SYSTEM, dazu
/// die Schalter „Spielstand laden vor dem Login“, „Weltkarte vom Auftrag aus“ und „Einsatz beginnt“.
pub const SCREEN_NOW: u32 = 0x5c4aa5;
pub const SCREEN_NEXT: u32 = 0x5c4a7d;
pub const PAGE_NOW: u32 = 0x5c4b7c;
pub const RESTORING: u32 = 0x5c4a7e;
pub const STARTING: u32 = 0x5c4b78;
pub const EDITING: u32 = 0x5c6f4a;
/// Leertaste: Solange sie gilt, baut das Spiel seine Menüs ohne Laser auf.
pub const KEY_SKIP: u32 = 0x5e2fad;
/// Meldung über einem Menü: gleich zu zeigen, ihr Text und das Menü darunter.
pub const ALERT_NEXT: u32 = 0x5dc788;
pub const ALERT_TEXT: u32 = 0x5c8300;
pub const ALERT_OVER: u32 = 0x5c4aa4;
/// Name beim Login (15 Zeichen), Kampagne (1: Kirche), Datum (Minute, Stunde, Tag, Monat, Jahr) und Schalter des Spiels
/// (0x10: nur ein Leben).
pub const LOGIN_NAME: u32 = 0x5c6d4c;
pub const CAMPAIGN: u32 = 0x5c6dec;
pub const DATE: u32 = 0x5c6df0;
pub const GAME_FLAGS: u32 = 0x580c53;
/// Zeiger auf alle Texte der Oberfläche.
pub const WORDS: u32 = 0x5a5888;
/// Kühlkammer: Waffen (je 4 Bytes, 32 Plätze), Körperteile (2), Geschlecht als Bitfeld, Namen (1), Vorräte (5), Anzahl.
pub const CRYO: u32 = 0x5c4ba0;
pub const CRYO_BODY: u32 = 0x5c4c20;
pub const CRYO_SEX: u32 = 0x5c4c60;
pub const CRYO_NAME: u32 = 0x5c4c64;
pub const CRYO_PACKS: u32 = 0x5c4c84;
pub const CRYO_COUNT: u32 = 0x5c4d24;
/// Auswahl des Spielers: Agent (4: alle), Waffe, Körperteil, Stadt auf der Karte und Stadt des Auftrags.
pub const CHOSEN_AGENT: u32 = 0x5c4d25;
pub const CHOSEN_WEAPON: u32 = 0x555164;
pub const CHOSEN_BODY: u32 = 0x555165;
pub const CHOSEN_RESEARCH: u32 = 0x555166;
pub const CHOSEN_KIND: u32 = 0x555168;
pub const CHOSEN_CITY: u32 = 0x555169;
pub const BRIEF_CITY: u32 = 0x55516a;
/// Tabellen der Waffen (alle 25 Bytes) und Körperteile (alle 24), die Beschreibungen dazu (Zeiger und Abstände) und je Waffe
/// Wirkung, Reichweite und Verbrauch von 0 bis 8.
pub const WEAPON_TABLE: u32 = 0x55401c;
pub const BODY_TABLE: u32 = 0x55441c;
pub const ABOUT: u32 = 0x5c4aac;
pub const ABOUT_WEAPON: u32 = 0x5c4ab0;
pub const ABOUT_BODY: u32 = 0x5c4af0;
pub const POWERS: [u32; 3] = [0x554399, 0x554379, 0x554359];
/// Erforschbar und fertig, je Waffen und Körperteile, als Bitfelder; dazu die Forschungsautomatik.
pub const RESEARCH_OPEN: u32 = 0x5c5288;
pub const RESEARCH_DONE: u32 = 0x5c5290;
pub const RESEARCH_AUTO: u32 = 0x5807de;
/// Städte (alle 40 Bytes: X, Y, Karte, 0, Schalter, Zahl gekaufter Infos, sechs Texte), Zeiger auf die Texte, Küsten und Grenzen.
pub const CITY_COUNT: u32 = 0x5c52b8;
pub const CITIES: u32 = 0x5c52bc;
pub const CITY_TEXTS: u32 = 0x5c4b14;
pub const COASTS: u32 = 0x5c529c;
pub const COAST_SIZES: u32 = 0x555110;
pub const BORDERS: u32 = 0x5c52b4;
/// Aufklärung zum Auftrag (alle 20 Bytes: Preis, Text), Anzahl und Zeiger auf die Texte.
pub const SCANS: u32 = 0x5c5a8c;
pub const SCAN_COUNT: u32 = 0x5c5b54;
pub const SCAN_TEXTS: u32 = 0x5c4b10;
/// Post: neue Nachrichten, Zahl der Nachrichten und Aufträge, erste davon in den Listen, der angenommene und der offene Auftrag
/// (negativ: Nachricht), Text dazu, die Ablagen (je 5 Bytes, vorn der Einsatz) und je Einsatz die Karte (alle 76 Bytes).
pub const MAIL_NEW: u32 = 0x5c6f38;
pub const MAILS: u32 = 0x5c6f3a;
pub const BRIEFS: u32 = 0x5c6f3c;
pub const MAIL_FIRST: u32 = 0x5c6f3e;
pub const BRIEF_FIRST: u32 = 0x5c6f40;
pub const BRIEF_TAKEN: u32 = 0x5c6f42;
pub const BRIEF_OPEN: u32 = 0x5c6f44;
pub const BRIEF_TEXT: u32 = 0x5c4aa8;
pub const MAIL_STORE: u32 = 0x5c6e10;
pub const BRIEF_STORE: u32 = 0x5c6e74;
pub const MISSION_MAPS: u32 = 0x5974be;
pub const MAIL_NEXT: u32 = 0x4d23b4;
/// Vermerkt in den Städten, wo ein Einsatz wartet; AL ist die Nummer eines Auftrags oder 0 für alle.
pub const FIND_MISSIONS: u32 = 0x4d1ff4;
/// Spielstände: gewählter Platz (0: nur ein Leben, -1: keiner), Platz vor dem ersten sichtbaren, neun Namen zu 25 Bytes.
pub const SAVE_SLOT: u32 = 0x5551d8;
pub const SAVE_FIRST: u32 = 0x5c82fc;
pub const SAVE_NAMES: u32 = 0x5c8218;
/// Was die Knöpfe der Menüs tun (ohne Werte).
pub const DO_LOGIN: u32 = 0x4d3988;
pub const DO_ENTER: u32 = 0x4d3b5c;
pub const DO_ABORT: u32 = 0x4d3b3c;
pub const DO_QUIT: u32 = 0x4d396c;
pub const DO_SAVES: u32 = 0x4d39a4;
pub const DO_LOAD: u32 = 0x4d36bc;
pub const DO_SAVE: u32 = 0x4d38b0;
pub const DO_MORTAL: u32 = 0x4d348c;
pub const DO_BUY: u32 = 0x4d4090;
pub const DO_SELL: u32 = 0x4d4fdc;
pub const DO_RESEARCH: u32 = 0x4d56d0;
pub const DO_SUSPEND: u32 = 0x4d5784;
pub const DO_SCAN: u32 = 0x4d3e18;
pub const DO_ACCEPT: u32 = 0x4d33b8;
pub const DO_HOME: u32 = 0x4d33e8;
pub const DO_START: u32 = 0x4d3400;
pub const DO_OK: u32 = 0x4d30a4;
/// Lautstärken (0 bis 322) für Effekte, Gefahrenmusik und CD und die Funktionen, die sie einstellen (EAX bis 127, bei der CD bis 88).
pub const VOLUMES: [u32; 3] = [0x5c4a80, 0x5c4a82, 0x5c4a84];
pub const VOLUME_MOST: u16 = 322;
pub const SET_VOLUME: [u32; 3] = [0x4ee700, 0x4ee6b0, 0x4ec050];
