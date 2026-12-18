#!/bin/sh
# start-tty.sh with direct scan-out turned on (a fullscreen window's picture goes to the screen as it is), to try it.
# Afterwards, what it did: grep -E 'scanout|variable refresh' ~/memrium-session.log
export MEMRIUM_SCANOUT=1
exec "$(dirname "$(readlink -f "$0")")/start-tty.sh"
