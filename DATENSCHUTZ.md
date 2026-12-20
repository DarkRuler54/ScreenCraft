# Datenschutz in ScreenCraft 1.1.1

ScreenCraft verarbeitet Bildschirmaufnahmen und Bilder auf dem eigenen Windows-PC. Die Anwendung hat keinen Anmeldedienst, keine Werbung, keine Telemetrie, keinen Cloud-Upload und keine automatische Update-Abfrage. Die Texterkennung nutzt die lokal installierte Windows-Sprachunterstützung.

## Was wird gespeichert?

- **Ein Bildschirmfoto oder eine GIF-Aufnahme** bleibt zunächst im Arbeitsspeicher. Bei der Bereichsauswahl wird der sichtbare Desktop zur Auswahl vorübergehend erfasst. Vertrauliche Fenster vor der Aufnahme schließen. Beim Scrollen können weitere Inhalte sichtbar werden.
- **Bibliothek und automatisches Kopieren** sind beim ersten Start aus. Über die Aufnahmeoptionen und gespeicherte Voreinstellungen kannst du gezielt kopieren oder Dateien schreiben. Die Voreinstellung „Bereich in die Zwischenablage“ kopiert das Bild sofort. Windows kann den Inhalt im Verlauf speichern, synchronisieren und anderen Programmen bereitstellen.
- **Einstellungen** liegen unter `%LOCALAPPDATA%\ScreenCraft\einstellungen.json`. Dazu gehören Design, Tastenkürzel, Ausgabeordner, Dateivorsilbe, eigene Stile und Voreinstellungen. ScreenCraft speichert darin keine Aufnahmen, OCR-Ergebnisse oder Liste zuletzt geöffneter Dateien. In Namen und Ordnerpfaden können persönliche Angaben stehen.
- **Bibliothek** liegt standardmäßig unter `%LOCALAPPDATA%\ScreenCraft\Bibliothek`. Bei aktivierter automatischer Ablage werden Bilder als bearbeitbares Projekt und PNG gespeichert. Animationen werden als GIF gespeichert. Der Befehl zum Sichern in der Bibliothek funktioniert auch bei ausgeschalteter Automatik.
- **Exporte** liegen im gewählten Ordner. Prüfe insbesondere, ob Bilderordner, Wechselmedien, Netzlaufwerke oder die Zwischenablage synchronisiert werden. Windows und andere Programme können unabhängig von ScreenCraft Vorschaubilder, zuletzt verwendete Dateien, Sicherungen oder Systemprotokolle anlegen. ScreenCraft verschlüsselt die Dateien nicht selbst.

## Vor dem Weitergeben

Ein bearbeitbares Projekt kann das gesamte ursprüngliche Bild unter einer Markierung enthalten. Für sensible Stellen im Werkzeug „Unschärfe“ die Variante „Abdecken“ verwenden und den Bereich großzügig überdecken. Als flaches PNG exportieren, das Ergebnis vor dem Weitergeben prüfen und das Projekt für dich behalten. Weichzeichnen und Verpixeln können Informationen erkennbar lassen. Kontrolliere bei GIFs alle Einzelbilder.

## Löschen und Aufbewahrung

Ungespeicherte Dokumente lassen sich beim Schließen verwerfen. Einträge in der Bibliothek per Rechtsklick löschen. Bestätige erst nach Prüfung der angezeigten Dateien. Gespeicherte Dateien bleiben bis zur Löschung erhalten. Das Abschalten der Automatik löscht bereits gespeicherte Bilder nicht.

Schließe ScreenCraft, um seine Einstellungen durch Löschen der Datei `einstellungen.json` zurückzusetzen. Prüfe vor dem Entfernen des ganzen Ordners, ob die Bibliothek noch benötigte Bilder enthält. Ältere Ausgaben können Einstellungen unter `%APPDATA%\ScreenCraft` und Bilder unter `Dokumente\ScreenCraft\Bibliothek` hinterlassen haben. Sie werden weder automatisch übernommen noch entfernt. Die Deinstallation lässt deine Daten bestehen. Exporte, Zwischenablage samt Verlauf, Sicherungen und synchronisierte Kopien bei Bedarf separat löschen. Normales Löschen ist keine sichere physische Datenvernichtung.

## Einsatz in Organisationen

Lege vor dem Aufnehmen Zweck, Rechtsgrundlage, Zugriffsrechte, Empfänger und Löschfristen fest. Prüfe Informationspflichten und schütze Gerät und Daten entsprechend dem Risiko. Erfasse nur den erforderlichen Ausschnitt. Datenschutzfreundliche Vorgaben unterstützen dich dabei. Ob der konkrete Einsatz der DSGVO entspricht, hängt auch von deiner Organisation und der Nutzung ab.

Grundlagen sind die [DSGVO, insbesondere Artikel 5, 6, 25 und 32](https://eur-lex.europa.eu/legal-content/DE/TXT/PDF/?uri=CELEX%3A32016R0679) und die [Leitlinien des Europäischen Datenschutzausschusses zu Artikel 25](https://www.edpb.europa.eu/system/files/documents/files/file1/edpb_guidelines_201904_dataprotection_by_design_and_by_default_v2.0_en.pdf).
