# Build und Freigabe

## Quellcode und Tests

Die Anwendung nutzt Rust, eframe und egui unter Windows x64. `src` enthält den Editor, die Windows-Aufnahme und die lokale Speicherung. `setup` ist ein eigenständiges Rust-Projekt. Beide verwenden die Ressourcenerstellung im Hauptordner und das in Rust gezeichnete Programmsymbol. Alle nötigen Quellen sind enthalten.

Führe die Tests aus der [Anleitung](../README.md) aus. Sie verwenden für die Aufnahme künstliche Bilder. Die Setup-Tests laufen ohne Administratorrechte und führen keine Systeminstallation durch. Mit den folgenden Befehlen erzeugst du zusätzlich eine Vorschau und einen Bericht zu Exportformaten, Texterkennung und Effekten.

```powershell
.\target\debug\ScreenCraft.exe --screenshot shots\editor.png | Out-Null
.\target\debug\ScreenCraft.exe --selftest shots\selbsttest | Out-Null
```

Der Vorschaumodus zeigt den leeren Editor, registriert keine globale Taste und beendet sich nach der Bildausgabe. Für weitere Ansichten vor dem Start die Umgebungsvariable `SCREENCRAFT_PREVIEW` auf `capture`, `privacy` oder `compact` setzen.

## Release erstellen

1. Prüfe, dass die Versionsnummer in beiden Cargo-Projekten übereinstimmt. Aktualisiere bei Änderungen auch die zugehörigen Lockdateien und das Änderungsprotokoll.
2. Nach Änderungen an den Abhängigkeiten mit Python ab Version 3.10 und lokal verfügbarem Cargo-Cache die Drittanbieterhinweise neu erstellen. Verwende `python tools/generate-notices.py` und anschließend `python tools/generate-notices.py --check`. Die Lizenzdatei für Chromium gehört zur in diesem Skript angegebenen AccessKit-Version.
3. Starte `Setup-erstellen.bat`. Das Skript baut beide Programme mit statischer C-Laufzeit und setzt neutrale Quellpfade für Fehlermeldungen. Es packt den Release-Build in das Setup und hängt Länge und Formatkennung an. Nur die fertige Datei im Ordner `dist` enthält das Installationspaket.
4. Erzeuge nach Prüfung der beiden Bildschirmfotos und der öffentlichen Dateien das Quellarchiv. Dazu im Hauptordner `powershell -NoProfile -File .\tools\package-source.ps1` ausführen. Das Skript nimmt nur ausdrücklich genannte Dateien auf. Ergänze die Liste, wenn neue Module hinzukommen.
5. Prüfe das Setup in einer getrennten Windows-Testumgebung. Teste Installation, Aufnahme mit der Druck-Taste, Mehrmonitorbetrieb, das Speichern bei zwei Windows-Konten, Aktualisierung und Deinstallation. Überprüfe, dass bei deaktivierter Ablage nach einer verworfenen Aufnahme keine Bibliotheksdatei entsteht.

## Veröffentlichen

Entpacke das Quellarchiv. Der enthaltene Ordner **ScreenCraft** entspricht dem Stamm des Repositorys. Die Dateien `Cargo.toml`, `README.md`, `README.en.md`, `.gitignore` und der Ordner `.cargo` gehören direkt in diese Ebene. Überprüfe die Änderungen vor dem Commit. Das Setup, das Quellarchiv und die Prüfsummen gehören als Anhänge zur passenden Version, etwa `v1.1.2`. Bewahre die Lizenz und die Hinweise zu Drittsoftware im Repository auf.

Das Setup ist unsigniert und kann einen Windows-Warnhinweis auslösen. Die SHA-256-Prüfsummen helfen beim Vergleich von Dateien. Eine Signatur des Herausgebers bieten sie nicht. Nach Änderungen an den Release-Dateien sind neue Prüfsummen erforderlich.

## Verteilung unter Windows

Das Setup verlangt Administratorrechte und installiert für alle Benutzer. Die Installation kann auch ohne Dialoge erfolgen. `/S` aktiviert diesen Modus. `/NODESKTOP` und `/NOSTARTMENU` lassen die jeweilige Verknüpfung weg. Mit `/D=` kann ein eigener lokaler, für normale Benutzer schreibgeschützter Installationsordner gewählt werden. Eine Erstinstallation benötigt einen leeren Ordner.

```powershell
.\dist\ScreenCraft-Setup-1.1.2.exe /S /NODESKTOP
```

Schließe ScreenCraft vor einem Update oder der Deinstallation. Die Entfernung erfolgt über die Windows-App-Verwaltung oder über `Deinstallieren.exe /S` im Installationsordner. Die abschließende Löschung der Deinstallationsdatei ist für den nächsten Windows-Neustart vorgesehen.

Bei einem Update sichert das Setup abweichende Begleitdateien in einem Unterordner mit dem Namen `ScreenCraft-….bak` im Programmordner. Solche Sicherungen bleiben bei der Deinstallation bestehen. Wenn eine Datei gesperrt ist, schließe die Anwendung, die darauf zugreift, und wiederhole das Update. Bei einem Konflikt mit einer fremden Verknüpfung kannst du die entsprechende Option im Setup abwählen.
