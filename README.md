# ScreenCraft

**Deutsch** · [English](README.en.md) · [Releases](https://github.com/DarkRuler54/ScreenCraft/releases) · [Changelog](CHANGELOG.md)

**Kostenlose Bildschirmaufnahme und Bildbearbeitung für Windows x64.** ScreenCraft arbeitet lokal, ohne Anmeldung, Kaufhinweise oder Telemetrie. Mit der Druck-Taste lässt sich eine Aufnahme starten. Im Editor kannst du Pfeile, Text und nummerierte Schritte ergänzen und das Ergebnis direkt als Bild speichern.

![ScreenCraft mit leerem Editor nach dem Start](docs/editor.png)

## In drei Schritten zum ersten Bild

1. Starte die Setup-Datei aus dem Release und bestätige die Windows-Abfrage für Administratorrechte. Schließe eine bereits laufende Ausgabe vor dem Aktualisieren. Der Standardordner liegt unter „Programme“. Das Setup ist unsigniert.
2. Öffne ScreenCraft und klicke oben rechts auf **Aufnahme**. Wähle **Bild** und **Bereich**, drücke den roten Knopf und ziehe mit der Maus einen Rahmen. Falls die Druck-Taste bereits belegt ist, kannst du unter **Bearbeiten → Einstellungen → Aufnahme** ein anderes Kürzel wählen.
3. Mit **Bild im Editor anzeigen** erscheint deine Aufnahme im Vordergrund. Ergänze einen Pfeil und öffne mit **Strg+Umschalt+S** die Dateiauswahl. Wähle PNG zum Weitergeben oder ein ScreenCraft-Projekt für spätere Änderungen.

Öffnet **Druck** stattdessen das Windows-Snipping-Tool, starte die Aufnahme im ScreenCraft-Editor mit **Strg+Umschalt+C**. Mit **Strg+N** öffnest du das Aufnahmefenster. Du musst dafür keine Windows-Einstellungen ändern.

![Aufnahmefenster mit Voreinstellungen und Ausgabeoptionen](docs/aufnahme.png)

## Was ScreenCraft kann

- Bereiche, Fenster, Menüs, ganze Bildschirme, mehrere Monitore und Freihandauswahlen aufnehmen. Die Bildlaufaufnahme fügt Abschnitte einer langen Seite zusammen. Das Ergebnis hängt vom Scrollverhalten der Zielanwendung ab.
- Die Aufnahme verzögern, den Mauszeiger einblenden und eigene Voreinstellungen speichern. Windows erkennt Text lokal, wenn eine geeignete OCR-Sprache installiert ist.
- Formen, Legenden, Text, Stempel und Markierungen einfügen. Bilder zuschneiden, skalieren und mit Effekten bearbeiten. Weitere Werkzeuge stehen unter **Mehr**.
- Kurze Abläufe als animiertes GIF ohne Ton aufnehmen, pausieren, kürzen und Einzelbilder übernehmen. Die Aufnahme stoppt bei 3.000 gespeicherten Bildern oder 512 MiB Bilddaten. Eine kleinere GIF-Breite erlaubt längere Aufnahmen.
- PNG, JPEG, BMP, GIF, TIFF, WebP, ICO und TGA exportieren. Das eigene Format `.scraft` erhält die bearbeitbaren Objekte. MP4, Audio und PDF-Export sind nicht enthalten.

**Arbeiten mit Auswahlen.** Wenn du einen Pixelbereich verschiebst, ausschneidest oder löschst und er Markierungen berührt, verbindet ScreenCraft die Objekte mit dem Bild. **Strg+Z** stellt die bearbeitbaren Objekte wieder her. Auch das Entfernen von Bildern aus einem GIF lässt sich rückgängig machen.

## Datenschutz

**Automatisches Speichern und Kopieren sind standardmäßig aus.** Bilder bleiben dabei bis zur gewählten Ausgabe im Editor. Über **Hilfe → Datenschutz** erreichst du die Schalter und Ordner. Eigene Aufnahmeprofile können direkt in eine Datei oder in die Windows-Zwischenablage schreiben. Die Einstellungen liegen pro Windows-Konto unter `%LOCALAPPDATA%\ScreenCraft`.

Bearbeitbare Projekte enthalten auch verdeckte Bildinhalte. Nutze **Unschärfe → Abdecken**, prüfe das flache PNG und teile nur dieses Bild. Lies vor dem Einsatz die [Datenschutzhinweise](DATENSCHUTZ.md).

## Selbst bauen

Du benötigst einen Windows-PC mit 64-Bit-Prozessor, die Rust-Toolchain für `x86_64-pc-windows-msvc`, Visual Studio Build Tools mit der C++-Desktopentwicklung und ein Windows SDK. Der erste Build lädt die durch die beiden Cargo-Lockdateien festgelegten Abhängigkeiten. Die App selbst braucht für ihre Kernfunktionen keinen Internetzugang.

Mit einem Doppelklick auf **Setup-erstellen.bat** baust du das optimierte Programm und das Setup. Die fertige Installationsdatei liegt in `dist`. Für den Entwicklungsbuild und die Tests im entpackten Hauptordner diese Befehle in PowerShell ausführen.

```powershell
cargo build --locked
cargo test --locked
cargo test --manifest-path setup/Cargo.toml --release --locked
```

[Build und Freigabe](docs/FREIGABE.md) beschreibt die Prüfungen, den Aufbau des Quellpakets und die unbeaufsichtigte Installation. Die [Versionshinweise](CHANGELOG.md) fassen die Änderungen bis Version 1.1.2 zusammen.

## Mitmachen

Fehlerberichte sind mit Windows-Version, Anzeige-Skalierung und kurzen Schritten zum Nachstellen besonders hilfreich. Verwende nur künstliche Beispieldaten. Bitte keine privaten Bildschirmaufnahmen, Projektdateien oder Einstellungen hochladen.

Der eigene Quellcode wird unter der [MIT-Lizenz](LICENSE) bereitgestellt. Für die verwendeten Bibliotheken und eingebetteten Schriften gelten die [Hinweise zu Drittsoftware](THIRD_PARTY_NOTICES.txt).
