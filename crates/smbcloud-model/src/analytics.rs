//! GresIQ Analytics: a project's websites and apps, and their reports.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A website or native app whose use is counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsSite {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub hostnames: Vec<String>,
    /// Bundle or package identifiers of native apps.
    #[serde(default)]
    pub app_identifiers: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsSiteList {
    pub sites: Vec<AnalyticsSite>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsSiteEnvelope {
    pub site: AnalyticsSite,
}

/// The fields to create or change. Fields left out are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AnalyticsSiteInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostnames: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_identifiers: Option<Vec<String>>,
}

/// Visitors are counted per day, so a range adds them up: someone who came on
/// two days counts twice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsCounts {
    pub pageviews: u64,
    pub daily_visitors: u64,
    pub clicks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsDay {
    pub date: String,
    #[serde(flatten)]
    pub counts: AnalyticsCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsValue {
    pub value: String,
    #[serde(flatten)]
    pub counts: AnalyticsCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsReportSite {
    pub id: String,
    pub name: String,
}

/// One site's numbers for a range of UTC days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalyticsReport {
    pub site: AnalyticsReportSite,
    pub from: String,
    pub to: String,
    /// Later than `from` when a filter reaches back past what is kept.
    pub complete_from: String,
    #[serde(default)]
    pub filters: BTreeMap<String, String>,
    pub totals: AnalyticsCounts,
    pub daily: Vec<AnalyticsDay>,
    /// Keyed by dimension: `path`, `referrer_host`, the `utm_*` fields, `cta`,
    /// `platform`, `app_version`.
    pub top: BTreeMap<String, Vec<AnalyticsValue>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsReportEnvelope {
    pub report: AnalyticsReport,
}

/// What a report covers. Dates are `YYYY-MM-DD`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnalyticsReportQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub utm_source: Option<String>,
    pub utm_medium: Option<String>,
    pub utm_campaign: Option<String>,
    pub platform: Option<String>,
    pub app_version: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_reads_the_counts_beside_their_date_and_value() {
        let report: AnalyticsReport = serde_json::from_str(
            r#"{"site":{"id":"a","name":"Web"},"from":"2026-01-01","to":"2026-01-02",
                "complete_from":"2026-01-01","filters":{},
                "totals":{"pageviews":2,"daily_visitors":1,"clicks":0},
                "daily":[{"date":"2026-01-01","pageviews":2,"daily_visitors":1,"clicks":0}],
                "top":{"path":[{"value":"/","pageviews":2,"daily_visitors":1,"clicks":0}]}}"#,
        )
        .unwrap();

        assert_eq!(report.daily[0].counts.pageviews, 2);
        assert_eq!(report.top["path"][0].value, "/");
    }
}
