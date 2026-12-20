use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};
use std::fmt::Display;
use tsync::tsync;

/// The plans a team can buy for Deploy, as the API names them.
pub const DEPLOY_PAID_PLANS: [&str; 2] = ["pro", "team"];

/// Which Deploy tier a tenant is on. Integers match the API.
#[derive(Deserialize_repr, Serialize_repr, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
#[tsync]
pub enum DeployTier {
    Hobby = 0,
    Pro = 1,
    Team = 2,
    Enterprise = 3,
    FirstParty = 4,
}

impl Display for DeployTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeployTier::Hobby => write!(f, "hobby"),
            DeployTier::Pro => write!(f, "pro"),
            DeployTier::Team => write!(f, "team"),
            DeployTier::Enterprise => write!(f, "enterprise"),
            DeployTier::FirstParty => write!(f, "first party"),
        }
    }
}

/// A tenant's Deploy plan and how much of it is used.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct DeployPlan {
    pub tier: DeployTier,
    /// `None` means unlimited.
    pub app_limit: Option<u32>,
    pub apps_used: u32,
    pub hosted_sites: bool,
    pub custom_domains: bool,
    /// Whether the team has a payment method saved. On the free plan, a saved
    /// method is what turns managed sites on. Older servers omit it.
    #[serde(default)]
    pub payment_method_on_file: bool,
    /// The Deploy subscription's status, if the tenant has one.
    pub subscription_status: Option<String>,
}

/// Response of the checkout and billing portal calls: a page to open in a
/// browser.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct BillingUrl {
    pub url: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_a_hobby_plan_with_integer_tier() {
        let plan: DeployPlan = serde_json::from_value(json!({
            "tier": 0, "app_limit": 1, "apps_used": 1, "hosted_sites": false,
            "custom_domains": false, "subscription_status": null
        }))
        .expect("plan parses");

        assert_eq!(plan.tier, DeployTier::Hobby);
        assert_eq!(plan.app_limit, Some(1));
        assert_eq!(plan.subscription_status, None);
        assert!(!plan.payment_method_on_file);
    }

    #[test]
    fn unlimited_tiers_have_no_app_limit() {
        let plan: DeployPlan = serde_json::from_value(json!({
            "tier": 4, "app_limit": null, "apps_used": 12, "hosted_sites": true,
            "custom_domains": true, "subscription_status": "active"
        }))
        .expect("plan parses");

        assert_eq!(plan.tier, DeployTier::FirstParty);
        assert_eq!(plan.app_limit, None);
    }

    #[test]
    fn tier_integers_match_the_api() {
        for (tier, value) in [
            (DeployTier::Hobby, 0),
            (DeployTier::Pro, 1),
            (DeployTier::Team, 2),
            (DeployTier::Enterprise, 3),
            (DeployTier::FirstParty, 4),
        ] {
            assert_eq!(
                serde_json::to_value(tier).expect("serializes"),
                json!(value)
            );
        }
    }

    #[test]
    fn reads_payment_method_on_file_when_the_server_sends_it() {
        let plan: DeployPlan = serde_json::from_value(json!({
            "tier": 0, "app_limit": 1, "apps_used": 1, "hosted_sites": true,
            "custom_domains": false, "payment_method_on_file": true,
            "subscription_status": null
        }))
        .expect("plan parses");

        assert!(plan.payment_method_on_file);
        assert!(plan.hosted_sites);
    }
}
