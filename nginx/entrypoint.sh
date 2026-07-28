#!/bin/sh
set -e

HTTP_USER="${HTTP_USER:-admin}"
HTTP_PASS="${HTTP_PASS:-changeme}"

htpasswd -bc /etc/nginx/.htpasswd "$HTTP_USER" "$HTTP_PASS"

exec "$@"
