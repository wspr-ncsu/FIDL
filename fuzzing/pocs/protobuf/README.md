# CRIU Protobuf-C String PoCs

Build CRIU and the helpers:

```sh
make -C ../..
make
```

## Standalone primitive

`standalone.c` constructs an embedded-NUL `RegFileEntry`, unpacks it with
protobuf-c, applies CRIU's path transformation, and demonstrates that an
absolute suffix makes `openat()` ignore its directory fd:

```sh
./standalone
```

## End-to-end restore

Create equal-size source and root-only victim files:

```sh
./e2e-holder --init /tmp/criu-e2e-source SOURCE_FILE_BEFORE_DUMP
sudo rm -f /tmp/criu-e2e-victim
sudo ./e2e-holder --init /tmp/criu-e2e-victim ROOT_ONLY_VICTIM
```

Dump a process that has the source file open:

```sh
./dump.sh
```

Patch the dumped regular-file entry:

```sh
./patch-files-image.py \
  /tmp/criu-regfile-e2e-images/files.img \
  /tmp/criu-e2e-source \
  /tmp/criu-e2e-victim
```

Restore it and verify that the restored unprivileged process can write
through the privileged-open descriptor:

```sh
./restore-fd.sh
```

## `O_TRUNC` variant

Starting with the embedded-NUL image before it has been restored, add
`O_TRUNC` to the crafted entry:

```sh
./add-trunc-flag.py \
  /tmp/criu-regfile-e2e-images/files.img \
  /tmp/criu-e2e-victim
```

Reinitialize the victim, then invoke restore:

```sh
sudo ./e2e-holder --init /tmp/criu-e2e-victim CONTENT_BEFORE_O_TRUNC
sudo ../../criu/criu restore \
  --no-default-config \
  -D /tmp/criu-regfile-e2e-images \
  -o restore-trunc.log -v4 --shell-job
```

CRIU is expected to fail its post-open size validation, but the victim
will already have been truncated:

```sh
sudo stat -c 'size=%s' /tmp/criu-e2e-victim
```

Current CRIU stores a `RegFileEntry` nested inside the unified
`files.img`. `patch-files-image.py` also accepts the older, non-unified
`reg-files.img` format.

## Allocator-Controlled Service FD

`add-fdinfo-alias.py` adds a high restored descriptor to an
`fdinfo-*.img`. For the single-FD-table test checkpoint, adding FD 1000
forced CRIU's service-FD base to 2048 and placed `CR_PROC_FD_OFF` at FD
2041:

```sh
./add-fdinfo-alias.py checkpoint/fdinfo-2.img 3 1000
```

The regular-file pathname can then reference the predictable service
descriptor:

```text
NUL + /proc/self/fd/2041/1/root/<node-path>
```

`strip-reg-validation.py` removes optional size, mode, build-ID, and
checksum fields from the crafted regular-file entry:

```sh
./strip-reg-validation.py \
  checkpoint/files.img \
  /proc/self/fd/2041/1/root/<node-path>
```

This variant was tested through Kubernetes/containerd against a
dedicated `/tmp` node file whose size and mode intentionally differed
from the dumped source. Restore completed and the restored uid-65534
process wrote through the privileged-open descriptor.

## Fresh-VM Kubernetes reproduction

`setup-kind-controlledfd-poc.sh` creates the complete disposable
Kubernetes-in-Docker environment on an amd64 Debian or Ubuntu VM. It
installs the host prerequisites, downloads pinned kind and kubectl
versions, creates the safe host test file and bind mount, installs the
tested CRIU package in the kind node, pulls the private checkpoint
image, starts the restore Pod, and verifies the marker.

Supply a Docker Hub username and access token:

```sh
DOCKERHUB_USERNAME=... \
DOCKERHUB_TOKEN=... \
./setup-kind-controlledfd-poc.sh
```

Alternatively, run `docker login` before the script. Environment
variables are preferable if Docker uses an external credential helper.

If Kubernetes reports `StartError`, retry the existing cluster with
CRIU restore-log capture enabled:

```sh
./setup-kind-controlledfd-poc.sh --retry
```

The script prints the tail of
`/tmp/k8s-criu-poc-host/criu-restore.log` if the retry fails. It also
checks the marker after Kubernetes enters a terminal Pod phase because
the controlled write can precede a later restore failure.

Remove the cluster and all scoped files afterward:

```sh
./setup-kind-controlledfd-poc.sh --cleanup
```

The script hardcodes the physical-VM target to:

```text
/tmp/k8s-criu-poc-host/controlled-write-victim
```

It does not accept an arbitrary target pathname.

This version omits the optional `/proc/latency_stats` masked mount and
`/proc/scsi` mount recorded on the source system. Some target kernels do
not expose those procfs paths, causing CRIU to fail during
mount-namespace restoration before reaching the crafted regular file.

`remove-oci-mountpoint.py` performs that narrowly scoped OCI rewrite and
recalculates the layer diff ID plus the config, manifest, and nested
index digests:

```sh
./remove-oci-mountpoint.py \
  /tmp/k8s-criu-poc-host/controlledfd-checkpoint.oci \
  /tmp/k8s-criu-poc-host/controlledfd-portable-v2.oci
```
