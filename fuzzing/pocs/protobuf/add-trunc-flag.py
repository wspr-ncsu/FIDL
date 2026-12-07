#!/usr/bin/env python3
"""Add O_TRUNC to one embedded RegFileEntry in a CRIU files.img."""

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


def rewrite_reg(reg, target):
    if target not in wire.name_fields(reg):
        return reg, 0, None, None

    output = bytearray()
    offset = 0
    matches = 0
    old_flags = None
    new_flags = None

    while offset < len(reg):
        field_start = offset
        key, value_offset = wire.read_varint(reg, offset)
        key_end = value_offset
        field_number = key >> 3
        wire_type = key & 7
        end, _, _ = wire.field_end(reg, value_offset, wire_type)

        if field_number == 2 and wire_type == 0:
            old_flags, _ = wire.read_varint(reg, value_offset)
            new_flags = old_flags | os.O_TRUNC
            output.extend(reg[field_start:key_end])
            output.extend(wire.encode_varint(new_flags))
            matches += 1
        else:
            output.extend(reg[field_start:end])
        offset = end

    return bytes(output), matches, old_flags, new_flags


def rewrite_file_entry(payload, target):
    output = bytearray()
    offset = 0
    matches = 0
    old_flags = None
    new_flags = None

    while offset < len(payload):
        field_start = offset
        key, value_offset = wire.read_varint(payload, offset)
        key_end = value_offset
        field_number = key >> 3
        wire_type = key & 7
        end, data_start, length = wire.field_end(
            payload, value_offset, wire_type)

        if field_number == wire.FILE_ENTRY_REG_FIELD and wire_type == 2:
            reg, count, old, new = rewrite_reg(
                payload[data_start:data_start + length], target)
            output.extend(payload[field_start:key_end])
            output.extend(wire.encode_varint(len(reg)))
            output.extend(reg)
            matches += count
            if count:
                old_flags, new_flags = old, new
        else:
            output.extend(payload[field_start:end])
        offset = end

    return bytes(output), matches, old_flags, new_flags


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
    old_flags = None
    new_flags = None
    while offset < len(image):
        size = struct.unpack_from("<I", image, offset)[0]
        offset += 4
        payload = image[offset:offset + size]
        rewritten, count, old, new = rewrite_file_entry(payload, target)
        output.extend(struct.pack("<I", len(rewritten)))
        output.extend(rewritten)
        matches += count
        if count:
            old_flags, new_flags = old, new
        offset += size

    if matches != 1:
        raise SystemExit(f"expected one matching flags field, found {matches}")
    if old_flags & os.O_TRUNC:
        raise SystemExit("target already has O_TRUNC")

    backup = args.image + ".pre-trunc"
    if os.path.exists(backup):
        raise SystemExit(f"backup already exists: {backup}")
    shutil.copy2(args.image, backup)

    directory = os.path.dirname(os.path.abspath(args.image))
    fd, temporary = tempfile.mkstemp(prefix=".files-trunc.", dir=directory)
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

    print(f"flags changed: {old_flags:#x} -> {new_flags:#x}")
    print(f"O_TRUNC bit: {os.O_TRUNC:#x}")
    print(f"backup: {backup}")


if __name__ == "__main__":
    main()
