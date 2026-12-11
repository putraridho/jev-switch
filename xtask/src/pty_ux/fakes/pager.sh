#!/bin/sh
trap '' INT
cat > "$FAKE_PIDS/paged.txt"
: > "$FAKE_PIDS/pager.open"
while [ ! -e "$FAKE_PIDS/pager.close" ]; do sleep 0.05; done
