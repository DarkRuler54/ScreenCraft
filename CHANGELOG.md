# Changelog

## 1.1.2

- Fixed clipboard shortcuts in the Windows editor, including image paste when Ctrl is released before V. Cutting now keeps the selection if copying fails.
- Pixel selections, copied image objects and the magnifier respect opaque covers. Fractional cover boundaries include every pixel touched by the rectangle.
- Fixed undo, redo and saved-state tracking for edits and GIF cuts. Escape cancels an unfinished polygon or drag. Closing a background document keeps the active selection.
- Window selection no longer falls back to the full screen after a missed click. Fixed the selection toolbar on small displays, narrow scrolling captures and recording controls near monitor edges.
- Capture presets respect the selected project format. Saving an image directly to the library without a preview now creates both the editable project and its PNG.
- Fixed GIF timing, transparency and first-frame playback. Completed frames remain available in the editor after an interrupted capture. ICO export preserves the original aspect ratio.
- Fixed clipping of the initial editor window on smaller work areas. Long captures can fit at lower zoom levels, and captions work on narrow images.
- Check project identifiers, versions and image dimensions on import. Explain when Windows cannot provide a matching OCR language.
- Keep the previous project when writing its companion PNG fails. An earlier automatic save no longer replaces a later manual save. Open a library PNG separately from its editable project.
- Limit concurrent library preview requests and refresh previews after a reload.
- Check for conflicting shortcuts before installation. Restore existing program files after failed copies or registration and retain locally edited documentation in a backup folder.
- Include both linked READMEs in the source archive.

## 1.1.1

- Start with an empty editor. Opening a file displays only the selected image.
- Return the main window to the foreground after capture. When preview is enabled, select the new image for editing.

## 1.1.0

- Store settings in the local Windows profile under `%LOCALAPPDATA%\ScreenCraft`. Earlier roaming settings are not migrated automatically.
- Use the local profile for the optional library. Existing captures in Documents remain in place. Select the previous folder under **Bearbeiten → Einstellungen → Bibliothek**.
- Disable automatic library storage and copying on first launch. Ask before closing unsaved documents.
- Keep GIF captures in memory when library storage is off. Discarding a recording writes no file. Trimming changes the source file only on save.
- Show affected files before removing a library entry. Keep standalone GIFs with the same base name as a deleted project.
- Include privacy and license information in the installer. Preserve user captures and settings on uninstall. Windows may remove remaining program files after a restart.
