#!/bin/sh
# Internal worker for the owner Setup maintenance client. No reboot, config
# import, service-wide stop or credential changes. Arguments are content pins.
# stdin: exactly N binary bytes, then a bounded confirmation line from Setup.
set -eu
[ "$#" = 4 ]
umask 077
old=$1 new=$2 size=$3 init_hash=$4
bin=/data/harmony/bin/hub_daemon
dir=/data/harmony/bin/.daemon-update
lock=/tmp/ota_update.lock
phase=check
hash() { sha256sum "$1" 2>/dev/null | cut -d' ' -f1; }
idle() {
    [ "$(cat /tmp/activity_state)" = idle ] &&
    [ "$(cat /tmp/current_activity)" = -1 ] &&
    [ ! -s /tmp/activity_target ] && [ ! -e /tmp/harmony_stop ]
}
# Only the one executable owned by the running, expected supervisor.
instance() {
    pid=$(pidof hub_daemon) || return 1
    case "$pid" in ''|*[!0-9]*) return 1;; esac
    [ "$(awk '/^PPid:/ {print $2}' "/proc/$pid/status")" = "$parent" ] &&
    [ "$(hash "/proc/$pid/exe")" = "$1" ]
}
wait_for() {
    n=0
    while [ "$n" -lt 75 ]; do
        if instance "$1"; then return 0; fi
        sleep 1
        n=$((n + 1))
    done
    return 1
}
clean() {
    code=$?
    trap - EXIT
    trap '' HUP INT TERM PIPE
    set +e
    if [ "$phase" = switching ]; then
        code=1
        # Restore the previous name before stopping a failed candidate. A
        # supervised restart can then only load the known-good executable.
        if [ "$(hash "$bin")" = "$new" ] && [ "$(hash "$dir/previous")" = "$old" ]; then
            mv -f "$dir/previous" "$bin"
            sync
        fi
        if [ "$(hash "$bin")" = "$old" ]; then
            if instance "$new"; then kill -TERM "$pid"; fi
            if wait_for "$old"; then echo RESTORED; else echo RECOVERY_REQUIRED; fi
        else
            echo RECOVERY_REQUIRED
        fi
    fi
    if [ "$phase" != check ]; then
        rm -f "$dir/incoming"
        if [ "$phase" = done ] || [ "$(hash "$bin")" = "$old" ]; then rm -f "$dir/previous"; fi
        rmdir "$dir" 2>/dev/null
    fi
    if [ "$(cat "$lock/pid" 2>/dev/null)" = "$$" ]; then
        rm -f "$lock/pid" "$lock/start"
        rmdir "$lock"
    fi
    exit "$code"
}
[ "$old" != "$new" ] && [ "${#new}" = 64 ] && [ "${#old}" = 64 ] || exit 1
[ "$size" -gt 0 ] && [ "$size" -le 2097152 ] || exit 1
[ -f "$bin" ] && [ ! -L "$bin" ] && [ ! -L /data/harmony/bin ] || exit 1
[ "$(hash "$bin")" = "$old" ]
[ "$(hash /data/harmony/init.sh)" = "$init_hash" ]
[ "$(cat /etc/harmony/platform)" = v4 ]
parent=$(cat /tmp/harmony_supervisors.pid)
instance "$old"
idle
[ "$(df -k /data | tail -1 | awk '{print $4}')" -gt "$((size / 1024 + 1024))" ]
mkdir "$lock"
trap clean EXIT
trap 'exit 1' HUP INT TERM PIPE
echo "$$" > "$lock/pid"
sed 's/.*) //' "/proc/$$/stat" | awk '{print $20}' > "$lock/start"
mkdir "$dir"
phase=staging
ln "$bin" "$dir/previous"
[ "$(hash "$dir/previous")" = "$old" ]
timeout 45 head -c "$size" > "$dir/incoming"
[ "$(hash "$dir/incoming")" = "$new" ]
chmod 755 "$dir/incoming"
sync
echo STAGED
read -r -t 45 decision
[ "$decision" = SWITCH ]
idle
instance "$old"
[ "$(hash "$bin")" = "$old" ]
[ "$(hash "$dir/incoming")" = "$new" ]
phase=switching
mv -f "$dir/incoming" "$bin"
sync
idle
instance "$old"
kill -TERM "$pid"
wait_for "$new"
echo VERIFY
read -r -t 90 decision
[ "$decision" = COMMIT ]
instance "$new"
[ "$(hash "$bin")" = "$new" ]
phase=done
echo COMMITTED
