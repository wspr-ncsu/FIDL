#!/bin/bash
set -eu

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo_root=$(cd -- "$script_dir/../.." && pwd)
images=/tmp/criu-regfile-e2e-images
source_file=/tmp/criu-e2e-source
holder_log=/tmp/criu-regfile-e2e-holder.log
pid_file=/tmp/criu-regfile-e2e-dump.pid
holder="$script_dir/e2e-holder"
criu="$repo_root/criu/criu"

sudo rm -rf "$images"
mkdir "$images"

"$holder" "$source_file" >"$holder_log" 2>&1 &
holder_pid=$!
echo "$holder_pid" >"$pid_file"

cleanup()
{
	kill "$holder_pid" 2>/dev/null || true
}
trap cleanup EXIT

for unused in $(seq 1 100); do
	if test -e "/proc/$holder_pid/fd/3"; then
		break
	fi
	sleep 0.05
done

test -e "/proc/$holder_pid/fd/3"
cat "$holder_log"

sudo "$criu" dump \
	--no-default-config \
	--tree "$holder_pid" \
	--images-dir "$images" \
	--log-file dump.log \
	-v4 \
	--shell-job

sudo chown -R "$(id -u):$(id -g)" "$images"
