#!/usr/bin/env python3
"""Patch one CRIU files image with an embedded-NUL absolute path."""

import argparse
import os
import shutil
import struct
import sys
import tempfile


IMG_COMMON_MAGIC = 0x54564319
REG_FILES_MAGIC = 0x50363636
FILES_MAGIC = 0x56303138
NAME_FIELD = 6
FILE_ENTRY_REG_FIELD = 3


def read_varint(data, offset):
    value = 0
    shift = 0
    start = offset
    while offset < len(data) and shift < 70:
        byte = data[offset]
        offset += 1
        value |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return value, offset
        shift += 7
    raise ValueError(f"invalid varint at payload offset {start}")


def encode_varint(value):
    encoded = bytearray()
    while value >= 0x80:
        encoded.append((value & 0x7F) | 0x80)
        value >>= 7
    encoded.append(value)
    return bytes(encoded)


def field_end(data, offset, wire_type):
    if wire_type == 0:
        _, offset = read_varint(data, offset)
        return offset, None, None
    if wire_type == 1:
        return offset + 8, None, None
    if wire_type == 2:
        length, value_start = read_varint(data, offset)
        return value_start + length, value_start, length
    if wire_type == 5:
        return offset + 4, None, None
    raise ValueError(f"unsupported protobuf wire type {wire_type}")


def rewrite_entry(payload, source, injected):
    output = bytearray()
    offset = 0
    matches = 0

    while offset < len(payload):
        field_start = offset
        key, value_offset = read_varint(payload, offset)
        key_end = value_offset
        field_number = key >> 3
        wire_type = key & 7
        end, data_start, length = field_end(payload, value_offset, wire_type)
        if end > len(payload):
            raise ValueError("protobuf field extends beyond entry")

        if (field_number == NAME_FIELD and wire_type == 2
                and payload[data_start:data_start + length] == source):
            output.extend(payload[field_start:key_end])
            output.extend(encode_varint(len(injected)))
            output.extend(injected)
            matches += 1
        else:
            output.extend(payload[field_start:end])
        offset = end

    return bytes(output), matches


def rewrite_file_entry(payload, source, injected):
    output = bytearray()
    offset = 0
    matches = 0

    while offset < len(payload):
        field_start = offset
        key, value_offset = read_varint(payload, offset)
        key_end = value_offset
        field_number = key >> 3
        wire_type = key & 7
        end, data_start, length = field_end(payload, value_offset, wire_type)
        if end > len(payload):
            raise ValueError("protobuf field extends beyond FileEntry")

        if field_number == FILE_ENTRY_REG_FIELD and wire_type == 2:
            nested, nested_matches = rewrite_entry(
                payload[data_start:data_start + length], source, injected)
            output.extend(payload[field_start:key_end])
            output.extend(encode_varint(len(nested)))
            output.extend(nested)
            matches += nested_matches
        else:
            output.extend(payload[field_start:end])
        offset = end

    return bytes(output), matches


def name_fields(payload):
    names = []
    offset = 0
    while offset < len(payload):
        key, value_offset = read_varint(payload, offset)
        field_number = key >> 3
        wire_type = key & 7
        end, data_start, length = field_end(payload, value_offset, wire_type)
        if end > len(payload):
            raise ValueError("protobuf field extends beyond entry")
        if field_number == NAME_FIELD and wire_type == 2:
            names.append(payload[data_start:data_start + length])
        offset = end
    return names


def rewrite_image(image, source, injected):
    if len(image) < 8:
        raise ValueError("image is too short")
    common_magic, image_magic = struct.unpack_from("<II", image, 0)
    if (common_magic != IMG_COMMON_MAGIC
            or image_magic not in (REG_FILES_MAGIC, FILES_MAGIC)):
        raise ValueError(
            f"unexpected image magics {common_magic:#x}, {image_magic:#x}")

    output = bytearray(image[:8])
    offset = 8
    matches = 0
    entries = 0
    while offset < len(image):
        if offset + 4 > len(image):
            raise ValueError("truncated entry size")
        size = struct.unpack_from("<I", image, offset)[0]
        offset += 4
        end = offset + size
        if end > len(image):
            raise ValueError("truncated protobuf entry")
        if image_magic == FILES_MAGIC:
            rewritten, entry_matches = rewrite_file_entry(
                image[offset:end], source, injected)
        else:
            rewritten, entry_matches = rewrite_entry(
                image[offset:end], source, injected)
        output.extend(struct.pack("<I", len(rewritten)))
        output.extend(rewritten)
        matches += entry_matches
        entries += 1
        offset = end
    return bytes(output), entries, matches


def count_injected(image, injected):
    image_magic = struct.unpack_from("<I", image, 4)[0]
    offset = 8
    matches = 0
    while offset < len(image):
        size = struct.unpack_from("<I", image, offset)[0]
        offset += 4
        payload = image[offset:offset + size]
        if image_magic == FILES_MAGIC:
            nested_offset = 0
            while nested_offset < len(payload):
                key, value_offset = read_varint(payload, nested_offset)
                field_number = key >> 3
                wire_type = key & 7
                end, data_start, length = field_end(
                    payload, value_offset, wire_type)
                if field_number == FILE_ENTRY_REG_FIELD and wire_type == 2:
                    reg = payload[data_start:data_start + length]
                    matches += sum(
                        name == injected for name in name_fields(reg))
                nested_offset = end
        else:
            matches += sum(name == injected for name in name_fields(payload))
        offset += size
    return matches


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "image", help="path to files.img or legacy reg-files.img")
    parser.add_argument("source", help="exact dumped source pathname")
    parser.add_argument("destination", help="absolute pathname hidden after NUL")
    args = parser.parse_args()

    source = os.fsencode(args.source)
    destination = os.fsencode(args.destination)
    if not source.startswith(b"/") or not destination.startswith(b"/"):
        parser.error("source and destination must be absolute paths")
    if b"\0" in source or b"\0" in destination:
        parser.error("arguments cannot themselves contain NUL")

    injected = b"\0" + destination
    with open(args.image, "rb") as image_file:
        original = image_file.read()
    rewritten, entries, matches = rewrite_image(
        original, source, injected)
    if matches != 1:
        raise SystemExit(
            f"refusing to write: expected one {source!r} entry, found {matches}")
    if count_injected(rewritten, injected) != 1:
        raise SystemExit("internal verification failed")

    backup = args.image + ".orig"
    if os.path.exists(backup):
        raise SystemExit(f"refusing to overwrite existing backup {backup}")
    shutil.copy2(args.image, backup)

    directory = os.path.dirname(os.path.abspath(args.image))
    fd, temporary = tempfile.mkstemp(prefix=".reg-files.", dir=directory)
    try:
        with os.fdopen(fd, "wb") as output:
            output.write(rewritten)
            output.flush()
            os.fsync(output.fileno())
        shutil.copymode(args.image, temporary)
        os.replace(temporary, args.image)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)

    print(f"patched 1 of {entries} RegFileEntry messages")
    print(f"wire name bytes: {injected!r}")
    print(f"C strlen(name): 0")
    print(f"CRIU rfi->path: {destination!r}")
    print(f"backup: {backup}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, struct.error) as error:
        print(f"error: {error}", file=sys.stderr)
        raise SystemExit(1)
