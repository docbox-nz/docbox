use sqlx::error::DatabaseError;

use crate::{DbErr, DbResult};

/// Database error extension helper to determine common types of database
/// errors that can be safely caught
pub trait DatabaseErrorExt {
    fn is_error_code(&self, error_code: &str) -> bool;

    fn is_database_does_not_exist(&self) -> bool;

    fn is_database_exists(&self) -> bool;

    fn is_table_does_not_exist(&self) -> bool;

    fn is_duplicate_record(&self) -> bool;

    fn is_restrict(&self) -> bool;
}

impl DatabaseErrorExt for &dyn DatabaseError {
    fn is_error_code(&self, error_code: &str) -> bool {
        self.code()
            .is_some_and(|code| code.to_string().eq(error_code))
    }

    fn is_database_does_not_exist(&self) -> bool {
        self.is_error_code("3D000" /* Database does not exist */)
    }

    fn is_database_exists(&self) -> bool {
        self.is_error_code("42P04" /* Duplicate database */)
    }

    fn is_table_does_not_exist(&self) -> bool {
        self.is_error_code("42P01" /* Table does not exist */)
    }

    fn is_duplicate_record(&self) -> bool {
        self.is_unique_violation()
    }

    fn is_restrict(&self) -> bool {
        self.is_error_code("23001" /* Foreign key RESTRICT violation */)
    }
}

impl DatabaseErrorExt for DbErr {
    fn is_error_code(&self, error_code: &str) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_error_code(error_code))
    }

    fn is_database_does_not_exist(&self) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_database_does_not_exist())
    }

    fn is_database_exists(&self) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_database_exists())
    }

    fn is_table_does_not_exist(&self) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_table_does_not_exist())
    }

    fn is_duplicate_record(&self) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_duplicate_record())
    }

    fn is_restrict(&self) -> bool {
        self.as_database_error()
            .is_some_and(|error| error.is_restrict())
    }
}

macro_rules! update_if_some {
    ($self:expr, $($field:ident),+ $(,)?) => {
        $(
            if let Some(value) = $field {
                $self.$field = value;
            }
        )+
    };
}

pub(crate) use update_if_some;

const MAX_PG_IDENT_BYTES: usize = 63;

///  Escapes and validates the provided ident ensuring it is safe to use in the database
pub fn db_escape_pg_ident(ident: &str) -> DbResult<String> {
    let ident = ident.trim();

    if ident.is_empty() {
        return Err(DbErr::InvalidArgument(
            "identifier cannot be empty".to_string(),
        ));
    }

    if ident.contains('\0') {
        return Err(DbErr::InvalidArgument(format!(
            "identifier \"{ident}\" contains a null terminator"
        )));
    }

    let escaped = ident.replace('"', "\\\"");

    if ident.len() > MAX_PG_IDENT_BYTES {
        return Err(DbErr::InvalidArgument(format!(
            "identifier \"{ident}\" is too long to be used in this context"
        )));
    }

    Ok(escaped)
}

///  Escapes and validates the provided password ensuring it is safe to use in the database
pub fn db_escape_pg_password(password: &str) -> DbResult<String> {
    let password = password.trim();
    if password.is_empty() {
        return Err(DbErr::InvalidArgument(
            "password cannot be empty".to_string(),
        ));
    }

    if password.contains('\0') {
        return Err(DbErr::InvalidArgument(
            "password contains a null terminator".to_string(),
        ));
    }

    let escaped = password.replace('\'', "\\\'");
    Ok(escaped)
}

pub fn pagination_value(value: u64) -> DbResult<i64> {
    i64::try_from(value).map_err(|_| {
        DbErr::InvalidArgument("pagination value exceeds the supported range".to_string())
    })
}

#[cfg(test)]
mod test {
    use crate::utils::{db_escape_pg_ident, db_escape_pg_password};

    #[test]
    fn test_db_escape_pg_ident_valid() {
        let cases = [
            ("test", "test"),
            ("test_1", "test_1"),
            ("Fancy Space Ident", "Fancy Space Ident"),
            (
                "Ident that \" must be escaped",
                "Ident that \\\" must be escaped",
            ),
        ];

        for (a, b) in cases {
            assert!(db_escape_pg_ident(a).is_ok_and(|value| value.eq(b)));
        }
    }

    #[test]
    fn test_db_escape_pg_ident_invalid() {
        let cases = [
            "testreallylongstringthatsover63charactersthatshouldfailthelengthlimitontheidentcheck",
            "badstringwithnullchar\0",
            "",
        ];

        for case in cases {
            assert!(db_escape_pg_ident(case).is_err());
        }
    }
    #[test]
    fn test_db_escape_pg_password_valid() {
        let cases = [
            ("test", "test"),
            ("test_1", "test_1"),
            ("Fancy Space Ident", "Fancy Space Ident"),
            (
                "Ident that ' must be escaped",
                "Ident that \\' must be escaped",
            ),
        ];

        for (a, b) in cases {
            assert!(db_escape_pg_password(a).is_ok_and(|value| value.eq(b)));
        }
    }

    #[test]
    fn test_db_escape_pg_password_invalid() {
        let cases = ["badstringwithnullchar\0", ""];

        for case in cases {
            assert!(db_escape_pg_password(case).is_err());
        }
    }
}
