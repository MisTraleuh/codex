//! The submitted prompt keeps the same thumbnail strip as its draft. Its rows are
//! presentation only; image references remain in the logical text for copy and Find.

use super::TextLayout;
use crate::history_cell::HistoryCell;
use crate::history_cell::UserHistoryCell;
use crate::pets::ImageProtocol;
use crate::style::history_prompt_style;
use crate::transcript_image::PreviewKind;
use crate::transcript_image::TranscriptImage;
use crate::transcript_image::composer::HEIGHT;
use crate::transcript_image::composer::TileStyle;
use crate::transcript_image::composer::WIDTH;
use crate::transcript_image::composer::visible_thumbnails;
use crate::transcript_view::image_requests::Request;
use crate::transcript_view::image_requests::TranscriptImages;
use ratatui::text::Line;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct AttachmentStrip {
    tiles: Vec<(Request, Option<Arc<TranscriptImage>>)>,
    count: usize,
    // Distance from the end survives insertion of leading separators and controls.
    region: Option<usize>,
}

pub(in crate::transcript_view) fn attach(
    layout: &mut TextLayout,
    cell: &Arc<dyn HistoryCell>,
    user: &UserHistoryCell,
    protocol: ImageProtocol,
    cell_size: Option<(u32, u32)>,
    cache: &mut TranscriptImages,
) {
    if user.local_image_paths.is_empty() {
        return;
    }
    let Some(style) = TileStyle::for_terminal(protocol, cell_size) else {
        return;
    };
    // Keep this marker when Find temporarily removes the presentation rows, so
    // leaving a retained search match can restore its attachment previews.
    layout.has_inline_images = true;
    let (visible, _) =
        visible_thumbnails(layout.width.saturating_sub(3), user.local_image_paths.len());
    let mut ordered: Vec<_> = user.local_image_paths.iter().enumerate().collect();
    // Pasting at the cursor can put a later attachment before an earlier one.
    // Match the draft's reference order without changing attachment numbering.
    ordered.sort_by_key(|(index, _)| {
        let label = codex_protocol::models::local_image_label_text(
            user.remote_image_urls.len() + index + 1,
        );
        user.text_elements
            .iter()
            .find_map(|element| {
                (element.placeholder(&user.message) == Some(label.as_str()))
                    .then_some(element.byte_range.start)
            })
            .unwrap_or(usize::MAX)
    });
    let tiles = ordered
        .into_iter()
        .take(visible)
        .map(|(_, path)| {
            let request = Request {
                reply: Arc::downgrade(cell),
                path: path.as_path().into(),
                columns: WIDTH,
                kind: PreviewKind::Attachment(style),
                protocol,
                cell_size,
            };
            let image = cache.fitted(&request, WIDTH);
            (request, image)
        })
        .collect();
    place(
        layout,
        AttachmentStrip {
            tiles,
            count: user.local_image_paths.len(),
            region: None,
        },
    );
}

pub(super) fn place(layout: &mut TextLayout, mut strip: AttachmentStrip) {
    strip.region = None;
    let (visible, hidden) = visible_thumbnails(layout.width.saturating_sub(3), strip.count);
    if strip
        .tiles
        .iter()
        .take(visible)
        .any(|(_, image)| image.is_some())
    {
        let row = usize::from(!layout.leading_blank_hidden && !layout.rows.is_empty());
        let offset = layout.rows.get(row).map_or(0, |row| row.source.start);
        for index in 0..HEIGHT + 1 {
            let mut label = String::new();
            if index == 0 && hidden > 0 {
                label = format!(
                    "{}+{hidden}",
                    " ".repeat(2 + visible * usize::from(WIDTH + 1))
                );
            }
            layout.insert_presentation_row(
                row + usize::from(index),
                offset,
                2,
                Line::from(label).style(history_prompt_style()),
            );
        }
        if let Some(control) = &mut layout.disclosure_control
            && control.row >= row
        {
            control.row += usize::from(HEIGHT + 1);
        }
        strip.region = Some(layout.rows.len() - row);
    }
    layout.attachments = Some(strip);
}

pub(in crate::transcript_view) fn requests(layout: &TextLayout) -> impl Iterator<Item = &Request> {
    layout
        .attachments
        .iter()
        .flat_map(|strip| strip.tiles.iter().map(|(request, _)| request))
}

pub(in crate::transcript_view) fn regions(
    layout: &TextLayout,
) -> impl Iterator<Item = (usize, u16, &Arc<TranscriptImage>)> {
    layout.attachments.iter().flat_map(|strip| {
        let row = strip
            .region
            .and_then(|distance| layout.rows.len().checked_sub(distance));
        let (visible, _) = visible_thumbnails(layout.width.saturating_sub(3), strip.count);
        strip
            .tiles
            .iter()
            .take(visible)
            .enumerate()
            .filter_map(move |(index, (_, image))| {
                Some((row?, 2 + index as u16 * (WIDTH + 1), image.as_ref()?))
            })
    })
}

pub(in crate::transcript_view) fn retained_bytes(layout: &TextLayout) -> usize {
    layout
        .attachments
        .iter()
        .flat_map(|strip| &strip.tiles)
        .filter_map(|(_, image)| image.as_ref())
        .map(|image| image.pixels.len())
        .sum()
}
