# Shell-command inspection in the compact fullscreen transcript

This local POC starts from upstream `main` at `6f5a6149ab`. It adds independent shell-command disclosure inside the normal compact transcript, preserving the parent group control and compact siblings. It does not re-execute commands or change stored tool data.

![Real terminal captures, before and local POC](assets/command-details-poc.png)

The PNG contains real terminal captures with a presentation frame added around them. Command/output text is not rewritten. The comparison uses the same retained thread, reflowed at 96 columns. Full-screen comparison captures were also recorded at 120 × 41. The CLI was compiled locally for both versions; the POC was additionally tested in cmux.

## Build and launch

Build `codex-cli` and, for models that require it, `codex-code-mode-host`. The latter uses sandboxed V8; Cargo artifact overrides are documented in [the repository's setup action](../.github/actions/setup-rusty-v8/action.yml) and [package build notes](../scripts/codex_package/README.md).

```sh
cd codex-rs
cargo run -p codex-cli --bin codex -- \
  -c 'tui.fullscreen_transcript=true' \
  -c 'tui.collapse_turn_details=true' \
  -c 'tui.alternate_screen="always"' \
  -c 'tui.raw_output_mode=false'
```

Use a model supported by your account. No `--no-alt-screen` or Ctrl+T detailed view is used in this demonstration.

## Reproduction scenario

Ask Codex to run these as **four separate shell calls**, without changing project files. Set each call's output budget high enough to retain 120 lines. The final exit 7 is intentional and should not be retried.

```sh
printf 'ok: command inspection\n'
```

```sh
python3 - <<'PY'
rows = [('alpha', 3), ('beta', 5)]
print('name     value')
for name, value in rows:
    print(f'{name:<8} {value:>5}')
PY
```

```sh
python3 -c 'for n in range(1, 121): print(f"recorded line {n:03}")'
```

```sh
/bin/sh -c 'printf "expected failure: inspection demo\n" >&2; exit 7'
```

The recorded demonstration used `workspace-write` to allow the shell's heredoc temporary file; the commands do not write project files.

Expand the completed turn if necessary, then the tool group. Click the multiline command to show its Command and Output blocks; click again to collapse it. Other calls remain compact. A single-command group opens directly. Keyboard: F4, Up/Down, Enter, Right/Left, Escape.

## Validation and limits

The new tests cover per-member mouse toggles, keyboard control, one-command groups, exit 7, multiline copy without display gutters, resize, 400 retained output lines with an upstream omission notice, live output, and completion transitions. Existing transcript tests also exercise group identities across the live/history transition.

The retained thread had four tool calls and four results before and after display-only inspection. Neither the baseline replay nor the POC inspection re-executed them.

This POC is shell-focused. It does not expose arbitrary MCP arguments/results. It cannot recover output discarded before it reached the TUI; retained omission notices remain visible. stdout/stderr use the recorded merged stream. Legacy exit codes may be normalized. Large retained outputs and frequent live updates need performance review. Full workspace CI and Linux/Windows interactive behavior were not verified.
