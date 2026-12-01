use std::fs::read;
use std::path::Path;
use anyhow::Context;
use crate::model::Diagram;

pub(crate) fn load(path: &Path) -> anyhow::Result<Diagram> {
    let bytes =
        read(path).with_context(|| format!("cannot read {}", path.display()))?;
    parse(&bytes).with_context(|| format!("invalid file {}", path.display()))
}

pub(crate) fn parse(bytes: &[u8]) -> anyhow::Result<Diagram> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    Ok(serde_json::from_slice(bytes)?)
}
