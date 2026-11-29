#!/bin/bash
# Strict scene recertification. The implementation is scripts/certify-scenes.py
# (standard-library Python, so it also runs on Windows); this keeps the shell
# entry point. Same options and environment; see --help.
exec python3 "$(dirname "$0")/certify-scenes.py" "$@"
