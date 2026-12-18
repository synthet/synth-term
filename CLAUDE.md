# Synth Term

Local-first fork of the Warp terminal client. Every branch, PR and push goes to `synthet/warp`;
`warpdotdev/warp` is a read-only source.

@AGENTS.md

## Claude Code only

- Put shared instructions in `AGENTS.md`, which Codex and other agents also read. Keep this file for
  Claude-specific lines.
- `.claude/rules/*.md` load by themselves. Give a rule `paths:` when it concerns only some files.
