#!/usr/bin/env bash
# Print weekly usage from the helper Claude CLI running in tmux session "cudd-usage2".
# The session was started from /home/ubuntu (trust lasts for that session only).
set -u
S=cudd-usage2
if ! tmux has-session -t "$S" 2>/dev/null; then
  echo "tmux session $S is gone; restart it: tmux new-session -d -s $S -x 200 -y 50 -c /home/ubuntu claude (then accept the session-only trust prompt)"
  exit 1
fi
tmux send-keys -t "$S" Escape; sleep 1
tmux send-keys -t "$S" '/usage'; sleep 1
tmux send-keys -t "$S" Enter; sleep 6
tmux capture-pane -p -t "$S" | grep -E "% used|Resets" | head -4
tmux send-keys -t "$S" Escape
