#!/usr/bin/env bash
#
# This script is intentionally restricted to the dedicated host file:
#
#   /tmp/k8s-criu-poc-host/controlled-write-victim
#
# The kind node sees the same file as:
#
#   /poc-host/controlled-write-victim
#
# Requirements:
#   - A fresh amd64 Debian or Ubuntu VM using cgroup v2.
#   - Root access (the script re-executes itself through sudo if necessary).
#   - Docker Hub credentials for the private image, supplied either as:
#
#       DOCKERHUB_USERNAME=... DOCKERHUB_TOKEN=... ./setup-kind-controlledfd-poc.sh
#
#     or by running "docker login" first. Credential environment variables
#     are preferred if Docker is configured to use an external credential
#     helper.
#
# Cleanup:
#
#   ./setup-kind-controlledfd-poc.sh --cleanup
#
# Retry a failed restore in the existing cluster while capturing restore.log:
#
#   ./setup-kind-controlledfd-poc.sh --retry
#
set -Eeuo pipefail

readonly CLUSTER_NAME="criu-poc"
readonly NODE_NAME="${CLUSTER_NAME}-control-plane"
readonly WORK_DIR="/tmp/criu-kind-controlledfd"
readonly HOST_DIR="/tmp/k8s-criu-poc-host"
readonly VICTIM="${HOST_DIR}/controlled-write-victim"
readonly IMAGE="you must fill this in with your own image."
readonly EXPECTED_MARKER="HOST-WRITE-OK!"

readonly KIND_VERSION="v0.32.0"
readonly KIND_AMD64_SHA256="50030de23cf40a18505f20426f6a8506bedf13c6e509244bd1fa9463721b0f54"
readonly NODE_IMAGE="kindest/node:v1.36.1@sha256:3489c7674813ba5d8b1a9977baea8a6e553784dab7b84759d1014dbd78f7ebd5"
readonly KUBECTL_VERSION="v1.36.1"
readonly CRIU_DEBIAN_VERSION="4.1.1-1"

log()
{
	printf '\n==> %s\n' "$*"
}

die()
{
	printf 'ERROR: %s\n' "$*" >&2
	exit 1
}

need_root()
{
	if (( EUID != 0 )); then
		command -v sudo >/dev/null ||
			die "sudo is required when the script is not run as root"
		exec sudo -E bash "$(readlink -f "$0")" "$@"
	fi
}

docker_ready()
{
	docker info >/dev/null 2>&1
}

install_host_tools()
{
	local distro

	command -v apt-get >/dev/null ||
		die "this reproduction script supports Debian and Ubuntu VMs"

	# shellcheck disable=SC1091
	. /etc/os-release
	distro="${ID:-unknown}"
	case "$distro" in
	debian|ubuntu)
		;;
	*)
		die "unsupported distribution: ${distro}; use Debian or Ubuntu"
		;;
	esac

	log "Installing host prerequisites"
	export DEBIAN_FRONTEND=noninteractive
	apt-get update
	apt-get install -y --no-install-recommends \
		ca-certificates curl

	if ! command -v docker >/dev/null; then
		apt-get install -y --no-install-recommends docker.io
	fi

	systemctl enable --now docker
	docker_ready || die "the Docker daemon did not become ready"
}

download_tools()
{
	local kubectl_sum

	install -d -m 0755 "${WORK_DIR}/bin"

	log "Downloading kind ${KIND_VERSION}"
	curl --fail --location --retry 3 \
		-o "${WORK_DIR}/bin/kind" \
		"https://kind.sigs.k8s.io/dl/${KIND_VERSION}/kind-linux-amd64"
	printf '%s  %s\n' \
		"$KIND_AMD64_SHA256" "${WORK_DIR}/bin/kind" |
		sha256sum --check
	chmod 0755 "${WORK_DIR}/bin/kind"

	log "Downloading kubectl ${KUBECTL_VERSION}"
	curl --fail --location --retry 3 \
		-o "${WORK_DIR}/bin/kubectl" \
		"https://dl.k8s.io/release/${KUBECTL_VERSION}/bin/linux/amd64/kubectl"
	kubectl_sum="$(
		curl --fail --location --retry 3 \
			"https://dl.k8s.io/release/${KUBECTL_VERSION}/bin/linux/amd64/kubectl.sha256"
	)"
	printf '%s  %s\n' \
		"$kubectl_sum" "${WORK_DIR}/bin/kubectl" |
		sha256sum --check
	chmod 0755 "${WORK_DIR}/bin/kubectl"

	export PATH="${WORK_DIR}/bin:${PATH}"
	export KUBECONFIG="${WORK_DIR}/kubeconfig"
}

cluster_exists()
{
	kind get clusters 2>/dev/null | grep -Fxq "$CLUSTER_NAME"
}

create_test_file()
{
	log "Creating the dedicated 32-byte host test file"
	install -d -m 0755 "$HOST_DIR"
	printf '%-32s' "SAFE-POC-ORIGINAL" >"$VICTIM"
	chown 0:0 "$VICTIM"
	chmod 0644 "$VICTIM"

	[[ "$(stat -c %s "$VICTIM")" == 32 ]] ||
		die "failed to create a 32-byte test file"
}

write_kind_config()
{
	cat >"${WORK_DIR}/kind.yaml" <<EOF
kind: Cluster
apiVersion: kind.x-k8s.io/v1alpha4
nodes:
- role: control-plane
  extraMounts:
  - hostPath: ${HOST_DIR}
    containerPath: /poc-host
EOF
}

create_cluster()
{
	if cluster_exists; then
		die "kind cluster ${CLUSTER_NAME} already exists; run this script with --cleanup first"
	fi

	write_kind_config

	log "Creating the pinned Kubernetes 1.36.1 kind cluster"
	kind create cluster \
		--name "$CLUSTER_NAME" \
		--image "$NODE_IMAGE" \
		--config "${WORK_DIR}/kind.yaml" \
		--kubeconfig "$KUBECONFIG" \
		--wait 180s
}

install_and_check_criu()
{
	log "Installing CRIU ${CRIU_DEBIAN_VERSION} inside the kind node"
	docker exec "$NODE_NAME" sh -ec "
		apt-get update
		DEBIAN_FRONTEND=noninteractive apt-get install -y \
			--no-install-recommends criu=${CRIU_DEBIAN_VERSION}
	"

	log "Checking the tested runtime versions"
	docker exec "$NODE_NAME" sh -ec '
		kubelet --version
		containerd --version
		runc --version | head -n 3
		criu --version
		containerd --version | grep -F "v2.3.1 "
		runc --version | grep -F "runc version 1.4.2"
		criu --version | grep -F "Version: 4.1.1"
	'
}

install_criu_log_wrapper()
{
	log "Installing the CRIU restore-log capture wrapper"

	cat >"${WORK_DIR}/criu-log-wrapper" <<'EOF'
#!/bin/sh

real_criu=/usr/sbin/criu.real
capture_dir=/poc-host

{
	date -u
	printf 'cwd=%s\n' "$PWD"
	printf 'args='
	printf ' <%s>' "$@"
	printf '\n'
} >>"${capture_dir}/criu-wrapper.log"

"$real_criu" "$@"
status=$?

{
	printf 'exit=%s\n' "$status"
	find "$PWD" /run/containerd /var/lib/containerd \
		-type f -name restore.log -print 2>/dev/null
} >>"${capture_dir}/criu-wrapper.log"

find "$PWD" /run/containerd /var/lib/containerd \
	-type f -name restore.log \
	-exec cp -f '{}' "${capture_dir}/criu-restore.log" ';' 2>/dev/null

exit "$status"
EOF
	chmod 0755 "${WORK_DIR}/criu-log-wrapper"
	docker cp "${WORK_DIR}/criu-log-wrapper" \
		"${NODE_NAME}:/usr/local/sbin/criu-log-wrapper"
	docker exec "$NODE_NAME" sh -ec '
		if [ ! -e /usr/sbin/criu.real ]; then
			mv /usr/sbin/criu /usr/sbin/criu.real
		fi
		install -o root -g root -m 0755 \
			/usr/local/sbin/criu-log-wrapper /usr/sbin/criu
	'
}

create_registry_secret()
{
	local login_user login_home docker_config

	log "Creating the private-registry pull secret"

	if [[ -n "${DOCKERHUB_USERNAME:-}" || -n "${DOCKERHUB_TOKEN:-}" ]]; then
		[[ -n "${DOCKERHUB_USERNAME:-}" && -n "${DOCKERHUB_TOKEN:-}" ]] ||
			die "set both DOCKERHUB_USERNAME and DOCKERHUB_TOKEN"

		kubectl create secret docker-registry dockerhub-private \
			--docker-server="https://index.docker.io/v1/" \
			--docker-username="$DOCKERHUB_USERNAME" \
			--docker-password="$DOCKERHUB_TOKEN"
		return
	fi

	login_user="${SUDO_USER:-root}"
	login_home="$(getent passwd "$login_user" | cut -d: -f6)"
	docker_config="${DOCKER_CONFIG_FILE:-${login_home}/.docker/config.json}"

	[[ -r "$docker_config" ]] ||
		die "supply DOCKERHUB_USERNAME/DOCKERHUB_TOKEN or run docker login first"

	kubectl create secret generic dockerhub-private \
		--type=kubernetes.io/dockerconfigjson \
		--from-file=".dockerconfigjson=${docker_config}"
}

write_pod_manifest()
{
	cat >"${WORK_DIR}/restore-pod.yaml" <<EOF
apiVersion: v1
kind: Pod
metadata:
  name: controlledfd-restore
spec:
  restartPolicy: Never
  imagePullSecrets:
  - name: dockerhub-private
  containers:
  - name: controlledfd-restore
    image: ${IMAGE}
    imagePullPolicy: Always
EOF
}

show_diagnostics()
{
	printf '\n--- Pod status ---\n' >&2
	kubectl get pod controlledfd-restore -o wide >&2 || true
	printf '\n--- Pod events ---\n' >&2
	kubectl describe pod controlledfd-restore >&2 || true
	printf '\n--- Recent containerd log ---\n' >&2
	docker exec "$NODE_NAME" \
		journalctl -u containerd --no-pager -n 150 >&2 || true
	if [[ -s "${HOST_DIR}/criu-restore.log" ]]; then
		printf '\n--- CRIU restore.log ---\n' >&2
		tail -n 250 "${HOST_DIR}/criu-restore.log" >&2 || true
	else
		printf '\n--- CRIU restore.log was not captured ---\n' >&2
	fi
}

report_write_if_observed()
{
	local marker

	marker="$(head -c 14 "$VICTIM" 2>/dev/null || true)"
	[[ "$marker" == "$EXPECTED_MARKER" ]] || return 1

	log "Controlled write observed"
	stat -c \
		'path=%n uid=%u gid=%g mode=%a size=%s' \
		"$VICTIM"
	printf 'first-14-bytes=%s\n' "$marker"
	return 0
}

run_restore()
{
	local phase deadline

	write_pod_manifest
	rm -f \
		"${HOST_DIR}/criu-restore.log" \
		"${HOST_DIR}/criu-wrapper.log"

	log "Pulling and restoring the checkpoint through Kubernetes"
	kubectl apply -f "${WORK_DIR}/restore-pod.yaml"

	deadline=$((SECONDS + 240))
	while (( SECONDS < deadline )); do
		if report_write_if_observed; then
			return
		fi

		phase="$(
			kubectl get pod controlledfd-restore \
				-o jsonpath='{.status.phase}' 2>/dev/null || true
		)"
		case "$phase" in
		Failed|Succeeded)
			# CRIU can open the target and the restored task can write
			# immediately before runc reports a later restore failure.
			# Give that write a final chance to become visible.
			sleep 2
			if report_write_if_observed; then
				printf 'NOTE: Kubernetes recorded Pod phase %s after the controlled write.\n' \
					"$phase"
				return
			fi
			show_diagnostics
			die "restore Pod entered terminal phase ${phase} before writing the marker"
			;;
		esac
		sleep 2
	done

	show_diagnostics
	die "timed out waiting for the controlled write"
}

retry_restore()
{
	[[ -x "${WORK_DIR}/bin/kind" ]] ||
		die "the existing PoC work directory is missing; run a full setup"
	[[ -x "${WORK_DIR}/bin/kubectl" && -f "${WORK_DIR}/kubeconfig" ]] ||
		die "the existing kubectl or kubeconfig is missing; run a full setup"

	export PATH="${WORK_DIR}/bin:${PATH}"
	export KUBECONFIG="${WORK_DIR}/kubeconfig"
	docker_ready || die "the Docker daemon is not available"
	cluster_exists ||
		die "kind cluster ${CLUSTER_NAME} does not exist; run a full setup"

	install_criu_log_wrapper
	if ! kubectl get secret dockerhub-private >/dev/null 2>&1; then
		create_registry_secret
	fi
	kubectl delete pod controlledfd-restore \
		--ignore-not-found --wait=true
	create_test_file
	run_restore
}

cleanup()
{
	log "Removing the scoped kind cluster and temporary PoC files"

	if [[ -x "${WORK_DIR}/bin/kind" ]]; then
		"${WORK_DIR}/bin/kind" delete cluster \
			--name "$CLUSTER_NAME" || true
	elif command -v kind >/dev/null; then
		kind delete cluster --name "$CLUSTER_NAME" || true
	elif docker inspect "$NODE_NAME" >/dev/null 2>&1; then
		die "kind is unavailable; remove ${NODE_NAME} with an appropriate kind installation"
	fi

	rm -rf "$WORK_DIR" "$HOST_DIR"
}

main()
{
	need_root "$@"

	if [[ "${1:-}" == "--cleanup" ]]; then
		cleanup
		return
	fi
	if [[ "${1:-}" == "--retry" ]]; then
		retry_restore
		return
	fi
	[[ $# == 0 ]] || die "usage: $0 [--cleanup|--retry]"

	[[ "$(uname -s)" == Linux ]] || die "Linux is required"
	[[ "$(uname -m)" == x86_64 ]] ||
		die "this checkpoint image and script require amd64/x86_64"
	[[ -r /sys/fs/cgroup/cgroup.controllers ]] ||
		die "Kubernetes 1.36.1 in this setup requires cgroup v2"

	printf '%s\n' \
		"WARNING: This creates a privileged kind node and intentionally" \
		"bind-mounts ${HOST_DIR} into it. Only the dedicated test file" \
		"${VICTIM} is used."

	install_host_tools
	install -d -m 0700 "$WORK_DIR"
	download_tools
	create_test_file
	create_cluster
	install_and_check_criu
	install_criu_log_wrapper
	create_registry_secret
	run_restore

	printf '\nReproduction complete.\n'
	printf 'Inspect the cluster with:\n  KUBECONFIG=%q %q get pods -o wide\n' \
		"$KUBECONFIG" "${WORK_DIR}/bin/kubectl"
	printf 'Remove all scoped test artifacts with:\n  %q --cleanup\n' \
		"$(readlink -f "$0")"
}

main "$@"
