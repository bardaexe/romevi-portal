// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The guides as resources: `romevi://docs/<path>`, Markdown.

use rmcp::ErrorData;
use rmcp::model::{
    ListResourcesResult, ReadResourceResponse, ReadResourceResult, Resource, ResourceContents,
};

use crate::features::docs::Docs;

/// Every guide.
pub(super) fn list(docs: &Docs) -> ListResourcesResult {
    ListResourcesResult::with_all_items(
        docs.guides
            .iter()
            .map(|guide| {
                Resource::new(
                    guide.uri(),
                    if guide.path.is_empty() {
                        "index".to_owned()
                    } else {
                        guide.path.clone()
                    },
                )
                .with_title(guide.title.clone())
                .with_description(guide.description.clone())
                .with_mime_type("text/markdown")
                .with_size(guide.body.len() as u64)
            })
            .collect(),
    )
}

/// One guide by its resource address.
pub(super) fn read(docs: &Docs, uri: &str) -> Result<ReadResourceResponse, ErrorData> {
    let guide = uri
        .strip_prefix("romevi://docs/")
        .and_then(|path| docs.guide(path))
        .ok_or_else(|| ErrorData::resource_not_found(format!("no guide at {uri}"), None))?;
    Ok(
        ReadResourceResult::new(vec![ResourceContents::TextResourceContents {
            uri: uri.to_owned(),
            mime_type: Some("text/markdown".to_owned()),
            text: guide.body.trim_start().to_owned(),
            meta: None,
        }])
        .into(),
    )
}
