//! Explicit exports, opt-in library writes and safe close handling.
use crate::app::{App, Msg, Page};
use crate::doc::DocKind;
use crate::util;
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use std::path::Path;

impl App {
    fn wait_for_save(&mut self, i: usize) {
        if let Some(job) = self.saving.remove(&self.docs[i].id) {
            let _ = job.join();
        }
    }

    fn set_library_target(&mut self, i: usize) {
        let dir = self.settings.library();
        let d = &mut self.docs[i];
        if d.lib_path.parent() != Some(dir.as_path()) {
            d.lib_path = util::unique_base(&dir, &self.settings.file_prefix);
        }
    }

    pub fn save_doc_bg(&mut self, i: usize) {
        let d = &self.docs[i];
        if d.kind == DocKind::Gif
            || self.saving.contains_key(&d.id)
            || !self.settings.auto_library
            || self.shot.is_some()
        {
            return;
        }
        self.set_library_target(i);
        let d = &self.docs[i];
        let (id, rev, base, objs, path) = (
            d.id,
            d.rev,
            d.base.clone(),
            d.objs.clone(),
            d.lib_path.clone(),
        );
        let tx = self.tx.clone();
        let job = std::thread::spawn(move || {
            let result =
                util::save_library_image(&path, &base, &objs).map(|img| util::thumb(&img, 160));
            let _ = tx.send(Msg::Saved { id, rev, result });
        });
        self.saving.insert(id, job);
    }

    fn save_to_library(&mut self, i: usize) -> Result<(), String> {
        if self.shot.is_some() {
            return Ok(());
        }
        self.wait_for_save(i);
        self.set_library_target(i);
        let d = &mut self.docs[i];
        if d.kind == DocKind::Gif {
            let p = util::library_path(&d.lib_path, "gif");
            util::save_gif(&d.gif_frames, &p)?;
        } else {
            util::save_library_image(&d.lib_path, &d.base, &d.objs)?;
        }
        d.saved_rev = d.rev;
        self.lib_dirty = true;
        self.lib_thumbs.clear();
        self.lib_requested.clear();
        Ok(())
    }

    pub fn save_all_to_library(&mut self) {
        for i in 0..self.docs.len() {
            if let Err(e) = self.save_to_library(i) {
                self.set_status(format!("Speichern fehlgeschlagen: {e}"));
                return;
            }
        }
        self.set_status("Alle Dokumente in der Bibliothek gesichert");
    }

    fn confirm_close(&mut self, i: usize) -> bool {
        self.wait_for_save(i);
        if !self.docs[i].dirty() || self.shot.is_some() {
            return true;
        }
        if self.settings.auto_library && self.docs[i].kind == DocKind::Image {
            match self.save_to_library(i) {
                Ok(()) => return true,
                Err(e) => {
                    self.set_status(format!("Bibliothek nicht verfügbar: {e}"));
                    self.settings.auto_library = false;
                    self.settings_dirty = true;
                }
            }
        }
        let answer = MessageDialog::new()
            .set_title("ScreenCraft · Ungespeicherte Änderungen")
            .set_description(format!("Möchtest du „{}“ vor dem Schließen speichern?\n\nBeim Verwerfen gehen ungespeicherte Änderungen verloren.",self.docs[i].name))
            .set_level(MessageLevel::Warning)
            .set_buttons(MessageButtons::YesNoCancel)
            .show();
        match answer {
            MessageDialogResult::Yes => {
                self.switch_doc(i);
                self.save_as();
                !self.docs[i].dirty()
            }
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    pub fn allow_exit(&mut self) -> bool {
        for i in 0..self.docs.len() {
            if !self.confirm_close(i) {
                return false;
            }
        }
        true
    }

    pub fn close_doc(&mut self, i: usize) {
        if i < self.docs.len() && self.confirm_close(i) {
            self.forget_doc(i);
        }
    }

    pub fn remove_entry(&mut self, path: &Path, files: &[std::path::PathBuf]) {
        if path.parent() != Some(self.settings.library().as_path()) {
            return;
        }
        let stem = path.with_extension("");
        let gif = path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("gif"));
        let affected: Vec<_> = self
            .docs
            .iter()
            .enumerate()
            .filter(|(_, d)| {
                (d.lib_path == stem && (d.kind == DocKind::Gif) == gif)
                    || d.external_path.as_ref().is_some_and(|p| files.contains(p))
            })
            .map(|(i, _)| i)
            .collect();
        for &i in &affected {
            self.wait_for_save(i);
        }
        self.lib_requested.clear();
        self.lib_thumbs.clear();
        self.lib_dirty = true;
        for file in files {
            if let Err(e) = std::fs::remove_file(file) {
                self.set_status(format!("Löschen nicht vollständig: {e}"));
                return;
            }
        }
        for i in affected.into_iter().rev() {
            self.forget_doc(i);
        }
        self.page = Page::Library;
        self.set_status("Aus der Bibliothek gelöscht");
    }
}
