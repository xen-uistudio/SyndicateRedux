// SPDX-FileCopyrightText: 2026 Patrick Pohl
// SPDX-License-Identifier: GPL-3.0-only
'use strict';
// Die Sprache der Oberfläche: Deutsch steht in index.html und den übrigen Skripten, Englisch hier. Was aus dem
// Programm kommt, übersetzt src-tauri/src/lang.rs.
const ENGLISH = {
  'Start': 'Home', 'Einstellungen': 'Settings', 'Steuerung': 'Controls', 'Spielen': 'Play', 'Bereiche': 'Sections', 'Sprache': 'Language',
  'Bereit zum Einsatz': 'Ready to deploy', 'Spieldaten fehlen noch': 'Game data missing', 'Spieldaten': 'Game data', 'Anderer Ordner': 'Other folder', 'Spieldaten kopieren': 'Copy game data', 'Ohne Kopieren benutzen': 'Use without copying', 'Spiel gefunden': 'Game found', 'Fortschritt': 'Progress',
  'Der Launcher kopiert die Spieldaten einmal in seinen eigenen Ordner, knapp 1 GB. Dein Original bleibt unverändert.': 'The launcher copies the game data once into its own folder, just under 1 GB. Your original stays unchanged.',
  'Speicherort': 'Location', 'Neben dem Programm': 'Next to the program', 'Anwendungsdaten': 'Application data', 'Spieldaten werden kopiert': 'Copying game data', 'Daten ziehen um': 'Moving data',
  'Spieldaten, Spielstände und Einstellungen ziehen beim Umstellen mit um. Gibt es dort schon welche, bleiben beide, wo sie sind': 'Game data, saved games and settings move along when you change this. If there are already some in that place, both stay where they are',
  'Ansicht gegen den Uhrzeigersinn drehen: gedrückt halten': 'Rotate the view counterclockwise: hold down', 'Ansicht im Uhrzeigersinn drehen: gedrückt halten': 'Rotate the view clockwise: hold down',
  'Der Originalcode von 1996 läuft direkt in diesem Fenster.': 'The original 1996 code runs right in this window.',
  'Noch kein Ordner gewählt': 'No folder chosen yet', 'Spiel wird gestartet …': 'Starting the game …',
  'Spiel': 'Game', 'Sprache des Spiels': 'Game language', 'Spieltempo': 'Game speed', 'Wie die Oberfläche': 'Same as launcher',
  'Spielschritte je Sekunde: Mehr macht das ganze Spiel schneller. 16 gilt als passendes Tempo; flüssiger wird es über die Bildrate.': 'Game steps per second: more makes the whole game faster. 16 is considered the right pace; use the frame rate for smoother motion.',
  'Zeichnet Zwischenbilder; das Tempo des Spiels bleibt gleich': 'Draws in-between frames; the game speed stays the same',
  'Stellt die Optionen mit Balken auf einmal ein. Jede lässt sich danach einzeln ändern. Braucht die neue Grafik-Engine': 'Sets all options with bars at once. Each can be changed afterwards. Needs the new graphics engine',
  'Kantenglättung': 'Anti-aliasing',
  'Aus': 'Off',
  'Glättet die Kanten von Häusern und Fahrzeugen. Braucht die neue Grafik-Engine': 'Smooths the edges of buildings and vehicles. Needs the new graphics engine',
  'Feinheit der Effekte': 'Effect detail',
  'Wie genau Schatten, dunkle Ecken und Spiegelungen gerechnet werden. Braucht die neue Grafik-Engine': 'How precisely shadows, dark corners and reflections are calculated. Needs the new graphics engine',
  'Auflösung': 'Resolution',
  'Kleiner gezeichnet und auf das Fenster vergrößert: spart auf großen Bildschirmen am meisten. Braucht die neue Grafik-Engine': 'Drawn smaller and enlarged to the window: saves the most on large screens. Needs the new graphics engine',
  'Kräftiges Licht': 'Strong light',
  'Weiter Lichtschein, mehr Zeichnung in dunklen Straßen, und helle Flächen laufen nicht ins Weiße. Braucht die neue Grafik-Engine': 'Wide glow, more detail in dark streets, and bright areas do not wash out to white. Needs the new graphics engine',
  'Nasse Straßen': 'Wet streets',
  'Spiegelungen auf Straßen und Pfützen. Braucht die neue Grafik-Engine': 'Reflections on streets and puddles. Needs the new graphics engine',
  'Nebel': 'Fog',
  'Dunst über der Stadt und Lampen mit Lichthof. Braucht die neue Grafik-Engine': 'Haze over the city and halos around lamps. Needs the new graphics engine',
  'Ruhiges Fernbild': 'Calm distance',
  'Gitter und Pflaster flimmern weit herausgezoomt nicht, und der Rand der Karte verliert sich. Braucht die neue Grafik-Engine': 'Fences and pavement do not flicker when zoomed out, and the edge of the map fades away. Needs the new graphics engine',
  'Nur ohne die neue Grafik-Engine': 'Only without the new graphics engine',
  'Hinweise anzeigen': 'Show hints',
  'Zeigt im Einsatz an jedem Ziel, was damit zu tun ist: eliminieren, überzeugen, bergen, beschützen … Braucht das moderne HUD': 'Shows at every target of a mission what to do with it: eliminate, persuade, recover, protect … Needs the modern HUD',
  'Ziel eliminieren': 'Eliminate target', 'Überzeugen': 'Persuade', 'Eliminieren oder überzeugen': 'Eliminate or persuade', 'Beschützen': 'Protect', 'Zerstören': 'Destroy',
  'Objekt bergen': 'Recover item', 'Träger eliminieren, Objekt bergen': 'Eliminate carrier, recover item', 'Zum Zielpunkt begleiten': 'Escort to destination', 'Zum Zielpunkt bringen': 'Take to destination',
  'Zum Zielpunkt fahren': 'Drive to destination', 'Benutzen': 'Use', 'Zielpunkt erreichen': 'Reach this point', 'Hierher bringen': 'Bring here', 'Angreifer': 'Attacker',
  'Bildrate anzeigen': 'Show frame rate',
  'Zeigt im Einsatz unten rechts die Bilder je Sekunde': 'Shows frames per second at the bottom right during missions',
  'Die Balken zeigen, wie viel Rechenleistung eine Option kostet. Die Bildrate ändert das Spieltempo nicht. Bildrate, Engine und doppelte Auflösung brauchen das moderne HUD.': 'The bars show how much computing power an option costs. The frame rate does not change the game speed. Frame rate, engine and double resolution need the modern HUD.',
  'Grafik': 'Graphics', 'Bildrate im Einsatz': 'Frame rate in missions', 'Neue Grafik-Engine': 'New graphics engine', 'Zeichnet den Einsatz auf der Grafikkarte: glatte Kanten, feinere Texturen, leuchtendes Licht. Aus: die Grafik des Originals': 'Draws missions on the graphics card: smooth edges, finer textures, glowing lights. Off: the original graphics',
  'Grafikqualität': 'Graphics quality', 'Niedrig': 'Low', 'Mittel': 'Medium', 'Hoch': 'High',
  'Grafikkarte': 'Graphics card', 'Neu starten': 'Restart', 'sparsam': 'saves power', 'Gilt ab dem nächsten Start des Launchers': 'Takes effect the next time the launcher starts',

  'Durchscheinende Häuser': 'See-through buildings', 'Verdeckt ein Haus einen Agenten oder das Fahrzeug, dem die Kamera folgt, wird das ganze Haus durchscheinend. Braucht die neue Grafik-Engine': 'Where a building hides an agent or the vehicle the camera follows, the whole building turns see-through. Needs the new graphics engine',
  'Schnell speichern': 'Quick save', 'Schnell laden': 'Quick load', 'Schnell gespeichert': 'Quick save done', 'Schnellspielstand': 'Quick save', 'Schnellspielstand geladen': 'Quick save loaded', 'Schnell speichern geht nur im laufenden Einsatz': 'Quick saving only works during a mission',
  'Es gibt keinen passenden Schnellspielstand': 'There is no matching quick save', 'Der Schnellspielstand ließ sich nicht schreiben': 'The quick save could not be written', 'Im Ein-Leben-Spiel gibt es kein Schnellspeichern': 'There is no quick saving in a one-life game',
  'Breitbild': 'Widescreen', 'Im Einsatz füllt die Stadt die ganze Breite des Fensters. Aus: 4:3 wie im Original. Braucht die neue Grafik-Engine': 'In missions the city fills the whole width of the window. Off: 4:3 as in the original. Needs the new graphics engine',
  'Schatten und Licht': 'Shadows and lighting', 'Häuser und Fahrzeuge werfen Schatten, Ecken sind dunkler, Lampen und Feuer beleuchten ihre Umgebung. Braucht die neue Grafik-Engine': 'Buildings and vehicles cast shadows, corners are darker, lamps and fire light up their surroundings. Needs the new graphics engine',
  'Doppelte Auflösung im Einsatz': 'Double resolution in missions', 'Helligkeit': 'Brightness', 'Anzeige und Ton': 'Display and sound',

  'Anhalten, wenn das Fenster nicht vorn ist': 'Pause when the window is in the background',
  'Lautstärke': 'Volume', 'Bild weich vergrößern': 'Smooth scaling', 'Scharf gezeichnete Menüs': 'Crisp redrawn menus', 'Modernes HUD im Einsatz': 'Modern HUD in missions', 'Im Vollbild spielen': 'Play in full screen',
  'Agenten': 'Agents', 'Ansicht und Spiel': 'View and game', 'Maus und feste Tasten': 'Mouse and fixed keys', 'Standardbelegung': 'Default keys', 'Taste drücken …': 'Press a key …',
  'Zum Ändern auf eine Taste klicken und die neue drücken. Die Belegung gilt im Einsatz; im Spiel unter SYSTEM bitte nichts umstellen.': 'Click a key, then press the new one. The keys apply in missions; please leave the ones under SYSTEM in the game unchanged.',
  'Nächster Agent': 'Next agent', 'Waffe 1': 'Weapon 1', 'Waffe 2': 'Weapon 2', 'Waffe 3': 'Weapon 3', 'Waffe 4': 'Weapon 4', 'Waffe 5': 'Weapon 5', 'Waffe 6': 'Weapon 6',
  'Menü und Pause': 'Menu and pause', 'Nach oben': 'Move up', 'Nach unten': 'Move down', 'Nach links': 'Move left', 'Nach rechts': 'Move right', 'Links drehen': 'Rotate left', 'Rechts drehen': 'Rotate right', 'Steiler': 'Steeper', 'Flacher': 'Flatter', 'Näher': 'Closer', 'Weiter weg': 'Farther',
  'Menü': 'Menu', 'Weiter': 'Continue', 'Spiel beenden': 'Quit game', 'Ohne Speichern beenden?': 'Quit without saving?', 'Geld': 'Money', 'Forscher': 'Scientists', 'Waffe': 'Weapon', 'Körperteil': 'Body part',
  '+100.000 Geld': '+100,000 money', '+10 Forscher': '+10 scientists', '1 Forschungstag': '1 research day', '10 Forschungstage': '10 research days', 'Es ist keine Forschung ausgewählt: Forschungstage bringen nichts.': 'No research is selected: research days have no effect.',
  'Unendlich Leben': 'Unlimited health', 'Unendlich Energie': 'Unlimited energy', 'Unendlich Ausdauer': 'Unlimited stamina', 'Unendlich Munition': 'Unlimited ammo', 'Jeden sofort überzeugen': 'Persuade anyone at once',
  'Tote Agenten wiederbeleben': 'Revive dead agents', 'Sie stehen dort wieder auf, wo sie liegen, mit voller Gesundheit und ihren Waffen': 'They get up where they fell, with full health and their weapons', 'Mission gewinnen': 'Win mission', 'Der Einsatz gilt als gewonnen. Mit Enter geht es weiter': 'The mission counts as won. Press Enter to continue',
  'Mission neu starten': 'Restart mission', 'Wirklich von vorn?': 'Really start over?', 'Rechtsklick: die ganze Gruppe': 'Right-click: the whole group',
  'Kein Nachladen; Granaten und Minen gehen nicht aus': 'No reloading; grenades and mines never run out', 'Der Überzeugungsstrahler wirkt sofort auf jeden': 'The Persuadertron works on everyone at once',
  'Entf': 'Del', 'Einfg': 'Ins', 'Bild auf': 'Page Up', 'Bild ab': 'Page Down', 'Pos1': 'Home', 'Ende': 'End', 'Leertaste': 'Space', 'Eingabe': 'Enter', 'Rücktaste': 'Backspace', 'Umschalt links': 'Left Shift', 'Umschalt rechts': 'Right Shift', 'Strg links': 'Left Ctrl', 'Strg rechts': 'Right Ctrl', 'Alt links': 'Left Alt', 'Alt rechts': 'Right Alt', 'Feststelltaste': 'Caps Lock',
  'Linke Maustaste': 'Left mouse button', 'Rechte Maustaste': 'Right mouse button', 'Mausrad': 'Mouse wheel', 'Ziffernblock': 'Numpad',
  'gehen, auswählen': 'move, select', 'schießen': 'fire', 'Waffe ablegen': 'Drop weapon', 'Selbstzerstörung': 'Self-destruct', 'Strg + Klick auf Nummer': 'Ctrl + click on number', 'in die Gruppe': 'add to the group', 'Rechtsklick auf Waffe': 'Right-click on weapon', 'die ganze Gruppe zieht sie oder steckt sie weg': 'the whole group draws it or puts it away',
  'näher und weiter': 'zoom in and out', 'Gebäude durchsichtig': 'See through buildings', 'Suchimpuls': 'Scanner pulse', 'Mission neu beginnen': 'Restart the mission', 'Vollbild': 'full screen', '7 und 1 Sounds, 9 und 3 Musik': '7 and 1 sounds, 9 and 3 music',
  'Beine': 'Legs', 'Arme': 'Arms', 'Körper': 'Body', 'Hirn': 'Brain', 'Haut': 'Skin', 'Auftrag': 'Mission', 'Weltkarte': 'World map',
  'Stufe': 'Level', 'von': 'of', 'Nicht umgebaut': 'Unmodified', 'Weitergeben': 'Hand over', 'Alle aktiven': 'All active', 'So viele gehen mit in den Einsatz': 'This many go on the mission', 'Kauf und Verkauf gelten für alle, die mitgehen': 'Buying and selling applies to everyone who goes', 'Einer muss mitgehen': 'Someone has to go', 'Es gehen schon vier mit': 'Four are going already', 'Wer bekommt sie?': 'Who gets it?', 'Alle anderen haben sie schon oder keinen Platz': 'Everyone else has it already or has no room', 'Oder die Waffe auf einen Agenten ziehen': 'Or drag the weapon onto an agent', 'Braucht Körper': 'Needs body', 'ab Körper': 'needs body', 'Einbaubar': 'Available', 'Voraussetzung fehlt': 'Requirement missing', 'Nicht erforscht': 'Not researched', 'Eingebaut': 'Installed', 'Lässt sich einbauen': 'Can be installed', 'Es ist schon eine höhere Stufe eingebaut': 'A higher level is already installed',
  'Kältekammern': 'Cryo chamber', 'Ausrüstung': 'Equipment', 'Forschung': 'Research', 'Unbewaffnet': 'Unarmed', 'Geht mit in den Einsatz': 'Goes on the mission', 'Bleibt hier': 'Stays behind',
  'Preis': 'Price', 'Verkauf': 'Resale', 'Wirkung': 'Damage', 'Reichweite': 'Range', 'Energieverbrauch': 'Energy use',
  'Verkaufen': 'Sell', 'Kaufen': 'Buy', 'Kein Platz mehr': 'No room left', 'Zu wenig Geld': 'Not enough money', 'Frei': 'Empty', 'Waffenkammer': 'Armoury',
  'Noch nicht erforscht': 'Not researched yet', 'Schon eingebaut': 'Already fitted', 'Einbauen': 'Fit', 'Umbau': 'Mods',
  'Waffen': 'Weapons', 'Hier wartet ein Einsatz.': 'A mission is waiting here.', 'Hier gibt es keinen Einsatz.': 'There is no mission here.', 'Es gehen': 'Going',
  'Einsatz starten': 'Start mission', 'Nachricht': 'Message', 'Aufklärung': 'Intelligence', 'Noch nichts bekannt.': 'Nothing known yet.', 'Mehr gibt es nicht zu erfahren.': 'There is nothing more to learn.', 'Info kaufen': 'Buy intel', 'Eingang': 'Inbox',
  'Keine Post.': 'No mail.', 'Annehmen': 'Accept', 'Körperteile': 'Body parts', 'Hier gibt es gerade nichts zu erforschen.': 'There is nothing to research here right now.', 'Kosten je Tag': 'Cost per day', 'Stoppen': 'Stop', 'Läuft': 'Running',
  'Starten': 'Start', 'Labor': 'Laboratory', 'Läuft gerade': 'In progress', 'Noch etwa': 'About', 'Tag': 'day', 'Tage': 'days', 'Geld je Tag': 'Funding per day',
  'Automatisch weiterforschen': 'Continue research automatically', 'Spielstand laden': 'Load game', 'Spielstände': 'Saved games', 'Neuer Spielstand': 'New save', 'Es gibt noch keine Spielstände.': 'There are no saved games yet.', 'Zurück': 'Back', 'Laden': 'Load',
  'Speichern': 'Save', 'Überschreiben?': 'Overwrite?', 'Ton und Bild': 'Sound and picture', 'Grafik und Cheats': 'Graphics and cheats', 'Ein-Leben-Spiel: Gespeichert wird von selbst nach jedem Einsatz.': 'One-life game: saved automatically after every mission.', 'Neues Spiel mit nur einem Leben': 'New game with only one life', 'Jetziges Spiel verwerfen?': 'Discard the current game?',
  'Abmelden': 'Log out', 'Ohne Speichern abmelden?': 'Log out without saving?', 'Neue Kampagne': 'New campaign', 'Beenden': 'Quit', 'Wirklich beenden?': 'Really quit?', 'Anmeldung': 'Login', 'Dein Name': 'Your name',
  'Agenten des Konzerns halten die Ordnung aufrecht': 'Corporate agents keep order', 'Eiferer wollen die Welt vom Chip befreien': 'Zealots want to free the world from the chip', 'Post öffnen': 'Open mail',
  'Abschlussbesprechung': 'Debriefing', 'Post': 'Mail', 'Nächste Nachricht öffnen': 'Open the next message', 'Keine neue Post': 'No new mail',
  'Übersicht': 'Overview', 'Abbrechen': 'Cancel', 'Meldung': 'Notice', 'Einsatz wird geladen …': 'Loading mission …', 'Musik': 'Music',
  'Stimmung: links ruhig, rechts angriffslustig': 'Mood: calm on the left, aggressive on the right',
  'Agent wählen · mit Strg in die Gruppe': 'Select agent · Ctrl adds to the group', 'Gruppe auflösen': 'Break up the group', 'Alle folgen diesem Agenten': 'Everyone follows this agent', 'Aus der Gruppe nehmen': 'Remove from the group', 'In die Gruppe holen': 'Add to the group',
  'Überzeugungskraft: Zivilisten zählen 1, Polizisten 2, Söldner 3, Agenten 5': 'Persuasion power: civilians count 1, police 2, mercenaries 3, agents 5',
  'Energieschild einschalten: schützt, kostet Energie': 'Switch energy shield on: protects, drains energy', 'Energieschild ausschalten': 'Switch energy shield off', 'Medipack benutzen': 'Use medikit', 'Wärmesicht': 'Thermal vision',
  'Dein Weg in den Einsatz': 'Your way into the mission', 'neue Nachricht': 'new message', 'neue Nachrichten': 'new messages', 'Noch kein Auftrag': 'No mission yet', 'Auftrag öffnen': 'Open mission', 'Agenten vorbereiten': 'Prepare your agents', 'Agent geht mit': 'agent is going', 'Agenten gehen mit': 'agents are going', 'ohne Waffe': 'unarmed', 'Aufbrechen': 'Set off', 'Es wartet ein Einsatz in': 'A mission is waiting in', 'Auftrag lesen': 'Read your orders', 'Noch kein Einsatz auf der Weltkarte': 'No mission on the world map yet', 'Zur Weltkarte': 'Go to world map', 'Überzeugte': 'Persuaded', 'Menü der Überzeugten': 'Persuaded people menu', 'Schließt das Menü, die Maus steuert wieder die Agenten': 'Closes the menu, the mouse controls the agents again', 'Öffnet das Menü. Nur dann lassen sie sich anklicken': 'Opens the menu. Only then can they be clicked', 'Klick auf Überzeugte': 'Click on persuaded people', 'einzeln steuern, mit Strg mehrere': 'control them one by one, Ctrl for several', 'Zivilisten': 'Civilians', 'Kirche': 'Church', 'Punks': 'Punks', 'Söldner': 'Mercenaries', 'Polizei': 'Police', 'Folgt': 'Following', 'Unterwegs': 'On the way', 'Hält die Stellung': 'Holding position', 'Greift an': 'Attacking', 'Holt etwas': 'Fetching something', 'Folgen': 'Follow', 'Halt': 'Hold', 'Kommen zurück, folgen wieder und ziehen ihre Waffe wie der Agent': 'Come back, follow again and draw their weapons as the agent does', 'Bleiben stehen, wo sie sind': 'Stay where they are',
  'KOFFER': 'CASE', 'Freigeben': 'Release', 'Lässt sie gehen. Gegner sind danach wieder Gegner': 'Lets them go. Enemies become enemies again', 'Waffe wegstecken': 'Put weapon away', 'Waffe ziehen': 'Draw weapon',
};
let language = 'de';
const tr = text => language === 'en' ? ENGLISH[text] ?? text : text;

// die festen Texte der Seite mit ihrem deutschen Wortlaut
const FIXED = [];
for (const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_ALL); walk.nextNode();) {
  const n = walk.currentNode;
  if (n.nodeType === Node.TEXT_NODE && ENGLISH[n.data.trim()]) { const text = n.data.trim(); FIXED.push(() => { n.data = tr(text); }); }
  if (n.ariaLabel && ENGLISH[n.ariaLabel]) { const text = n.ariaLabel; FIXED.push(() => { n.ariaLabel = tr(text); }); }
  if (n.title && ENGLISH[n.title]) { const text = n.title; FIXED.push(() => { n.title = tr(text); }); }
}
function speak(code) {
  language = code;
  document.documentElement.lang = code;
  for (const f of FIXED) f();
}
