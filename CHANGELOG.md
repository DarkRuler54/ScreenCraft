# Änderungen

## 1.1.1

- Der Editor startet ohne Beispielbild. Beim Öffnen einer Datei erscheint nur das gewählte Bild.
- Nach der Aufnahme kommt das Hauptfenster wieder in den Vordergrund. Bei aktivierter Option „Bild im Editor anzeigen“ ist das neue Bild sofort zur Bearbeitung ausgewählt.

## 1.1.0

- Einstellungen liegen unter `%LOCALAPPDATA%\ScreenCraft`. Die frühere Konfiguration im Roaming-Profil wird nicht automatisch übernommen.
- Die optionale Bibliothek liegt standardmäßig im lokalen Benutzerprofil. Vorhandene Aufnahmen unter „Dokumente“ bleiben erhalten. Den bisherigen Ordner kannst du unter **Bearbeiten → Einstellungen → Bibliothek** auswählen.
- Die automatische Bibliotheksablage und das Kopieren neuer Bilder sind beim ersten Start aus. Ungespeicherte Dokumente lösen beim Schließen eine Rückfrage aus.
- GIF-Aufnahmen bleiben ohne aktivierte Bibliothek im Arbeitsspeicher. Verwerfen schreibt keine Aufnahme. Das Schneiden überschreibt die Quelldatei erst beim Speichern.
- Beim Löschen zeigt die Bibliothek die betroffenen Dateinamen. Eigenständige GIFs bleiben beim Entfernen eines gleichnamigen Projekts erhalten.
- Das Setup enthält Datenschutz- und Lizenzhinweise. Die Deinstallation bewahrt persönliche Aufnahmen und Einstellungen. Windows kann die letzten Programmreste erst nach einem Neustart entfernen.
