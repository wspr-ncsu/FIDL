#!/usr/bin/env python3
"""Remove a CRIU mount entry from a checkpoint stored in an OCI archive."""

import argparse
import copy
import gzip
import hashlib
import io
import json
import sys
import tarfile
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "lib"))

import pycriu  # noqa: E402


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def json_bytes(value):
    return json.dumps(value, separators=(",", ":")).encode()


def blob_name(digest):
    algorithm, value = digest.split(":", 1)
    if algorithm != "sha256":
        raise ValueError(f"unsupported digest algorithm: {algorithm}")
    return f"blobs/sha256/{value}"


def descriptor(data, media_type):
    return {
        "mediaType": media_type,
        "digest": f"sha256:{sha256(data)}",
        "size": len(data),
    }


def read_archive(path):
    members = []
    payloads = {}

    with tarfile.open(path, "r:*") as archive:
        for member in archive:
            if member.name.startswith("/") or ".." in Path(member.name).parts:
                raise ValueError(f"unsafe archive member: {member.name}")
            data = None
            if member.isfile():
                extracted = archive.extractfile(member)
                if extracted is None:
                    raise ValueError(f"cannot read archive member: {member.name}")
                data = extracted.read()
                payloads[member.name] = data
            members.append((copy.copy(member), data))

    return members, payloads


def read_json_blob(payloads, digest):
    name = blob_name(digest)
    try:
        return json.loads(payloads[name])
    except KeyError as exc:
        raise ValueError(f"archive is missing {name}") from exc


def replace_layer_mounts(layer_data, mountpoints):
    raw_layer = gzip.decompress(layer_data)
    members = []
    removed = []
    found_image = False
    requested = set(mountpoints)

    with tarfile.open(fileobj=io.BytesIO(raw_layer), mode="r:") as archive:
        for member in archive:
            data = None
            if member.isfile():
                extracted = archive.extractfile(member)
                if extracted is None:
                    raise ValueError(f"cannot read layer member: {member.name}")
                data = extracted.read()

            if member.name == "checkpoint/mountpoints-13.img":
                found_image = True
                image = pycriu.images.loads(data)
                kept = []
                for entry in image["entries"]:
                    if entry.get("mountpoint") in requested:
                        removed.append(entry)
                    else:
                        kept.append(entry)
                image["entries"] = kept
                data = pycriu.images.dumps(image)

            members.append((copy.copy(member), data))

    if not found_image:
        raise ValueError("layer does not contain checkpoint/mountpoints-13.img")
    removed_paths = {entry["mountpoint"] for entry in removed}
    if removed_paths != requested or len(removed) != len(requested):
        raise ValueError(
            f"expected one entry for each of {sorted(requested)!r}, "
            f"found {sorted(removed_paths)!r}"
        )

    output = io.BytesIO()
    with tarfile.open(fileobj=output, mode="w", format=tarfile.PAX_FORMAT) as archive:
        for member, data in members:
            if data is not None:
                member.size = len(data)
                archive.addfile(member, io.BytesIO(data))
            else:
                archive.addfile(member)

    new_raw = output.getvalue()
    new_compressed = gzip.compress(new_raw, compresslevel=9, mtime=0)
    return new_compressed, new_raw, removed


def add_blob(payloads, data):
    digest = f"sha256:{sha256(data)}"
    payloads[blob_name(digest)] = data
    return digest


def rebuild(input_path, output_path, mountpoints):
    members, payloads = read_archive(input_path)
    index = json.loads(payloads["index.json"])

    if len(index.get("manifests", [])) != 1:
        raise ValueError("expected one top-level OCI index descriptor")
    outer_desc = index["manifests"][0]
    outer_index = read_json_blob(payloads, outer_desc["digest"])

    if len(outer_index.get("manifests", [])) != 1:
        raise ValueError("expected one platform manifest")
    manifest_desc = outer_index["manifests"][0]
    manifest = read_json_blob(payloads, manifest_desc["digest"])

    if len(manifest.get("layers", [])) != 1:
        raise ValueError("expected one checkpoint layer")
    layer_desc = manifest["layers"][0]
    layer_data = payloads[blob_name(layer_desc["digest"])]
    new_layer, new_raw_layer, removed = replace_layer_mounts(
        layer_data, mountpoints
    )

    config_desc = manifest["config"]
    config = read_json_blob(payloads, config_desc["digest"])
    diff_ids = config.get("rootfs", {}).get("diff_ids", [])
    if len(diff_ids) != 1:
        raise ValueError("expected one config rootfs diff_id")
    diff_ids[0] = f"sha256:{sha256(new_raw_layer)}"

    config_data = json_bytes(config)
    config_digest = add_blob(payloads, config_data)
    manifest["config"].update(
        digest=config_digest,
        size=len(config_data),
    )

    layer_digest = add_blob(payloads, new_layer)
    manifest["layers"][0].update(
        digest=layer_digest,
        size=len(new_layer),
    )

    manifest_data = json_bytes(manifest)
    manifest_digest = add_blob(payloads, manifest_data)
    outer_index["manifests"][0].update(
        digest=manifest_digest,
        size=len(manifest_data),
    )

    outer_data = json_bytes(outer_index)
    outer_digest = add_blob(payloads, outer_data)
    index["manifests"][0].update(
        digest=outer_digest,
        size=len(outer_data),
    )
    payloads["index.json"] = json_bytes(index)

    existing_names = {member.name for member, _ in members}
    with tarfile.open(output_path, "w", format=tarfile.PAX_FORMAT) as archive:
        for member, old_data in members:
            data = payloads.get(member.name, old_data)
            if data is not None:
                member.size = len(data)
                archive.addfile(member, io.BytesIO(data))
            else:
                archive.addfile(member)

        for name in sorted(payloads.keys() - existing_names):
            data = payloads[name]
            member = tarfile.TarInfo(name)
            member.mode = 0o644
            member.size = len(data)
            archive.addfile(member, io.BytesIO(data))

    for entry in removed:
        print(
            f"removed mount id {entry['mnt_id']}: "
            f"{entry['mountpoint']} -> {entry.get('ext_key', '')}"
        )
    print(f"new OCI index digest: {outer_digest}")
    print(f"output: {output_path}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "mountpoints",
        nargs="*",
        default=["/proc/latency_stats", "/proc/scsi"],
    )
    args = parser.parse_args()

    if args.output.exists():
        parser.error(f"output already exists: {args.output}")
    rebuild(args.input, args.output, args.mountpoints)


if __name__ == "__main__":
    main()
