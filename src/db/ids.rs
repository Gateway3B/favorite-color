use g3_auth::RecordId;

/// Anything that knows its own record id.
///
/// Useful for generic helpers over rows — deduplicating a list, keying a
/// `for` loop in `rsx!`, diffing a fetched page against what is on screen —
/// without each one needing its own concrete type.
///
/// `allow(dead_code)` rather than a call site invented to satisfy the lint:
/// this is API surface for your code, and the example screens happen to reach
/// for `record_key` directly. Delete the attribute the first time something
/// generic uses it.
#[allow(
    dead_code,
    reason = "Shared definitions are used by selected platform, server or test builds."
)]
pub trait Id {
    fn get_id(&self) -> RecordId;
}

macro_rules! impl_id {
    ($struct:ident) => {
        impl $crate::db::Id for $struct {
            fn get_id(&self) -> g3_auth::RecordId {
                self.id.clone()
            }
        }
    };
}

pub(crate) use impl_id;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::User;
    use surrealdb_types::Datetime;

    #[test]
    fn every_row_type_reports_its_own_id() {
        let user = User {
            id: RecordId::new("user", "u1"),
            handle: "someone".to_string(),
            display_name: "Someone".to_string(),
            email: None,
            appearance_mode: crate::db::AppearanceMode::Auto,
            color_scheme: crate::db::ColorScheme::Auto,
            created_at: Datetime::default(),
        };
        // The point of the trait: one signature over every row type.
        fn key_of(row: &impl Id) -> String {
            crate::db::record_key(&row.get_id())
        }

        assert_eq!(key_of(&user), "u1");
    }
}
