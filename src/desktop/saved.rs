//! Session-only coverage of fields that are not common to both exports.
//! An export of one destination must not clear edits to the other's answers.
use gydt_results_compiler::{Lab, ResultsIntake};

use super::{
    Draft,
    export::Mode,
    model::{Channel, PhotoCopy, SpectrumChoice, Strip, digest},
};

// Compare editable values only, without retaining old contact details, notes or media.
// The archive's bytes are immutable. Its selected action and lab state are session-only.
#[derive(Eq, PartialEq)]
struct FormState {
    fields: String,
    photo: Option<String>,
    spectrum: Option<SpectrumChoice>,
    intake: ResultsIntake,
    linked: bool,
}

impl FormState {
    fn capture(draft: &Draft, linked: bool) -> Option<Self> {
        let mut fields = draft.clone();
        // Choosing a folder can fill in a number after the initial tab opens.
        // Keep automatic proposals distinct from numbers edited by the operator.
        if let Some(title) = &mut fields.suggested_title
            && *title == fields.title
        {
            title.clear();
            fields.title.clear();
        }
        if let Some(visit) = &mut fields.suggested_visit
            && fields.visit == visit.to_string()
        {
            *visit = 0;
            fields.visit.clear();
        }
        fields.visit_claims = [0; 2];
        fields.exported = false;
        fields.photo = None;
        Some(Self {
            fields: digest(&serde_json::to_vec(&fields).ok()?),
            photo: draft.photo.as_ref().map(PhotoCopy::identity),
            spectrum: draft.spectrum.as_ref().map(|spectrum| spectrum.choice),
            intake: draft.results_intake(),
            linked,
        })
    }
}

#[derive(Default)]
struct WordPress {
    intake: Option<ResultsIntake>,
    medetomidine: Strip,
    photo: Option<String>,
    collection_date: Option<String>,
    shape: (String, String),
    code_word: String,
}

impl WordPress {
    fn from_draft(draft: &Draft) -> Self {
        let [_, _, medetomidine, _] = draft.strips;
        Self {
            intake: Some(draft.results_intake()),
            medetomidine,
            photo: draft.photo.as_ref().map(PhotoCopy::identity),
            collection_date: (draft.collection_date != draft.analysis_date)
                .then(|| draft.collection_date.clone()),
            shape: (draft.shape.clone(), draft.shape_other.clone()),
            code_word: draft.code_word.clone(),
        }
    }

    fn missing(&self, draft: &Draft) -> Vec<&'static str> {
        let current = Self::from_draft(draft);
        let next = draft.results_intake();
        let prior = self.intake.unwrap_or(next);
        [
            (
                prior.sample_collection != next.sample_collection,
                "collection method",
            ),
            (prior.alert != next.alert, "Alert recommended"),
            (
                prior.confirmatory != next.confirmatory,
                "Saved for confirmatory",
            ),
            (prior.flag != next.flag, "Flag for review"),
            (
                self.intake
                    .map_or(draft.intake.confirmatory_lab != Lab::None, |saved| {
                        saved.confirmatory_lab != next.confirmatory_lab
                    }),
                "confirmatory lab",
            ),
            (
                self.medetomidine != current.medetomidine,
                "Medetomidine strip",
            ),
            (self.photo != current.photo, "photo"),
            (
                self.collection_date != current.collection_date,
                "collection date",
            ),
            (self.shape != current.shape, "pill shape"),
            (self.code_word != current.code_word, "code word"),
        ]
        .into_iter()
        .filter_map(|(changed, label)| changed.then_some(label))
        .collect()
    }
}

fn intake(draft: &Draft) -> [bool; 4] {
    [
        draft.intake.mail_in,
        draft.intake.alert_recommended,
        draft.saved_for_confirmatory(),
        draft.intake.flag_for_review,
    ]
}

fn entered_contact(draft: &Draft) -> Option<(Channel, String)> {
    let address = draft.address.trim();
    (!address.is_empty()).then(|| (draft.channel, digest(address.as_bytes())))
}

#[derive(Default)]
pub(super) struct Saved {
    pub(super) revision: Option<u64>,
    form: Option<FormState>,
    wordpress: WordPress,
    daily: Option<[bool; 4]>,
    recipient: Option<(Channel, String)>,
}

impl Saved {
    pub(super) fn reopened(draft: &Draft) -> Self {
        Self {
            revision: Some(0),
            form: FormState::capture(draft, false),
            wordpress: WordPress::from_draft(draft),
            daily: draft.daily_intake,
            recipient: None,
        }
    }

    pub(super) fn started(draft: &Draft, linked: bool) -> Self {
        Self {
            form: FormState::capture(draft, linked),
            ..Self::default()
        }
    }

    pub(super) fn complete(&mut self, revision: u64, form: Option<&Draft>, linked: bool) {
        self.revision = Some(revision);
        self.form = form.and_then(|draft| FormState::capture(draft, linked));
    }

    pub(super) fn invalidate_form(&mut self) {
        self.form = None;
    }

    pub(super) fn matches_form(&self, draft: &Draft, linked: bool) -> bool {
        // A missing or unreadable comparison must keep the warning.
        self.form.is_some() && self.form == FormState::capture(draft, linked)
    }

    pub(super) fn capture(&mut self, draft: &Draft, mode: Mode, skip_draft: bool) {
        if mode != Mode::Bccsu {
            self.wordpress = WordPress::from_draft(draft);
            if !skip_draft
                && draft.channel != Channel::None
                && let Some(recipient) = entered_contact(draft)
            {
                self.recipient = Some(recipient);
            }
        }
        if mode != Mode::WordPress {
            self.daily = Some(draft.daily_intake.unwrap_or_else(|| intake(draft)));
        }
    }

    pub(super) fn omissions(&self, draft: &Draft) -> Option<String> {
        let mut messages = Vec::new();
        let daily = [
            "Mail-in",
            "Alert recommended",
            "Saved for confirmatory",
            "Flag for review",
        ]
        .into_iter()
        .zip(self.daily.into_iter().flatten().zip(intake(draft)))
        .filter_map(|(label, (prior, current))| (prior != current).then_some(label))
        .collect::<Vec<_>>();
        if !daily.is_empty() {
            messages.push(format!(
                "Unsaved BCCSU answers include {}.",
                daily.join(", ")
            ));
        }
        let wordpress = self.wordpress.missing(draft);
        if !wordpress.is_empty() {
            messages.push(format!(
                "Still missing from a WordPress ZIP — {}.",
                wordpress.join(", ")
            ));
        }
        if entered_contact(draft).is_some_and(|current| self.recipient.as_ref() != Some(&current)) {
            messages.push("Contact details have no matching client draft.".into());
        }
        (!messages.is_empty()).then(|| messages.join(" "))
    }
}
