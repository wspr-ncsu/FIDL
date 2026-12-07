#!/usr/bin/env python3
"""Add a high-numbered alias for an existing restored file descriptor."""

import argparse
import importlib.util
import os
import shutil
import struct
import tempfile
from pathlib import Path


HELPER = Path(__file__).with_name("patch-files-image.py")
spec = importlib.util.spec_from_file_location("wire_helper", HELPER)
wire = importlib.util.module_from_spec(spec)
spec.loader.exec_module(wire)

IMG_COMMON_MAGIC = 0x54564319
FDINFO_MAGIC = 0x56213732


def fields(payload):
    result = {}
    offset = 0
    while offset < len(payload):
        key, value_offset = wire.read_varint(payload, offset)
        number = key >> 3
        wire_type = key & 7
        end, _, _ = wire.field_end(payload, value_offset, wire_type)
        if wire_type == 0:
            value, _ = wire.read_varint(payload, value_offset)
            result[number] = value
        offset = end
    return result


def varint_field(number, value):
    return wire.encode_varint(number << 3) + wire.encode_varint(value)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("image", help="fdinfo-*.img")
    parser.add_argument("source_fd", type=int)
    parser.add_argument("alias_fd", type=int)
    args = parser.parse_args()

    with open(args.image, "rb") as source:
        image = source.read()

    if len(image) < 8:
        raise SystemExit("image is too short")
    common_magic, image_magic = struct.unpack_from("<II", image, 0)
    if common_magic != IMG_COMMON_MAGIC or image_magic != FDINFO_MAGIC:
        raise SystemExit("not a current-format fdinfo image")

    offset = 8
    source_entry = None
    seen_fds = set()
    while offset < len(image):
        size = struct.unpack_from("<I", image, offset)[0]
        offset += 4
        payload = image[offset:offset + size]
        entry = fields(payload)
        seen_fds.add(entry.get(4))
        if entry.get(4) == args.source_fd:
            source_entry = entry
        offset += size

    if source_entry is None:
        raise SystemExit(f"source fd {args.source_fd} not found")
    if args.alias_fd in seen_fds:
        raise SystemExit(f"alias fd {args.alias_fd} already exists")

    payload = b"".join([
        varint_field(1, source_entry[1]),
        varint_field(2, source_entry[2]),
        varint_field(3, source_entry[3]),
        varint_field(4, args.alias_fd),
    ])
    rewritten = image + struct.pack("<I", len(payload)) + payload

    backup = args.image + ".pre-alias"
    if os.path.exists(backup):
        raise SystemExit(f"backup already exists: {backup}")
    shutil.copy2(args.image, backup)

    directory = os.path.dirname(os.path.abspath(args.image))
    fd, temporary = tempfile.mkstemp(prefix=".fdinfo-alias.", dir=directory)
    try:
        with os.fdopen(fd, "wb") as destination:
            destination.write(rewritten)
            destination.flush()
            os.fsync(destination.fileno())
        shutil.copymode(args.image, temporary)
        os.replace(temporary, args.image)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)

    print(
        f"added fd {args.alias_fd} as alias of fd {args.source_fd} "
        f"(type={source_entry[3]}, id={source_entry[1]})"
    )
    print(f"backup: {backup}")


if __name__ == "__main__":
    main()
