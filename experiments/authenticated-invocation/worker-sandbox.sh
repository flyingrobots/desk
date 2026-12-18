#!/bin/sh
# Executed by the trusted provisioner inside fresh mount, PID and net namespaces.
set -eu
root=$1
uid=$2
fd=$3
key_file=$4
verifier_pid=$5
mount --make-rprivate /
mount --bind /usr "$root/usr"
mount -o remount,bind,ro "$root/usr"
mount -t proc -o nosuid,nodev,noexec proc "$root/proc"
exec /usr/sbin/chroot "$root" \
  /usr/bin/setpriv --reuid "$uid" --regid "$uid" --clear-groups --no-new-privs --bounding-set=-all \
  /usr/bin/python3 -IB /worker.py "$fd" "$key_file" "$verifier_pid"
