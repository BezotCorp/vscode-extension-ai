use crate::version_bump::VersionBump;

#[derive(Debug)]
pub(crate) struct RelevantChange {
    pub(crate) commit: String,
    pub(crate) subject: String,
    pub(crate) bump: VersionBump,
}
