import mmap
import os
import shutil
import sys

import afl
import asn1tools

afl.init()

BEGIN_DECODE = b"\x00"
DECODE_REENCODE_SUCCESS = b"\x01"
DECODE_FAIL = b"\x02"
REENCODE_FAIL = b"\x03"

ITERATIONS = 20

DEBUG = False


def write_coverage_data(cov, coverage_map):
    """Write coverage data to AFL++'s shared memory coverage map"""
    try:
        # Get coverage data
        cov.save()
        coverage_data = cov.get_data()

        # Convert coverage to a simple format LibAFL can understand
        # We'll use AFL++'s bitmap approach - collect all executed lines
        executed_lines = set()

        for filename in coverage_data.measured_files():
            lines = coverage_data.lines(filename)
            if lines:
                # Hash filename+line combinations to create unique IDs
                for line in lines:
                    line_id = hash(f"{filename}:{line}") & 0xFFFF  # 16-bit hash
                    executed_lines.add(line_id)

        # Write to AFL++'s coverage map (typically 64KB)
        if coverage_map:
            map_size = len(coverage_map)
            for line_id in executed_lines:
                # Map the line_id to the coverage map
                map_idx = line_id % map_size
                # Increment the coverage counter (saturating at 255)
                if coverage_map[map_idx] < 255:
                    coverage_map[map_idx] += 1

        return len(executed_lines)

    except Exception as e:
        if DEBUG:
            print(f"Error writing coverage data: {e}", file=sys.stderr)
        return 0


def main(args):
    # Initialize coverage with more specific settings

    # while afl.loop(ITERATIONS):
    while True:
        fuzz(args)


def fuzz(args):
    # TODO: parameterize 'test.asn', codec
    cache_dir = None
    if args[2].lower() != 'xer':
        cache_dir = "./" + args[1] + "_" + args[2] + "_asn1tools_cache"
        if os.path.isdir(cache_dir) and cache_dir.endswith("_asn1tools_cache"):
            total_size = sum(
                f.stat().st_size for f in os.scandir(cache_dir) if f.is_file()
            )
            if total_size > 100 * 1024 ** 3:
                shutil.rmtree(cache_dir)

    spec = asn1tools.compile_files(
        args[1],
        codec=args[2],
        cache_dir=cache_dir,
    )
    # spec = asn1tools.compile_files("/data/asn1_specs/36413-h30.asn", codec = 'uper') #, cache_dir = './asn1tools_cache')

    shmem_fd_str = os.getenv("IDLDIFF_SHMEM")
    notify_fd_str = os.getenv("IDLDIFF_NOTIFY")

    # AFL++'s coverage map shared memory
    # coverage_map = None
    # shmem_env = os.getenv("__AFL_SHM_ID")
    # if shmem_env:
    #     try:
    #         shm_id = int(shmem_env)
    #         coverage_map = mmap.mmap(shm_id, 65536)
    #     except Exception as e:
    if DEBUG:
        print(f"Failed to attach to AFL++ shared memory: {e}", file=sys.stderr)

    if not shmem_fd_str or not notify_fd_str:
        if DEBUG:
            print(
                "Required environment variables not set, using arg[4] as payload instead",
                file=sys.stderr,
            )
        assert len(args) == 5, "Expected 5 arguments, got {}".format(len(args))
        payload = [int(args[4][i : i + 2], 16) for i in range(0, len(args[4]), 2)]
        payload_len = len(payload)
        mm = list()
        notify_fd = sys.stdout.fileno()
    else:
        shmem_fd = int(shmem_fd_str)
        notify_fd = int(notify_fd_str)

        # TODO: need to ensure this is `shared`
        mm = mmap.mmap(shmem_fd, 1000008)

        byte = os.read(notify_fd, 1)
        if len(byte) == 0:
            sys.exit(0)
        assert byte == BEGIN_DECODE

        payload_len = int.from_bytes(mm[:8], byteorder="little")
        payload = mm[8 : 8 + payload_len]

    # TODO: parameterize 'Message'
    decoded = None
    try:
        # Start coverage before the critical section

        # The main target code we want to measure coverage for
        decoded = spec.decode(args[3], payload, check_constraints=True)

        # Stop coverage after decode

        # Write coverage data
        # num_covered = write_coverage_data(cov, coverage_map)
        # print(f"Coverage: {num_covered} unique code points executed", file=sys.stderr)

    except Exception as e:
        # write_coverage_data(cov, coverage_map)  # Still write partial coverage

        if DEBUG:
            print(f"ConstraintError during decoding: {e}", file=sys.stderr)
            print(f"Full exception: {type(e).__name__}: {str(e)}", file=sys.stderr)
            import traceback

            traceback.print_exc(file=sys.stderr)
        os.write(notify_fd, DECODE_FAIL)
        return

    if DEBUG:
        print("Successfully decoded payload", file=sys.stderr)

    try:
        reencoded = spec.encode(args[3], decoded)
    except Exception as e:
        if DEBUG:
            print(f"EncodeError during reencoding: {e}", file=sys.stderr)
            print(f"Full exception: {type(e).__name__}: {str(e)}", file=sys.stderr)
            import traceback

            traceback.print_exc(file=sys.stderr)
        os.write(notify_fd, REENCODE_FAIL)
        return

    if len(reencoded) > 1000000:
        os.write(notify_fd, REENCODE_FAIL)
        return

    mm[:8] = len(reencoded).to_bytes(8, "little")
    mm[8 : 8 + len(reencoded)] = reencoded

    if DEBUG:
        print("Successfully reencoded payload")

    os.write(notify_fd, DECODE_REENCODE_SUCCESS)


if __name__ == "__main__":
    main(sys.argv)
    os._exit(0)
