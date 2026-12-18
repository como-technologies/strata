//! The record files of a session: the files of the glob, or a glob that strata cannot read.

/// The record files of a session, as it reads the glob at its start.
#[derive(Debug, Clone)]
pub(super) enum Glob {
    /// The files of the glob, in the order that `verify` reads them. Empty when the glob matches
    /// no file: then no screen reads the glob, because such a read can only fail.
    Files(Vec<String>),
    /// Strata cannot read the glob, such as a pattern that is not valid. The session holds no
    /// file, and each read of the glob runs and fails as `verify` of the glob does.
    Unread,
}

impl Glob {
    /// The files of the glob. None when strata cannot read it.
    pub(super) fn files(&self) -> &[String] {
        match self {
            Glob::Files(files) => files,
            Glob::Unread => &[],
        }
    }

    /// True when the glob matches no file. A glob that strata cannot read is no such glob.
    pub(super) fn holds_no_record(&self) -> bool {
        matches!(self, Glob::Files(files) if files.is_empty())
    }
}
