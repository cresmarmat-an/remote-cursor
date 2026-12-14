use std::fmt;
use std::str::FromStr;

/// A plain `major.minor.patch` release version. Pre-release tags are not versions here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("\"{0}\" is not a version like 1.2.3")]
pub struct VersionError(String);

impl FromStr for Version {
    type Err = VersionError;

    /// Accepts "1.2.3" and the tag form "v1.2.3".
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || VersionError(text.chars().take(40).collect());
        let digits = text.strip_prefix('v').unwrap_or(text);
        let mut parts = digits.split('.');
        let mut next = || -> Result<u32, VersionError> {
            let part = parts.next().ok_or_else(error)?;
            if part.is_empty() || part.len() > 9 || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(error());
            }
            part.parse().map_err(|_| error())
        };
        let version = Version {
            major: next()?,
            minor: next()?,
            patch: next()?,
        };
        if parts.next().is_some() {
            return Err(error());
        }
        Ok(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_tag_forms() {
        let expected = Version {
            major: 0,
            minor: 1,
            patch: 12,
        };
        assert_eq!("0.1.12".parse(), Ok(expected));
        assert_eq!("v0.1.12".parse(), Ok(expected));
        assert_eq!(expected.to_string(), "0.1.12");
    }

    #[test]
    fn rejects_anything_else() {
        for text in [
            "",
            "v",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1..3",
            "-1.2.3",
            "+1.2.3",
            "1.2.3-beta",
            "vv1.2.3",
            " 1.2.3",
            "9999999999.0.0",
        ] {
            assert!(
                text.parse::<Version>().is_err(),
                "{text:?} should be rejected"
            );
        }
    }

    #[test]
    fn orders_numerically() {
        let parse = |text: &str| text.parse::<Version>().unwrap();
        assert!(parse("0.1.10") > parse("0.1.9"));
        assert!(parse("0.2.0") > parse("0.1.99"));
        assert!(parse("1.0.0") > parse("0.99.99"));
        assert_eq!(parse("v1.0.0"), parse("1.0.0"));
    }
}
