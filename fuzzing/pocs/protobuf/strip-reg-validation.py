#!/usr/bin/env python3
"""Remove optional validation metadata from one crafted RegFileEntry."""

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

VALIDATION_FIELDS = {8, 10, 11, 12, 13, 14}


def rewrite_reg(payload, target):
    output = bytearray()
    offset = 0
    matched = target in wire.name_fields(payload)
    removed = []

    while offset < len(payload):
        field_start = offset
        key, value_offset = wire.read_varint(payload, offset)
        number = key >> 3
        wire_type = key & 7
        end, _, _ = wire.field_end(payload, value_offset, wire_type)
        if matched and number in VALIDATION_FIELDS:
            removed.append(number)
        else:
            output.extend(payload[field_start:end])
        offset = end

    return bytes(output), matched, removed


def rewrite_file_entry(payload, target):
    output = bytearray()
    offset = 0
    matches = 0
    removed = []

    while offset < len(payload):
        field_start = offset
        key, value_offset = wire.read_varint(payload, offset)
        key_end = value_offset
        number = key >> 3
        wire_type = key & 7
        end, data_start, length = wire.field_end(
            payload, value_offset, wire_type)

        if number == wire.FILE_ENTRY_REG_FIELD and wire_type == 2:
            reg, matched, reg_removed = rewrite_reg(
                payload[data_start:data_start + length], target)
            output.extend(payload[field_start:key_end])
            output.extend(wire.encode_varint(len(reg)))
            output.extend(reg)
            matches += int(matched)
            removed.extend(reg_removed)
        else:
            output.extend(payload[field_start:end])
        offset = end

    return bytes(output), matches, removed


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("image")
    parser.add_argument("target")
    args = parser.parse_args()

    target = b"\0" + os.fsencode(args.target)
    with open(args.image, "rb") as source:
        image = source.read()

    common_magic, image_magic = struct.unpack_from("<II", image, 0)
    if (common_magic != wire.IMG_COMMON_MAGIC
            or image_magic != wire.FILES_MAGIC):
        raise SystemExit("not a current-format CRIU files.img")

    output = bytearray(image[:8])
    offset = 8
    matches = 0
    removed = []
    while offset < len(image):
        size = struct.unpack_from("<I", image, offset)[0]
        offset += 4
        payload = image[offset:offset + size]
        rewritten, count, entry_removed = rewrite_file_entry(
            payload, target)
        output.extend(struct.pack("<I", len(rewritten)))
        output.extend(rewritten)
        matches += count
        removed.extend(entry_removed)
        offset += size

    if matches != 1:
        raise SystemExit(f"expected one matching entry, found {matches}")
    if 8 not in removed or 10 not in removed:
        raise SystemExit(
            f"expected size and mode fields, removed fields were {removed}")

    backup = args.image + ".pre-no-validation"
    if os.path.exists(backup):
        raise SystemExit(f"backup already exists: {backup}")
    shutil.copy2(args.image, backup)

    directory = os.path.dirname(os.path.abspath(args.image))
    fd, temporary = tempfile.mkstemp(
        prefix=".files-no-validation.", dir=directory)
    try:
        with os.fdopen(fd, "wb") as destination:
            destination.write(output)
            destination.flush()
            os.fsync(destination.fileno())
        shutil.copymode(args.image, temporary)
        os.replace(temporary, args.image)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)

    print(f"removed validation fields: {sorted(set(removed))}")
    print(f"backup: {backup}")


if __name__ == "__main__":
    main()
