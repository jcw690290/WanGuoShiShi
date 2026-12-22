#![no_std]
//! Shared wire contracts. The modes consume committed office changes.
//! Only the people plugin can schedule changes.
extern crate alloc;
use alloc::string::String;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(target_arch = "wasm32")]
mod mode;
#[cfg(target_arch = "wasm32")]
pub use mode::handle;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Office {
    pub person: u8,
    pub in_office: bool,
    pub terms: u32,
}
impl Office {
    pub fn initial() -> Self {
        Self {
            person: 1,
            ..Self::default()
        }
    }

    pub fn valid(self) -> bool {
        matches!(self.person, 1 | 2) && (!self.in_office || self.terms > 0)
    }

    pub fn change(self, choice: u64) -> Option<Self> {
        Some(match choice {
            1 | 2 if self.terms == 0 => Self {
                person: choice as u8,
                ..self
            },
            3 if !self.in_office => Self {
                in_office: true,
                terms: self.terms.checked_add(1)?,
                ..self
            },
            4 if self.in_office => Self {
                in_office: false,
                ..self
            },
            _ => return None,
        })
    }
}

pub fn country<'a>(config: &'a Value, opening: &'a Value) -> Option<&'a str> {
    let countries = opening["countries"].as_array()?;
    let country = match config.as_object()?.len() {
        0 => countries.first()?.as_str()?,
        1 => config.get("country")?.as_str()?,
        _ => return None,
    };
    (!country.is_empty() && countries.iter().any(|v| v == country)).then_some(country)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mode {
    pub country: String,
    pub office: Option<Office>,
    pub won: bool,
}

impl Mode {
    // Never infer authorization from the target package ID or from an actor in
    // a command payload. Only the host supplies actor and resolved service.
    pub fn permitted(&self, request: &Value) -> Result<(), &'static str> {
        let actor = request["actor"].as_str();
        if !matches!(actor, Some("player" | "ai")) || request["schema"] != 1 {
            return Err("unsupported_request");
        }
        let args = &request["payload"];
        match (request["service"].as_str(), request["name"].as_str()) {
            (Some("official.economy.regional"), Some("tax")) => {
                if self.office.is_some_and(|o| !o.in_office) {
                    return Err("not_in_office");
                }
                if args["country"].as_str() != Some(&self.country) {
                    return Err("foreign_country");
                }
                Ok(())
            }
            (Some("official.world"), Some("transfer")) if self.office.is_none() => {
                if args["owner"].as_str() != Some(&self.country) {
                    return Err("foreign_country");
                }
                Ok(())
            }
            (Some("game.people"), Some("office"))
                if self.office.is_some() && actor == Some("player") =>
            {
                Ok(())
            }
            _ => Err("command_not_authorized"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn office_transitions_require_a_valid_term() {
        let start = Office::initial();
        assert_eq!(start.change(4), None);
        let first = start.change(2).unwrap().change(3).unwrap();
        assert_eq!(first.person, 2);
        assert_eq!(first.change(3), None);
        let former = first.change(4).unwrap();
        assert!(!former.in_office);
        assert_eq!(former.change(1), None);
        assert_eq!(former.change(3).unwrap().terms, 2);
        assert!(
            Office {
                terms: u32::MAX,
                ..former
            }
            .change(3)
            .is_none()
        );
    }

    #[test]
    fn choose_a_country_from_the_scenario() {
        let data = json!({"countries":["delta","bay"]});
        assert_eq!(country(&json!({}), &data), Some("delta"));
        assert_eq!(country(&json!({"country":"bay"}), &data), Some("bay"));
        assert_eq!(country(&json!({"country":"unknown"}), &data), None);
        assert_eq!(country(&json!({"typo":true}), &data), None);
    }

    #[test]
    fn only_bound_services_and_trusted_actors_get_access() {
        let mode = Mode {
            country: "delta".into(),
            office: None,
            won: false,
        };
        let mut request = json!({"actor":"player","service":"official.economy.regional",
            "name":"tax","schema":1,"payload":{"country":"delta"}});
        assert!(mode.permitted(&request).is_ok());
        request["actor"] = json!("admin");
        assert!(mode.permitted(&request).is_err());
        request["actor"] = json!("player");
        request["service"] = json!("");
        request["module_id"] = json!("official.economy.regional");
        assert!(mode.permitted(&request).is_err());
    }
}
