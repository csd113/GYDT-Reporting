//! Shared input to the Results payload and the daily CSV projection.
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

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reporting {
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
