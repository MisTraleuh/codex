//! Per-command inspection inside the normal compact transcript.

use super::*;
use crate::exec_cell::CommandOutput;
use crate::exec_cell::new_active_exec_command;
use crate::transcript_view::tests::render;
use crate::transcript_view::tests::text;
use codex_app_server_protocol::CommandExecutionSource;
use crossterm::event::KeyCode;
use pretty_assertions::assert_eq;
use std::time::Duration;

fn command(id: &str, script: &str, output: &str, exit: i32) -> Arc<dyn HistoryCell> {
    let mut cell = new_active_exec_command(
        id.into(),
        vec!["/bin/zsh".into(), "-lc".into(), script.into()],
        Vec::new(),
        CommandExecutionSource::Agent,
        None,
        false,
    );
    cell.complete_call(id, CommandOutput::new(exit, output.into()), Duration::ZERO);
    Arc::new(cell)
}

fn screen(view: &mut TranscriptView, cells: &[Arc<dyn HistoryCell>]) -> String {
    text(&render(view, cells, 100, 40))
}

fn click(view: &mut TranscriptView, cells: &[Arc<dyn HistoryCell>], needle: &str) {
    let frame = screen(view, cells);
    let row = frame
        .lines()
        .position(|line| line.contains(needle))
        .expect(&frame) as u16;
    assert!(view.toggle_disclosure_at(cells, 6, row));
}

#[test]
fn command_inspection_toggles_one_member_and_preserves_group_and_siblings() {
    let script = "python3 - <<'PY'\nfor n in range(2):\n    print(f'row {n}')\nPY";
    let cells = vec![
        command("simple", "printf 'hello\\n'", "hello\n", 0),
        command("multi", script, "row 0\nrow 1\n", 0),
    ];
    let mut view = TranscriptView::default();
    view.sync_turn_details(&cells, true, None);
    click(&mut view, &cells, "Ran 2 commands");
    let compact = screen(&mut view, &cells);
    assert!(!compact.contains("Output"));
    click(&mut view, &cells, "Ran python3");
    let expanded = screen(&mut view, &cells);
    assert!(expanded.contains("▾ Ran 2 commands"));
    assert!(expanded.contains("▸ Ran printf"));
    assert!(expanded.contains("Command") && expanded.contains("Output · completed · exit 0"));
    assert!(expanded.contains("    print(f'row {n}')") && expanded.contains("row 1"));
    let layout = view.layout(&cells, 0).unwrap();
    assert!(layout.text().contains(script));
    assert!(!layout.text().contains("hello\n"));
    // Resize must keep hard breaks, source text and independent hit targets.
    let narrow = layout.rewrap(19);
    assert_eq!(narrow.text(), layout.text());
    assert_eq!(narrow.command_controls().count(), 2);
    let blocks = narrow.copy_block_ranges();
    assert!(
        blocks
            .iter()
            .any(|(_, _, source)| source.as_deref() == Some(script))
    );
    click(&mut view, &cells, "Ran python3");
    assert!(!screen(&mut view, &cells).contains("Output"));
    click(&mut view, &cells, "Ran 2 commands");
    assert!(!screen(&mut view, &cells).contains("Ran python3"));
}

#[test]
fn command_inspection_keyboard_and_single_command_failure() {
    let cells = vec![command(
        "fail",
        "printf 'expected failure\\n' >&2; exit 7",
        "expected failure\n",
        7,
    )];
    let mut view = TranscriptView::default();
    view.sync_turn_details(&cells, true, None);
    screen(&mut view, &cells);
    view.handle_key(KeyCode::F(4).into(), &cells);
    view.handle_key(KeyCode::Right.into(), &cells);
    let expanded = screen(&mut view, &cells);
    assert!(expanded.contains("Output · failed · exit 7"));
    assert!(expanded.contains("expected failure"));
    view.handle_key(KeyCode::Left.into(), &cells);
    assert!(!screen(&mut view, &cells).contains("Output"));

    let cells = vec![
        command("a", "echo first", "first output", 0),
        command("b", "echo second", "second output", 0),
    ];
    view.sync_turn_details(&cells, true, None);
    click(&mut view, &cells, "Ran 2 commands");
    view.handle_key(KeyCode::Down.into(), &cells);
    view.handle_key(KeyCode::Enter.into(), &cells);
    let expanded = screen(&mut view, &cells);
    assert!(expanded.contains("first output") && !expanded.contains("second output"));
    view.handle_key(KeyCode::Down.into(), &cells);
    view.handle_key(KeyCode::Right.into(), &cells);
    assert!(screen(&mut view, &cells).contains("second output"));
}

#[test]
fn command_inspection_retains_long_output_and_upstream_truncation_notice() {
    let output = (0..400)
        .map(|n| format!("line {n:03}\n"))
        .collect::<String>()
        + "[output truncated upstream]\n";
    let cells = vec![command("long", "seq 0 399", &output, 0)];
    let mut view = TranscriptView::default();
    view.sync_turn_details(&cells, true, None);
    click(&mut view, &cells, "Ran seq");
    let layout = view.layout(&cells, 0).unwrap();
    assert!(layout.text().contains("line 000\nline 001"));
    assert!(
        layout
            .text()
            .contains("line 399\n[output truncated upstream]")
    );
    assert!(layout.row_count() > 400);
    assert!(
        layout
            .copy_block_ranges()
            .iter()
            .any(|(_, _, source)| source.as_deref() == Some(output.trim_end_matches('\n')))
    );
}

#[test]
fn command_inspection_refreshes_grouped_live_output_and_keeps_completion_open() {
    let mut cells = vec![command("before", "echo before", "before output", 0)];
    let mut live = new_active_exec_command(
        "live".into(),
        vec!["echo".into(), "stream".into()],
        Vec::new(),
        CommandExecutionSource::Agent,
        None,
        false,
    );
    let mut view = TranscriptView::default();
    let sync =
        |view: &mut TranscriptView, cells: &[Arc<dyn HistoryCell>], live: &dyn HistoryCell| {
            let summary = view.sync_live_tool_summary(cells, true, Some(live));
            view.sync_tool_tail(100, None, summary, Some(live), |_| Vec::new());
        };
    sync(&mut view, &cells, &live);
    click(&mut view, &cells, "2 tool calls");
    click(&mut view, &cells, "▸ Running echo");
    assert!(screen(&mut view, &cells).contains("Output · running · exit unavailable"));
    live.append_output("live", "streamed output\n");
    sync(&mut view, &cells, &live);
    assert!(screen(&mut view, &cells).contains("streamed output"));
    live.complete_call(
        "live",
        CommandOutput::new(0, "final output\n".into()),
        Duration::ZERO,
    );
    cells.push(Arc::new(live));
    view.sync_live_tool_summary(&cells, true, None);
    let completed = screen(&mut view, &cells);
    assert!(
        completed.contains("final output") && completed.contains("Output · completed · exit 0")
    );
    assert!(!completed.contains("before output"));
}

#[test]
fn command_inspection_copy_preserves_script_indentation_without_display_gutters() {
    let script = "python3 - <<'PY'\nfor n in range(2):\n    print(n)\nPY";
    let cells = vec![command("copy", script, "0\n1\n", 0)];
    let mut view = TranscriptView::default();
    view.sync_turn_details(&cells, true, None);
    click(&mut view, &cells, "Ran python3");
    let frame = screen(&mut view, &cells);
    let first = frame
        .lines()
        .position(|line| line.trim_start() == "python3 - <<'PY'")
        .unwrap() as u16;
    let last = frame.lines().position(|line| line.trim() == "PY").unwrap() as u16;
    view.begin_selection(&cells, 8, first, 1);
    view.extend_selection(10, last);
    assert_eq!(view.selected_text(&cells).as_deref(), Some(script));
}
