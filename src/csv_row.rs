//! BCCSU projection. Keep receiver vocabulary separate from the Results JSON.
use super::{AdverseEvents, Catalogue, Consumption, Payload, Reporting};
use crate::{DEFAULT_PURCHASE_CITY, StripResult};

const fn yes(value: bool) -> &'static str {
    if value { "Yes" } else { "No" }
}

const fn strip(value: StripResult) -> &'static str {
    match value {
        StripResult::NotUsed => "Not Used",
        StripResult::Positive => "Positive",
        StripResult::Negative => "Negative",
        StripResult::Invalid => "Invalid",
    }
}

// Catalogue post IDs and official labels are the structured identities available
// locally. Free-text Other and Unknown have no catalogue ID.
fn substance<'a>(
    catalogue: &'a Catalogue,
    token: &'a str,
    other: Option<&'a str>,
) -> (&'a str, &'a str) {
    if token == "other" {
        return ("", other.unwrap_or("Other"));
    }
    token
        .parse()
        .ok()
        .and_then(|id| catalogue.get(id))
        .map_or(("", "Unknown"), |record| (token, record.label.as_str()))
}

impl Payload<'_> {
    pub(super) fn csv_row(
        &self,
        catalogue: &Catalogue,
        report: &Reporting,
        notes: Option<&str>,
    ) -> Vec<String> {
        let (expected, label) = substance(
            catalogue,
            &self.expected_substance,
            self.sold_as_other.as_deref(),
        );
        // Same rule as Import::expectedField after catalogue validation.
        let matched =
            !expected.is_empty() && self.results.iter().any(|row| row.substance == expected);
        let usage = match self.pre_post_consumption {
            Consumption::Pre => "pre",
            Consumption::Post => "post",
            Consumption::Unanswered => "n/a",
        };
        let adverse = match self.adverse_events {
            AdverseEvents::Yes => "yes",
            AdverseEvents::No => "no",
            AdverseEvents::Unanswered => "na",
        };
        let mut row = vec![
            String::new(),
            self.submission_number.clone(),
            self.visit.to_string(),
            report.visit_date.clone(),
            self.site.to_ascii_uppercase(),
            self.city.unwrap_or(DEFAULT_PURCHASE_CITY).into(),
            report.province.clone(),
            report.technician.clone(),
            if report.intake.mail_in {
                "True"
            } else {
                "False"
            }
            .into(),
            "False".into(),
            String::new(),
            usage.into(),
            label.into(),
            expected.into(),
            self.texture_other.as_deref().unwrap_or(self.texture).into(),
            self.colour_other.as_deref().unwrap_or(self.colour).into(),
            yes(matched).into(),
            yes(report.intake.alert_recommended).into(),
            yes(report.technician_witness_disposal).into(),
            yes(report.saved_for_confirmatory).into(),
            String::new(), // Lab remains local to the form and WordPress.
            yes(report.intake.flag_for_review).into(),
            adverse.into(),
            String::new(), // Adverse event categories are pending.
            self.advertse_events_yes_other.clone().unwrap_or_default(),
        ];
        for result in &self.results {
            let (id, name) = substance(catalogue, &result.substance, result.other.as_deref());
            row.push(id.into());
            row.push(name.into());
            row.push(
                result
                    .percentage
                    .strip_suffix('%')
                    .unwrap_or_default()
                    .into(),
            );
        }
        row.resize(55, String::new());
        row.extend([
            strip(self.strips.fentanyl).into(),
            strip(self.strips.benzodiazepines).into(),
            strip(self.strips.lysergamide).into(),
            notes.unwrap_or_default().to_owned(),
            format!("{}.0", self.submission_number),
        ]);
        row
    }
}
