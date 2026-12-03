#!/usr/bin/env bash
# PostToolUse hook: format a Rust file after Claude edits or writes it.
# Never blocks Claude: always exits 0, and skips quietly when rustfmt is missing.

input="$(cat)"

# Extract tool_input.file_path without jq; unescape JSON backslashes (Windows paths).
file="$(printf '%s' "$input" \
  | grep -o '"file_path"[[:space:]]*:[[:space:]]*"[^"]*"' \
  | head -n 1 \
  | sed -E 's/^"file_path"[[:space:]]*:[[:space:]]*"(.*)"$/\1/; s/\\\\/\\/g')"

case "$file" in
  *.rs) ;;
  *) exit 0 ;;
esac

[ -f "$file" ] || exit 0

if ! command -v rustfmt >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/rustfmt" ] || [ -x "$HOME/.cargo/bin/rustfmt.exe" ]; then
    PATH="$HOME/.cargo/bin:$PATH"
  else
    exit 0
  fi
fi

# Keep the file's existing line endings (this repo commits CRLF files; rustfmt would emit LF).
# -U: binary mode, otherwise Git-for-Windows grep strips the CR before matching.
if grep -qU $'\r' "$file"; then
  newline="Windows"
else
  newline="Unix"
fi

if ! out="$(rustfmt --edition 2021 --config "newline_style=$newline" "$file" 2>&1)"; then
  echo "rustfmt failed on $file:" >&2
  echo "$out" >&2
fi

exit 0
