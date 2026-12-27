#!/bin/sh
# Stands in for a browser that writes much on its stderr and does not end.
echo "the first word" >&2
seq 1 3000 >&2
echo "the last word" >&2
exec sleep 60
