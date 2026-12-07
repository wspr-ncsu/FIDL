#!/bin/bash
set -eu

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/../.." && pwd)
images=/tmp/criu-regfile-e2e-images
victim=/tmp/criu-e2e-victim
pid_file=/tmp/criu-e2e-restored.pid
criu="$repo_root/criu/criu"
expected_uid=$(id -u)

sudo rm -f "$pid_file" "$images/restore.log"

sudo "$criu" restore \
	--no-default-config \
	--images-dir "$images" \
	--log-file restore.log \
	-v4 \
	--shell-job \
	--restore-detached \
	--pidfile "$pid_file"

restored_pid=$(sudo cat "$pid_file")
restored_uid=$(ps -o uid= -p "$restored_pid" | tr -d ' ')
fd_target=$(sudo readlink "/proc/$restored_pid/fd/3")

echo "restored pid=$restored_pid uid=$restored_uid fd3=$fd_target"
test "$restored_uid" = "$expected_uid"
test "$fd_target" = "$victim"

if head -c 1 "$victim" >/dev/null 2>&1; then
	echo "ERROR: uid $(id -u) unexpectedly opened the victim by pathname" >&2
	exit 1
fi

kill -USR1 "$restored_pid"

for unused in $(seq 1 100); do
	if ! test -e "/proc/$restored_pid"; then
		break
	fi
	sleep 0.05
done

sudo grep -a -q '^CRIU_E2E_REOPENED_BY_RESTORED_UID' "$victim"
echo "end-to-end write through CRIU-restored fd succeeded"
sudo head -c 64 "$victim"
