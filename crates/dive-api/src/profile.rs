//! The checking profile a command line selects: `--compat` or `DIVE_COMPAT`.

/// A compatibility profile name other than `tlc` or `dive`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownProfile {
    /// `--compat` or `DIVE_COMPAT`.
    pub source: &'static str,
    /// The value given.
    pub value: String,
}

impl std::fmt::Display for UnknownProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} expects `tlc` or `dive`, not `{}`",
            self.source, self.value
        )
    }
}

impl std::error::Error for UnknownProfile {}

/// Whether a run uses the TLC-compatible profile. The `--compat` value
/// (`flag`) wins over `DIVE_COMPAT` (`environment`); each must be exactly
/// `tlc` or `dive`. Neither, or an empty `DIVE_COMPAT`, selects the default
/// profile.
///
/// # Errors
///
/// [`UnknownProfile`] for any other value of the one that decides, such as
/// `TLC` or `none`.
///
/// # Examples
///
/// ```
/// assert_eq!(dive_api::compat_tlc(None, None), Ok(false));
/// assert_eq!(dive_api::compat_tlc(None, Some("tlc")), Ok(true));
/// assert_eq!(dive_api::compat_tlc(Some("dive"), Some("tlc")), Ok(false));
/// assert!(dive_api::compat_tlc(None, Some("TLC")).is_err());
/// assert!(dive_api::compat_tlc(Some("none"), None).is_err());
/// ```
pub fn compat_tlc(flag: Option<&str>, environment: Option<&str>) -> Result<bool, UnknownProfile> {
    let (source, value) = match (flag, environment) {
        (Some(value), _) => ("--compat", value),
        (None, Some(value)) if !value.is_empty() => ("DIVE_COMPAT", value),
        (None, _) => return Ok(false),
    };
    match value {
        "tlc" => Ok(true),
        "dive" => Ok(false),
        _ => Err(UnknownProfile {
            source,
            value: value.to_owned(),
        }),
    }
}

/// [`compat_tlc`] with `DIVE_COMPAT` read from the process environment.
///
/// # Errors
///
/// [`UnknownProfile`] as for [`compat_tlc`]; a `DIVE_COMPAT` that is not
/// UTF-8 is unknown.
pub fn compat_tlc_from_env(flag: Option<&str>) -> Result<bool, UnknownProfile> {
    compat_tlc(flag, environment().as_deref())
}

/// `DIVE_COMPAT`, with any bytes that are not UTF-8 replaced so that such a
/// value is unknown rather than unset.
fn environment() -> Option<String> {
    std::env::var_os("DIVE_COMPAT").map(|value| value.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::compat_tlc;

    #[test]
    fn every_spelling_selects_its_profile() {
        for (profile, tlc) in [("tlc", true), ("dive", false)] {
            assert_eq!(compat_tlc(Some(profile), None), Ok(tlc));
            assert_eq!(compat_tlc(None, Some(profile)), Ok(tlc));
        }
        assert_eq!(compat_tlc(None, None), Ok(false));
        assert_eq!(compat_tlc(None, Some("")), Ok(false));
    }

    #[test]
    fn the_flag_wins_over_the_environment() {
        assert_eq!(compat_tlc(Some("dive"), Some("tlc")), Ok(false));
        assert_eq!(compat_tlc(Some("tlc"), Some("dive")), Ok(true));
        assert_eq!(compat_tlc(Some("tlc"), Some("TLC")), Ok(true));
    }

    #[test]
    fn other_names_are_unknown() {
        for value in ["TLC", "none", "", "1", "tlc "] {
            let flag = compat_tlc(Some(value), None).map_err(|e| e.to_string());
            assert_eq!(
                flag,
                Err(format!("--compat expects `tlc` or `dive`, not `{value}`"))
            );
        }
        for value in ["TLC", "none", "1"] {
            let environment = compat_tlc(None, Some(value)).map_err(|e| e.to_string());
            assert_eq!(
                environment,
                Err(format!(
                    "DIVE_COMPAT expects `tlc` or `dive`, not `{value}`"
                ))
            );
        }
    }
}
