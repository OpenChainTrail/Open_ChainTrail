//! The case commands: each is the case store's own method of that name.

use crate::AppService;
use crate::error::{Result, ServiceError};
use crate::{cases, verify};

/// Case files (ADR-0013): one method per UI command, as for everything else.
impl AppService {
    pub(crate) fn case_store(&self) -> Result<&cases::CaseStore> {
        self.cases.as_ref().ok_or_else(|| {
            ServiceError::internal("no user data folder found, so cases cannot be kept")
        })
    }

    pub fn case_list(&self) -> Result<cases::CaseListView> {
        Ok(self.case_store()?.list())
    }

    pub fn case_create(&self, req: cases::CaseCreateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.create(req)
    }

    pub fn case_get(&self, req: cases::CaseIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.get(&req.id)
    }

    pub fn case_update(&self, req: cases::CaseUpdateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.update(req)
    }

    pub fn case_delete(&self, req: cases::CaseIdRequest) -> Result<()> {
        self.case_store()?.delete(&req.id)
    }

    /// Save a trace (its request and the result as shown) into a case, with the facts it
    /// read when this run still holds them (so it can be verified later).
    pub fn case_add_trace(&self, req: cases::CaseAddTraceRequest) -> Result<cases::CaseFile> {
        let held = req.view["data"]["evidence"]
            .as_str()
            .and_then(|id| Some((self.evidence.get(id)?, self.evidence.check(id))));
        // A check made before saving is recorded with the trace, when the facts checked are
        // those of the trace being saved (at least its starting transaction).
        let checked = held
            .as_ref()
            .filter(|(e, _)| verify::evidence_fits(e, &req.request))
            .and_then(|(_, check)| *check);
        // Saved with the facts of this very trace: a check run on its page afterwards is
        // recorded in the case too ("save, then verify" left the case unverified).
        let saved_from = held
            .as_ref()
            .filter(|(e, _)| verify::evidence_fits(e, &req.request))
            .and_then(|_| req.view["data"]["evidence"].as_str().map(str::to_string));
        let evidence = held.map(|(e, _)| e.to_file());
        let case = req.id.clone();
        let file = self.case_store()?.add_trace_with(req, evidence, checked)?;
        // Saved traces are appended.
        if let (Some(id), Some(added)) = (saved_from, file.traces.last()) {
            self.evidence.note_saved(&id, &case, &added.id);
            // Checked before it was saved: the check itself is kept with it too.
            if let Some(v) = self.evidence.verification(&id) {
                self.keep_check_of_run(&id, &case, &added.id, &v);
            }
        }
        Ok(file)
    }

    pub fn case_trace(&self, req: cases::CaseTraceRequest) -> Result<cases::CaseTraceView> {
        self.case_store()?.trace(&req.id, &req.trace)
    }

    pub fn case_update_trace(&self, req: cases::CaseUpdateTraceRequest) -> Result<cases::CaseFile> {
        self.case_store()?.update_trace(req)
    }

    pub fn case_workspace(&self, req: cases::CaseIdRequest) -> Result<cases::CaseWorkspace> {
        self.case_store()?.workspace(&req.id)
    }

    pub fn case_set_workspace(
        &self,
        req: cases::CaseWorkspaceRequest,
    ) -> Result<cases::CaseWorkspace> {
        self.case_store()?.set_workspace(req)
    }

    pub fn case_save_finding(&self, req: cases::CaseFindingRequest) -> Result<cases::CaseFile> {
        self.case_store()?.save_finding(req)
    }

    pub fn case_remove_finding(&self, req: cases::CaseFindingIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_finding(req)
    }

    pub fn case_add_bookmark(&self, req: cases::CaseBookmarkRequest) -> Result<cases::CaseFile> {
        self.case_store()?.add_bookmark(req)
    }

    pub fn case_remove_bookmark(
        &self,
        req: cases::CaseBookmarkIdRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.remove_bookmark(req)
    }

    /// Keep a picture in a case: a snip of a saved trace's view, or one the investigator
    /// supplied (ADR-0075).
    pub fn case_picture_add(&self, req: cases::CasePictureAddRequest) -> Result<cases::CaseFile> {
        self.case_store()?.add_picture(req)
    }

    pub fn case_picture_update(
        &self,
        req: cases::CasePictureUpdateRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.update_picture(req)
    }

    pub fn case_pictures_order(
        &self,
        req: cases::CasePicturesOrderRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.order_pictures(req)
    }

    pub fn case_picture_remove(&self, req: cases::CasePictureIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_picture(req)
    }

    /// A picture's file, handed out only while it gives its fingerprint.
    pub fn case_picture_image(
        &self,
        req: cases::CasePictureIdRequest,
    ) -> Result<cases::PictureImageView> {
        self.case_store()?.picture_image(req)
    }

    pub fn case_activity(
        &self,
        req: cases::CaseActivityRequest,
    ) -> Result<cases::CaseActivityView> {
        self.case_store()?.activity(req)
    }

    pub fn case_log(&self, req: cases::CaseLogRequest) -> Result<()> {
        self.case_store()?.log(req)
    }

    /// Search the cases on this computer (ADR-0036 stage 3).
    pub fn case_search(&self, req: cases::CaseSearchRequest) -> Result<cases::CaseSearchView> {
        self.case_store()?.search(req)
    }

    pub fn case_remove_trace(&self, req: cases::CaseTraceRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_trace(&req.id, &req.trace)
    }

    /// Write or remove a note on an address or transaction in a case.
    pub fn case_annotate(&self, req: cases::CaseAnnotateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.annotate(req)
    }

    /// The whole case in one file (to keep with other records or open on another computer).
    pub fn case_export(&self, req: cases::CaseExportRequest) -> Result<cases::CaseExport> {
        self.case_store()?.export(&req.id, req.without_about)
    }

    /// Add an exported case as a new case.
    pub fn case_import(&self, req: cases::CaseImportRequest) -> Result<cases::CaseFile> {
        self.case_store()?
            .import(cases::ImportText::from_request(req.bundle)?)
    }
}
