#!/bin/sh
# Looks through the whole history for email addresses and secrets.
set -eu
bad=0
people=$(git log --all --format='%ae%n%ce' | sort -u | grep -vE '^(noreply@anthropic\.com|noreply@github\.com|.*@users\.noreply\.github\.com)$' || true)
if [ -n "$people" ]; then echo "an unexpected author or committer address is in the history"; bad=1; fi
found=$(git log --all -p --no-color --text -- . ':!tools/hooks/pre-commit' ':!tools/privacy-check.sh' ':!assets/fonts/*-OFL.txt' ':!mockups/*/assets/*OFL*.txt' ':!mockups/*/assets/*.ttf' ':!*.png' | grep -aoE '^[+-].*[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}' | grep -aoE '[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}' | sort -u | grep -vE '^(noreply@anthropic\.com|.*@users\.noreply\.github\.com)$' || true)
if [ -n "$found" ]; then echo "an email address was committed (not printed here)"; bad=1; fi
if git log --all -p --no-color --text -- . ':!tools/hooks/pre-commit' ':!tools/privacy-check.sh' ':!assets/fonts/*-OFL.txt' ':!mockups/*/assets/*OFL*.txt' ':!mockups/*/assets/*.ttf' ':!*.png' | grep -aqE '(ghp_[A-Za-z0-9]{20}|github_pat_|sk-[A-Za-z0-9]{20}|AKIA[0-9A-Z]{16}|BEGIN [A-Z ]*PRIVATE KEY)'; then echo "something that looks like a secret was committed"; bad=1; fi
if ! git rev-list --all --objects | awk '/\.png$/ {b=$1; sub(/^[^ ]* /, ""); print $0 "\t" b}' | "$(dirname "$0")/png-notes.py"; then echo "a picture carries more than a picture"; bad=1; fi
[ "$bad" = 0 ] && echo "history is clean"
exit $bad
