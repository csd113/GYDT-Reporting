//! Intake answers shared by Results and BCCSU, and daily reporting details.
use jiff::{Timestamp, civil::DateTime, tz::TimeZone};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Lab {
    #[default]
    #[serde(rename = "")]
    None,
    Substance,
    #[serde(rename = "DAS")]
    Das,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Intake {
    pub mail_in: bool,
    pub alert_recommended: bool,
    pub confirmatory_lab: Lab,
    pub flag_for_review: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CollectionMethod {
    WalkIn,
    MailIn,
}

/// Only confirmed answers go into Results. Older archives may omit any answer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub struct ResultsIntake {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample_collection: Option<CollectionMethod>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alert: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmatory: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmatory_lab: Option<Lab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<bool>,
}

impl From<Intake> for ResultsIntake {
    fn from(intake: Intake) -> Self {
        Self {
            sample_collection: Some(if intake.mail_in {
                CollectionMethod::MailIn
            } else {
                CollectionMethod::WalkIn
            }),
            alert: Some(intake.alert_recommended),
            confirmatory: Some(intake.confirmatory_lab != Lab::None),
            confirmatory_lab: Some(intake.confirmatory_lab),
            flag: Some(intake.flag_for_review),
        }
    }
}

impl ResultsIntake {
    #[must_use]
    pub fn valid(self) -> bool {
        self.confirmatory_lab
            .is_none_or(|lab| self.confirmatory == Some(lab != Lab::None))
    }
}

#[derive(Clone, Debug)]
pub struct Reporting {
    pub results: ResultsIntake,
    pub visit_date: String,
    pub intake: Intake,
    pub province: String,
    pub technician: String,
    pub collected_offsite: bool,
    pub technician_witness_disposal: bool,
    pub saved_for_confirmatory: bool,
}

impl Reporting {
    #[must_use]
    pub fn new(intake: Intake, instant: Timestamp, zone: TimeZone) -> Self {
        Self {
            results: intake.into(),
            visit_date: instant
                .to_zoned_datetime(zone)
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string(),
            intake,
            province: "BC".into(),
            technician: "GYDT-tech".into(),
            collected_offsite: false,
            technician_witness_disposal: true,
            saved_for_confirmatory: intake.confirmatory_lab != Lab::None,
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        let format = "%Y-%m-%d %H:%M:%S";
        DateTime::strptime(format, &self.visit_date).is_ok_and(|date| {
            date.year() >= 1000 && date.strftime(format).to_string() == self.visit_date
        }) && self.province == "BC"
            && self.technician == "GYDT-tech"
            && !self.collected_offsite
            && self.technician_witness_disposal
            && self.saved_for_confirmatory == (self.intake.confirmatory_lab != Lab::None)
    }
}
