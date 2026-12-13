use serde::{Deserialize, Serialize};
use tsync::tsync;

/// A payment method saved on a tenant (team). `kind` is the payment method
/// type reported by the billing provider (`card`, `link`, `paypal`, ...), so
/// it stays a string rather than an enum: new types must not break parsing.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct PaymentMethod {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub is_default: bool,
    pub brand: Option<String>,
    pub last4: Option<String>,
    pub exp_month: Option<u8>,
    pub exp_year: Option<u16>,
    /// Payer email for PayPal and Link.
    pub email: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct PaymentMethodList {
    pub payment_methods: Vec<PaymentMethod>,
}

/// Response of the set-default and remove calls.
#[derive(Serialize, Deserialize, Debug, Clone)]
#[tsync]
pub struct PaymentMethodRef {
    pub id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_card_paypal_and_link_entries() {
        let list: PaymentMethodList = serde_json::from_value(json!({
            "payment_methods": [
                { "id": "pm_1", "type": "card", "is_default": true,
                  "brand": "visa", "last4": "4242", "exp_month": 4, "exp_year": 2030 },
                { "id": "pm_2", "type": "paypal", "is_default": false, "email": "a@example.com" },
                { "id": "pm_3", "type": "link", "email": "b@example.com" }
            ]
        }))
        .unwrap();

        assert_eq!(list.payment_methods.len(), 3);
        assert!(list.payment_methods[0].is_default);
        assert_eq!(list.payment_methods[0].last4.as_deref(), Some("4242"));
        assert_eq!(list.payment_methods[1].kind, "paypal");
        assert!(!list.payment_methods[2].is_default);
    }

    #[test]
    fn parses_an_unknown_type_without_failing() {
        let method: PaymentMethod =
            serde_json::from_value(json!({ "id": "pm_9", "type": "sepa_debit" })).unwrap();
        assert_eq!(method.kind, "sepa_debit");
    }
}
