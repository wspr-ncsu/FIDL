import asn1tools
import mmap
import os
import sys

BEGIN_DECODE = b'\x00'
DECODE_REENCODE_SUCCESS = b'\x01'
DECODE_FAIL = b'\x02'
REENCODE_FAIL = b'\x03'

def main(args):
    try:
        spec = asn1tools.compile_files(args[1], codec = args[2])
    except Exception as e:
        print(f"Fatal error in main: {type(e).__name__}: {str(e)}", file=sys.stderr)
        import traceback
        traceback.print_exc(file=sys.stderr)
        sys.exit(1)

if __name__ == '__main__':
    main(sys.argv)
