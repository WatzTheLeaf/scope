use std::collections::HashMap;

use serde::Deserialize;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BlockType {
    #[serde(rename = "rect")]
    Rectangle,
    Ellipse,
    Diamond,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct Title {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub(crate) struct Content {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Block {
    pub id: String,
    #[serde(default)]
    pub title: Option<Title>,
    #[serde(rename = "type")]
    pub block_type: BlockType,
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Arrow {
    pub source: usize,
    pub target: usize,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawDiagram")]
pub(crate) struct Diagram {
    pub blocks: Vec<Block>,
    pub arrows: Vec<Arrow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiagram {
    blocks: Vec<Block>,
    #[serde(default)]
    arrows: Vec<RawArrow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArrow {
    from: String,
    to: String,
    #[serde(default)]
    label: Option<String>,
}

impl TryFrom<RawDiagram> for Diagram {
    type Error = String;

    fn try_from(RawDiagram { blocks, arrows }: RawDiagram) -> Result<Self, Self::Error> {
        let mut index: HashMap<&str, usize> = HashMap::with_capacity(blocks.len());
        for (i, block) in blocks.iter().enumerate() {
            if index.insert(block.id.as_str(), i).is_some() {
                return Err(format!("blocks[{i}]: duplicate block id \"{}\"", block.id));
            }
        }

        let resolve = |i: usize, id: &str| {
            index
                .get(id)
                .copied()
                .ok_or_else(|| format!("arrows[{i}]: unknown block id \"{id}\""))
        };
        let arrows = arrows
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                Ok(Arrow {
                    source: resolve(i, &a.from)?,
                    target: resolve(i, &a.to)?,
                    label: a.label,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        Ok(Diagram { blocks, arrows })
    }
}
